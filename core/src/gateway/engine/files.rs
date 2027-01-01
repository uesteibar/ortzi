//! The files and pictures of the conversations: what the gateway says of each, and their content.
//! Each is asked for by its path, which never leaves the core.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Weak};
use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;
use tokio::sync::mpsc;
use tokio::time::timeout;

use super::{Engine, Gateway, Note};
use crate::OrtziCore;
use crate::backend::Chunk;
use crate::chat_files::{self, GONE, KEPT_BACK, Told, Wanted};
use crate::files::SHOWN_IMAGE_BYTES;
use crate::gateway::link::TIMEOUT;
use crate::gateway::session::Place;
use crate::gateway::wire::ServedFile;
use crate::gateway::{attach, web};
use crate::parts::Source;
use crate::picture::Picture;

const STAT_PATH: &str = "api/fs/stat";
const READ_PATH: &str = "api/fs/read-data-url";
const DOWNLOAD_PATH: &str = "api/fs/download";
const PROXY_PATH: &str = "api/media/proxy";
/// A download may take as long as it needs: only a silence of `TIMEOUT` ends it.
const LONGEST: Duration = Duration::from_secs(24 * 60 * 60);

const NO_FILE: &str = "It is not a file";
pub(in crate::gateway) const NOT_LOADED: &str = "It did not load";

/// A question about one file, by its path. One that is not absolute is in the folder of its
/// session.
fn query<'a>(place: &'a Place, path: &'a str) -> Vec<(&'static str, &'a str)> {
    let drive = path.as_bytes().get(1) == Some(&b':');
    let mut query = vec![("path", path), ("profile", place.profile.as_str())];
    if !path.starts_with(['/', '~']) && !drive {
        query.push(("session_id", &place.session_id));
    }
    query
}

impl Gateway {
    /// The answer of the gateway about a file, or what it means that it has none.
    async fn served(
        &self,
        path: &str,
        query: &[(&str, &str)],
        patience: Duration,
    ) -> Result<reqwest::Response, Told> {
        let asked = timeout(TIMEOUT, self.rest.open(path, query, patience)).await;
        let Ok(Ok(response)) = asked else {
            return Err(Told::Failed(NOT_LOADED));
        };
        match response.status() {
            StatusCode::NOT_FOUND => Err(Told::Gone(GONE)),
            StatusCode::FORBIDDEN => Err(Told::Gone(KEPT_BACK)),
            StatusCode::BAD_REQUEST => Err(Told::Gone(NO_FILE)),
            status if status.is_success() => Ok(response),
            _ => Err(Told::Failed(NOT_LOADED)),
        }
    }

    async fn size(&self, place: &Place, path: &str) -> Result<u64, Told> {
        #[derive(Deserialize)]
        struct Stat {
            size: u64,
        }
        let response = self.served(STAT_PATH, &query(place, path), TIMEOUT).await?;
        let body = response.bytes().await.unwrap_or_default();
        let stat = serde_json::from_slice::<Stat>(&body);
        stat.map(|stat| stat.size)
            .map_err(|_| Told::Failed(NOT_LOADED))
    }

    /// The picture in a file of this size, if one can be shown.
    async fn picture_in(&self, place: &Place, path: &str, size: u64) -> Told {
        let response = self.served(READ_PATH, &query(place, path), TIMEOUT).await;
        let body = match response {
            Ok(response) => response.bytes().await,
            Err(told) => return told,
        };
        let served = body.ok().and_then(|b| serde_json::from_slice(&b).ok());
        let Some(ServedFile { data_url }) = served else {
            return Told::Failed(NOT_LOADED);
        };
        // Decoded and hashed here, before the state is locked.
        attach::shown_picture(&data_url).map_or(Told::File(size), Told::Picture)
    }

    async fn web_picture(&self, url: &str) -> Told {
        if !chat_files::is_from_a_maker(url) {
            return match web::picture(url).await {
                Ok(picture) => Told::Picture(picture),
                Err(why) => Told::Failed(why),
            };
        }
        #[derive(Deserialize)]
        struct Proxied {
            data_url: String,
        }
        let proxied = self.rest.get_with(PROXY_PATH, &[("url", url)]).await;
        let picture = proxied
            .ok()
            .and_then(|Proxied { data_url }| attach::shown_picture(&data_url));
        picture.map_or(Told::Failed(NOT_LOADED), Told::Picture)
    }

    async fn ask(&self, place: &Place, wanted: &Wanted) -> Told {
        let path = match &wanted.source {
            Source::Web(url) => return self.web_picture(url).await,
            Source::File(path) => path,
        };
        let size = match self.size(place, path).await {
            Ok(size) => size,
            Err(told) => return told,
        };
        if !wanted.picture || wanted.shown_bytes == Some(size) {
            Told::Size(size)
        } else if size > SHOWN_IMAGE_BYTES {
            Told::File(size)
        } else {
            self.picture_in(place, path, size).await
        }
    }

    /// Asks for these one after another, as long as he looks at the conversation.
    async fn ask_all(&self, core: Weak<OrtziCore>, id: String, place: Place, wanted: Vec<Wanted>) {
        for wanted in wanted {
            let looks = core.upgrade().is_some_and(|core| core.is_open(&id));
            let told = if looks {
                self.ask(&place, &wanted).await
            } else {
                Told::NotAsked
            };
            self.note(Note::FileTold(id.clone(), wanted.id, told));
        }
    }

    /// Gives the content of a file piece by piece, and then how it ended.
    async fn give(&self, place: &Place, source: &Source, chunks: &mpsc::Sender<Chunk>) -> Told {
        let path = match source {
            Source::File(path) => path,
            Source::Web(url) => {
                let told = self.web_picture(url).await;
                if let Told::Picture(picture) = &told {
                    let _ = chunks.send(Chunk::Bytes(picture.bytes.clone())).await;
                }
                return told;
            }
        };
        let query = query(place, path);
        let mut response = match self.served(DOWNLOAD_PATH, &query, LONGEST).await {
            Ok(response) => response,
            Err(told) => return told,
        };
        let mut size = 0;
        loop {
            match timeout(TIMEOUT, response.chunk()).await {
                Ok(Ok(Some(bytes))) => {
                    size += bytes.len() as u64;
                    let _ = chunks.send(Chunk::Bytes(bytes.into())).await;
                }
                Ok(Ok(None)) => return Told::Size(size),
                _ => return Told::Failed(NOT_LOADED),
            }
        }
    }
}

impl Engine {
    /// Asks for what the conversations that he looks at name and nothing is known of.
    pub(super) fn ask_for_files(&mut self, core: &OrtziCore, gateway: &Gateway) {
        let wanting = std::mem::take(&mut self.sessions().wanting);
        for id in wanting {
            // Of any other one it is asked when he opens it, which reads its rows.
            if !core.is_open(&id) {
                continue;
            }
            let Some((place, wanted)) = self.sessions().wanted_files(&id) else {
                continue;
            };
            // What says only its size does not wait for the pictures.
            let (pictures, files): (Vec<_>, Vec<_>) = wanted
                .into_iter()
                .partition(|w| w.picture || matches!(w.source, Source::Web(_)));
            for wanted in [pictures, files] {
                let (gateway, core) = (gateway.clone(), self.core.clone());
                let (id, place) = (id.clone(), place.clone());
                tokio::spawn(async move { gateway.ask_all(core, id, place, wanted).await });
            }
        }
    }

    /// Reads a picture again whose content is not held any more.
    pub(super) fn read_picture(
        &self,
        gateway: Option<&Gateway>,
        image_id: String,
        reply: Sender<Arc<Picture>>,
    ) {
        let found = self.sessions().with_image(&image_id);
        let (Some(gateway), Some((id, place, wanted))) = (gateway.cloned(), found) else {
            return;
        };
        tokio::spawn(async move {
            let told = gateway.ask(&place, &wanted).await;
            // Another content has another id, which comes with the item.
            if let Told::Picture(picture) = &told
                && picture.id == image_id
            {
                let _ = reply.send(picture.clone());
            }
            gateway.note(Note::FileTold(id, wanted.id, told));
        });
    }

    pub(super) fn get_file(
        &self,
        gateway: Option<&Gateway>,
        id: String,
        file_id: String,
        chunks: mpsc::Sender<Chunk>,
    ) {
        let found = self.sessions().file_source(&id, &file_id);
        let (Some(gateway), Some((place, source))) = (gateway.cloned(), found) else {
            return;
        };
        tokio::spawn(async move {
            // Nobody reads it any more when he stopped it: the connection ends too.
            let told = tokio::select! {
                told = gateway.give(&place, &source, &chunks) => told,
                () = chunks.closed() => return,
            };
            let end = match told {
                Told::Gone(why) | Told::Failed(why) => Chunk::Failed(why),
                _ => Chunk::End,
            };
            let _ = chunks.send(end).await;
            if matches!(told, Told::Gone(_)) {
                gateway.note(Note::FileTold(id, file_id, told));
            }
        });
    }
}
