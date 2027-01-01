//! The two approval settings of a gateway: the mode of a bot (`approvals.mode`) and the switch of
//! one chat (`yolo`). Both are read with `config.get`: what `session.info` says about a switch is
//! wrong after a restart of the gateway.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{Engine, Gateway, Note, Sessions};
use crate::OrtziCore;
use crate::gateway::link::LinkError;
use crate::gateway::wire::{Event, Method};
use crate::state::World;
use crate::view::Approval;

const MODE_KEY: &str = "approvals.mode";
/// The gateway's name for the switch. It is set with no `scope`: `global` would write the mode.
const SWITCH_KEY: &str = "yolo";
const ON: &str = "1";
const OFF: &str = "0";
/// The names of the modes at the gateway.
const MODES: [(&str, Approval); 3] = [
    ("manual", Approval::Manual),
    ("smart", Approval::Smart),
    ("off", Approval::Off),
];

/// What is under way with the approval settings.
#[derive(Default)]
pub(in crate::gateway) struct Changing {
    /// Bot id → changes of its mode that are on their way. While one is, what is read is old.
    modes: HashMap<String, u32>,
    /// Conversation id → changes of its switch that are on their way.
    switches: HashMap<String, u32>,
}

fn done(changes: &mut HashMap<String, u32>, id: &str) -> bool {
    let left = changes
        .get(id)
        .copied()
        .unwrap_or_default()
        .saturating_sub(1);
    if left == 0 {
        changes.remove(id);
        return true;
    }
    changes.insert(id.to_string(), left);
    false
}

impl Sessions {
    /// A change of these settings of a conversation goes out.
    pub(in crate::gateway) fn approving(&mut self, id: &str, mode: bool, switch: bool) {
        if mode && let Some(bot) = self.profile(id).map(str::to_string) {
            *self.approval.modes.entry(bot).or_default() += 1;
        }
        if switch {
            *self.approval.switches.entry(id.to_string()).or_default() += 1;
        }
    }

    /// The switch of a conversation that is about to be read again is not known until then.
    pub(in crate::gateway) fn forget_switch(&self, world: &mut World, id: &str) {
        if !self.approval.switches.contains_key(id) {
            set_switch(world, id, None);
        }
    }
}

/// What the gateway said about the settings.
pub(super) enum Told {
    /// Bot id and its mode, when it could be read.
    Mode(String, Option<Approval>),
    /// Conversation id and whether its switch is on, when it could be read.
    Switch(String, Option<bool>),
    /// A change was answered, and what it changed was read back.
    Set {
        conversation_id: String,
        /// A refusal gives its reason. `None`: the gateway was not reached.
        outcome: Result<(), Option<String>>,
        /// Set when the mode was to change: what it is now.
        mode: Option<Option<Approval>>,
        /// Set when the switch was to change: what it is now.
        switch: Option<Option<bool>>,
    },
}

fn set_mode(world: &mut World, bot: &str, mode: Option<Approval>) {
    let before = match mode {
        Some(mode) => world.approval_modes.insert(bot.to_string(), mode),
        None => world.approval_modes.remove(bot),
    };
    // A draft shows it, and it is not pushed.
    if before != mode {
        world.models_listed += 1;
    }
}

fn set_switch(world: &mut World, id: &str, on: Option<bool>) {
    match on {
        Some(on) => world.unasked.insert(id.to_string(), on),
        None => world.unasked.remove(id),
    };
}

impl Gateway {
    async fn approval_mode(&self, profile: &str) -> Option<Approval> {
        let params = json!({"profile": profile, "key": MODE_KEY});
        let answer: Value = self.rpc.call(Method::ConfigGet, params).await.ok()?;
        let word = answer["value"].as_str()?;
        MODES
            .iter()
            .find(|(name, _)| *name == word)
            .map(|(_, mode)| *mode)
    }

    /// Whether the switch of the live session is on.
    async fn switch(&self, profile: &str, live_id: &str) -> Option<bool> {
        let params = json!({"profile": profile, "session_id": live_id, "key": SWITCH_KEY});
        let answer: Value = self.rpc.call(Method::ConfigGet, params).await.ok()?;
        match answer["value"].as_str()? {
            ON => Some(true),
            OFF => Some(false),
            _ => None,
        }
    }

    /// Reads both settings of a conversation that was just resumed.
    pub(super) fn read_approvals(&self, profile: &str, id: &str, live_id: &str) {
        let gateway = self.clone();
        let (profile, id, live_id) = (profile.to_string(), id.to_string(), live_id.to_string());
        tokio::spawn(async move {
            let (mode, on) = tokio::join!(
                gateway.approval_mode(&profile),
                gateway.switch(&profile, &live_id),
            );
            gateway.note(Note::Approvals(Told::Mode(profile, mode)));
            gateway.note(Note::Approvals(Told::Switch(id, on)));
        });
    }

    /// For a conversation whose catch up is on its way and may have read the switch already. The
    /// mode of the bot is not forgotten, and a second read of it could undo what was heard since.
    pub(super) fn read_switch_again(&self, profile: &str, id: &str) {
        let gateway = self.clone();
        let (profile, id) = (profile.to_string(), id.to_string());
        tokio::spawn(async move {
            if let Ok(resumed) = gateway.attach(&profile, &id).await {
                let on = gateway.switch(&profile, &resumed.session_id).await;
                gateway.note(Note::Approvals(Told::Switch(id, on)));
            }
        });
    }

    /// The mode first: when it is refused, nothing has changed.
    async fn set_approval(
        &self,
        profile: &str,
        id: &str,
        mode: Option<Approval>,
        switch: Option<bool>,
    ) -> Told {
        let outcome = async {
            if let Some(mode) = mode {
                let word = MODES.iter().find(|(_, known)| *known == mode);
                let word = word.map(|(name, _)| *name).ok_or(LinkError::Failed)?;
                let params = json!({"profile": profile, "key": MODE_KEY, "value": word});
                let _: Value = self.rpc.call(Method::ConfigSet, params).await?;
            }
            if let Some(on) = switch {
                let live = self.attach(profile, id).await?.session_id;
                let value = if on { ON } else { OFF };
                let params = json!({
                    "profile": profile, "session_id": live, "key": SWITCH_KEY, "value": value,
                });
                let _: Value = self.rpc.call(Method::ConfigSet, params).await?;
            }
            Ok(())
        }
        .await
        .map_err(|error| match error {
            LinkError::Refused(reason) => Some(reason),
            _ => None,
        });
        let mode = match mode {
            Some(_) => Some(self.approval_mode(profile).await),
            None => None,
        };
        let switch = match switch {
            Some(_) => Some(match self.attach(profile, id).await {
                Ok(resumed) => self.switch(profile, &resumed.session_id).await,
                Err(_) => None,
            }),
            None => None,
        };
        Told::Set {
            conversation_id: id.to_string(),
            outcome,
            mode,
            switch,
        }
    }
}

impl Engine {
    /// Sends a change of the settings, behind what was sent in the conversation before it.
    pub(super) fn approve(
        &mut self,
        core: &OrtziCore,
        gateway: Option<&Gateway>,
        id: String,
        mode: Option<Approval>,
        switch: Option<bool>,
    ) {
        match self.reach(gateway, &id) {
            (Some(gateway), Some(profile)) => {
                let conversation = id.clone();
                self.in_order(&id, true, async move {
                    let told = gateway
                        .set_approval(&profile, &conversation, mode, switch)
                        .await;
                    gateway.note(Note::Approvals(told));
                });
            }
            _ => core.update(|world, _, _| {
                let told = Told::Set {
                    conversation_id: id,
                    outcome: Err(None),
                    mode: mode.map(|_| None),
                    switch: switch.map(|_| None),
                };
                apply(world, &mut self.sessions(), told);
            }),
        }
    }

    /// For a draft, which has no conversation to catch up.
    pub(super) fn read_mode(&self, gateway: Option<&Gateway>, bot: String) {
        let Some(gateway) = gateway.cloned() else {
            return;
        };
        tokio::spawn(async move {
            let mode = gateway.approval_mode(&bot).await;
            gateway.note(Note::Approvals(Told::Mode(bot, mode)));
        });
    }

    pub(super) fn told_approvals(&mut self, core: &OrtziCore, told: Told) {
        core.update(|world, _, _| apply(world, &mut self.sessions(), told));
    }

    /// A `session.info` of an attached chat names the mode of its bot. What it says about the
    /// switch is not taken.
    pub(super) fn heard_mode(&mut self, core: &OrtziCore, id: &str, event: &Event) {
        let Some(word) = event.payload["approval_mode"].as_str() else {
            return;
        };
        let Some(&(_, mode)) = MODES.iter().find(|(name, _)| *name == word) else {
            return;
        };
        core.update(|world, _, _| {
            let sessions = self.sessions();
            let Some(bot) = sessions.profile(id) else {
                return;
            };
            if !sessions.approval.modes.contains_key(bot) {
                set_mode(world, bot, Some(mode));
            }
        });
    }

    /// With the connection gone, what was read may not hold any more.
    pub(super) fn forget_approvals(&mut self, core: &OrtziCore) {
        core.update(|world, _, _| {
            world.approval_modes.clear();
            world.unasked.clear();
            world.models_listed += 1;
        });
    }
}

fn apply(world: &mut World, sessions: &mut Sessions, told: Told) {
    match told {
        Told::Mode(bot, mode) => {
            if mode.is_some() && !sessions.approval.modes.contains_key(&bot) {
                set_mode(world, &bot, mode);
            }
        }
        Told::Switch(id, on) => {
            if on.is_some() && !sessions.approval.switches.contains_key(&id) {
                set_switch(world, &id, on);
            }
        }
        Told::Set {
            conversation_id,
            outcome,
            mode,
            switch,
        } => {
            let bot = sessions.profile(&conversation_id).map(str::to_string);
            if let (Some(mode), Some(bot)) = (mode, bot)
                && done(&mut sessions.approval.modes, &bot)
            {
                set_mode(world, &bot, mode);
            }
            if let Some(on) = switch
                && done(&mut sessions.approval.switches, &conversation_id)
            {
                set_switch(world, &conversation_id, on);
            }
            if let Err(reason) = outcome {
                world.say_not_taken(&conversation_id, "approval setting", reason.as_deref());
            }
        }
    }
}
