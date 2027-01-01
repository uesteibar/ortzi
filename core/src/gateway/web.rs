//! Reads a picture of the web that he wants to see. The gateway has no part in it: nothing of it
//! goes along, and nothing is kept for the next one.

use std::sync::Arc;
use std::time::Duration;

use reqwest::header::LOCATION;
use reqwest::{Client, Url, redirect};

use crate::files::SHOWN_IMAGE_BYTES;
use crate::picture::Picture;

const HTTPS: &str = "https";
const MOST_REDIRECTS: usize = 5;
/// For one address, from the connection to the last byte.
const PATIENCE: Duration = Duration::from_secs(20);

const NOT_LOADED: &str = "It did not load";
const NOT_SAFE: &str = "Its address is not safe";
const NO_PICTURE: &str = "It is no picture that can be shown";
const TOO_LARGE: &str = "It is too large to show";

pub(super) async fn picture(url: &str) -> Result<Arc<Picture>, &'static str> {
    read(url, |url| url.scheme() == HTTPS).await
}

/// `may_ask` is asked of the address, and of each one that it leads to before anything goes there.
async fn read(url: &str, may_ask: impl Fn(&Url) -> bool) -> Result<Arc<Picture>, &'static str> {
    let client = Client::builder()
        .no_proxy()
        .timeout(PATIENCE)
        .redirect(redirect::Policy::none())
        .referer(false)
        .build()
        .map_err(|_| NOT_LOADED)?;
    let mut url = Url::parse(url).map_err(|_| NOT_LOADED)?;
    for _ in 0..=MOST_REDIRECTS {
        if !may_ask(&url) {
            return Err(NOT_SAFE);
        }
        let asked = client.get(url.clone()).send().await;
        let mut response = asked.map_err(|_| NOT_LOADED)?;
        if response.status().is_redirection() {
            let next = response.headers().get(LOCATION);
            let next = next.and_then(|next| next.to_str().ok());
            let next = next.and_then(|next| url.join(next).ok());
            url = next.ok_or(NOT_LOADED)?;
            continue;
        }
        if !response.status().is_success() {
            return Err(NOT_LOADED);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| NOT_LOADED)? {
            if (bytes.len() + chunk.len()) as u64 > SHOWN_IMAGE_BYTES {
                return Err(TOO_LARGE);
            }
            bytes.extend_from_slice(&chunk);
        }
        return Picture::read(bytes).ok_or(NO_PICTURE);
    }
    Err(NOT_LOADED)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;
    use std::thread;

    use super::*;

    /// A server that answers each path in `answers`, and the heads of what it was asked.
    fn serve(answers: Vec<(&'static str, String, Vec<u8>)>) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let heard = asked.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("a connection");
                let mut head = [0; 2048];
                let length = stream.read(&mut head).expect("a request");
                let head = String::from_utf8_lossy(&head[..length]).to_lowercase();
                let path = head.split(' ').nth(1).unwrap_or_default().to_string();
                heard.lock().expect("heard").push(head);
                let answer = answers.iter().find(|(at, ..)| *at == path);
                let (_, status, body) = answer.expect("a known path");
                let head = format!(
                    "HTTP/1.1 {status}\r\nset-cookie: a=b\r\nconnection: close\r\n\
                     content-length: {}\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        (port, asked)
    }

    fn run<T>(work: impl Future<Output = T>) -> T {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        runtime.expect("a runtime").block_on(work)
    }

    fn png() -> Vec<u8> {
        b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x01".to_vec()
    }

    #[test]
    fn it_goes_where_it_is_led_with_nothing_of_his_and_takes_only_a_picture() {
        let large = [png(), vec![0; SHOWN_IMAGE_BYTES as usize]].concat();
        let ok = || "200 OK".to_string();
        let (port, asked) = serve(vec![
            ("/a", "302 Found\r\nlocation: /b".to_string(), Vec::new()),
            ("/b", ok(), png()),
            ("/page", ok(), b"<html>".to_vec()),
            ("/large", ok(), large),
            ("/none", "404 Not Found".to_string(), Vec::new()),
            (
                "/round",
                "302 Found\r\nlocation: /round".to_string(),
                Vec::new(),
            ),
        ]);
        let read = |path: &str| {
            let url = format!("http://127.0.0.1:{port}{path}");
            let picture = run(read(&url, |_| true));
            picture.map(|picture| (picture.width, picture.height))
        };
        assert_eq!(read("/a"), Ok((2, 1)));
        for head in asked.lock().expect("heard").iter() {
            for sent in ["authorization", "cookie", "referer"] {
                assert!(!head.contains(&format!("\r\n{sent}:")), "{head}");
            }
        }
        assert_eq!(read("/page"), Err(NO_PICTURE));
        assert_eq!(read("/large"), Err(TOO_LARGE));
        assert_eq!(read("/none"), Err(NOT_LOADED));
        assert_eq!(read("/round"), Err(NOT_LOADED));
    }

    #[test]
    fn nothing_goes_to_an_address_that_is_not_https() {
        let (plain, asked) = serve(Vec::new());
        let target = format!("http://127.0.0.1:{plain}/b");
        assert_eq!(run(picture(&target)).err(), Some(NOT_SAFE));

        // Nor to one that it is led to.
        let (first, _) = serve(vec![(
            "/a",
            format!("302 Found\r\nlocation: {target}"),
            Vec::new(),
        )]);
        let url = format!("http://127.0.0.1:{first}/a");
        let led = run(read(&url, |url| url.port() == Some(first)));
        assert_eq!(led.err(), Some(NOT_SAFE));
        assert!(asked.lock().expect("heard").is_empty());
    }
}
