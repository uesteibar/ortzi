//! The skills and commands of each session and bot: read when they are first of use, and again
//! once the gateway says that they changed, or after a new connection.

use std::collections::{HashMap, HashSet};

use serde_json::json;

use super::{Engine, Gateway, Note};
use crate::OrtziCore;
use crate::gateway::link::LinkError;
use crate::gateway::wire::{CommandsCatalog, Method};
use crate::slash::{Catalog, Scope};

/// Which catalogs are as the gateway has them now, and which are on their way.
#[derive(Default)]
pub(super) struct Catalogs {
    /// Grows each time what the gateway has may have changed: an answer from before is old.
    era: u64,
    fresh: HashSet<Scope>,
    /// The asks on their way, with the era of each.
    asked: HashMap<Scope, u64>,
}

impl Gateway {
    async fn catalog(&self, profile: &str, live_id: Option<&str>) -> Result<Catalog, LinkError> {
        let mut params = json!({"profile": profile});
        if let Some(live_id) = live_id {
            params["session_id"] = json!(live_id);
        }
        let method = Method::CommandsCatalog;
        let answer: CommandsCatalog = self.rpc.call(method, params).await?;
        Ok(answer.into())
    }
}

impl Engine {
    /// Reads the catalog, unless it is as the gateway has it or on its way. That of a session
    /// waits for the session to be taken up.
    pub(super) fn read_catalog(&mut self, gateway: Option<&Gateway>, scope: Scope) {
        let era = self.catalogs.era;
        if self.catalogs.fresh.contains(&scope) || self.catalogs.asked.get(&scope) == Some(&era) {
            return;
        }
        let Some(gateway) = gateway.cloned() else {
            return;
        };
        let (profile, live_id) = match &scope {
            Scope::Bot(bot) => (bot.clone(), None),
            Scope::Conversation(id) => {
                let profile = self.sessions().profile(id).map(str::to_string);
                let live_id = self.tasks.live_id(id).map(str::to_string);
                let (Some(profile), Some(live_id)) = (profile, live_id) else {
                    return;
                };
                (profile, Some(live_id))
            }
        };
        self.catalogs.asked.insert(scope.clone(), era);
        tokio::spawn(async move {
            let answer = gateway.catalog(&profile, live_id.as_deref()).await;
            gateway.note(Note::Catalog(scope, era, answer));
        });
    }

    pub(super) fn told_catalog(
        &mut self,
        core: &OrtziCore,
        scope: Scope,
        era: u64,
        answer: Result<Catalog, LinkError>,
    ) {
        if self.catalogs.asked.get(&scope) == Some(&era) {
            self.catalogs.asked.remove(&scope);
        }
        let catalog = match answer {
            Ok(catalog) => catalog,
            // The gateway has none to give: no list, and it is not asked at each key.
            Err(LinkError::Refused(_) | LinkError::Failed) => Catalog::default(),
            // Asked again at the next key.
            Err(_) => return,
        };
        if era == self.catalogs.era {
            self.catalogs.fresh.insert(scope.clone());
        }
        core.update(|world, _, _| {
            if world.catalogs.get(&scope) != Some(&catalog) {
                world.catalogs.insert(scope, catalog);
                world.models_listed += 1;
            }
        });
    }

    /// The gateway may have other skills now. What is held is shown until it is read again,
    /// which the next look at a list does.
    pub(super) fn catalogs_changed(&mut self, core: &OrtziCore) {
        self.catalogs.era += 1;
        self.catalogs.fresh.clear();
        core.update(|world, _, _| world.models_listed += 1);
    }
}
