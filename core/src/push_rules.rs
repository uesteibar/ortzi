//! When the phone rings: the rules of `docs/push.md`, section 5. Pure and on the core's clock, so
//! no test waits for real. What they decide to send comes out as `Out`s, in order.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::Clock;
use serde::{Deserialize, Serialize};

/// No second alerting `show` for a conversation within this.
pub const ALERT_GAP_MS: i64 = 2 * 60 * 1000;
/// A device with no beat for this long is away.
pub const AWAY_AFTER_MS: i64 = 60 * 1000;
/// The longest `text` of a `show`, in characters.
pub const TEXT_CHARS: usize = 140;
/// The longest plaintext of a message, in bytes.
pub const PAYLOAD_BYTES: usize = 2800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Approval,
    Question,
    Sudo,
    Secret,
    Vault,
    Reply,
}

impl Kind {
    /// The kind of an item from the `extra.kind` of `on_session_prompt`. `None`: not one that a
    /// person answers here.
    pub fn of_prompt(kind: &str) -> Option<Self> {
        match kind {
            "approval" => Some(Kind::Approval),
            "clarify" => Some(Kind::Question),
            "sudo" => Some(Kind::Sudo),
            "secret" => Some(Kind::Secret),
            vault if vault.starts_with("vault.") => Some(Kind::Vault),
            _ => None,
        }
    }
}

/// Where an item is, with the names that the phone shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub conversation: String,
    pub profile: String,
    pub bot: String,
    pub title: String,
    pub bot_chat: bool,
}

/// What a hook says, once read.
#[derive(Debug, Clone, PartialEq)]
pub enum Hook {
    Prompt {
        place: Place,
        prompt_id: String,
        kind: Kind,
        text: String,
        deadline_ms: Option<i64>,
    },
    Settled {
        prompt_id: String,
    },
    /// A turn of a bot chat ended well, with this reply.
    Reply {
        place: Place,
        text: String,
    },
}

/// A bot's two switches (`docs/push.md`, section 2). Both are on until he turns one off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switches {
    pub bot_chat: bool,
    pub sessions: bool,
}

impl Default for Switches {
    fn default() -> Self {
        Self {
            bot_chat: true,
            sessions: true,
        }
    }
}

impl Switches {
    fn allow(&self, bot_chat: bool) -> bool {
        if bot_chat {
            self.bot_chat
        } else {
            self.sessions
        }
    }
}

/// The plaintext of a `show`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Show {
    pub v: u8,
    #[serde(rename = "type")]
    pub kind_of_message: &'static str,
    pub conversation: String,
    pub profile: String,
    pub bot: String,
    pub title: String,
    pub bot_chat: bool,
    pub kind: Kind,
    pub text: String,
    pub count: u32,
    pub alert: bool,
    pub at: i64,
}

/// A message to every device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Show(Show),
    Clear { conversation: String },
}

impl Out {
    pub fn conversation(&self) -> &str {
        match self {
            Out::Show(show) => &show.conversation,
            Out::Clear { conversation } => conversation,
        }
    }

    /// The plaintext, at most `PAYLOAD_BYTES`: a long text or title is shortened to fit.
    pub fn payload(&self) -> Vec<u8> {
        let show = match self {
            Out::Clear { conversation } => {
                let clear =
                    serde_json::json!({"v": 1, "type": "clear", "conversation": conversation});
                return clear.to_string().into_bytes();
            }
            Out::Show(show) => show,
        };
        let mut show = show.clone();
        loop {
            let bytes = serde_json::to_vec(&show).expect("a show is JSON");
            if bytes.len() <= PAYLOAD_BYTES {
                return bytes;
            }
            if !shorten(&mut show.text) && !shorten(&mut show.title) {
                // Only the ids and names are left, which the gateway keeps short.
                return bytes;
            }
        }
    }

    /// `Urgency: high` for a `show`, `normal` for a `clear`.
    pub fn urgency(&self) -> &'static str {
        match self {
            Out::Show(_) => "high",
            Out::Clear { .. } => "normal",
        }
    }
}

/// Takes a tenth off a text, ending it with an ellipsis. False when nothing is left to take.
fn shorten(text: &mut String) -> bool {
    let chars = text.chars().count();
    if chars <= 1 {
        return false;
    }
    let keep = chars - chars.div_ceil(10).max(2);
    *text = text.chars().take(keep).collect::<String>() + "…";
    true
}

/// The first line of a text, at most `TEXT_CHARS` characters.
pub fn one_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    let line = line.unwrap_or_default();
    if line.chars().count() <= TEXT_CHARS {
        return line.to_string();
    }
    line.chars().take(TEXT_CHARS - 1).collect::<String>() + "…"
}

#[derive(Debug)]
struct Item {
    /// The prompt's id. A reply has none.
    prompt_id: Option<String>,
    kind: Kind,
    text: String,
    deadline_ms: Option<i64>,
    /// When it opened among all items: the newest is shown.
    order: u64,
    /// Opened while he was there, and on no phone yet.
    held: bool,
}

#[derive(Debug)]
struct Conv {
    place: Place,
    items: Vec<Item>,
    /// The phone has a notification of it: the last message was a `show`.
    shown: bool,
    last_alert_ms: Option<i64>,
}

#[derive(Debug)]
struct Device {
    active: bool,
    beat_ms: i64,
}

pub struct Rules {
    clock: Arc<dyn Clock>,
    /// Sorted, so that what goes out at once goes out in one order.
    convs: BTreeMap<String, Conv>,
    devices: HashMap<String, Device>,
    switches: HashMap<String, Switches>,
    order: u64,
    /// Whether a device was active after the last change.
    was_active: bool,
    /// Explicit quiet flag used by the Mac shell (`mac_active || others_active`).
    quiet_override: bool,
}

impl Rules {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            convs: BTreeMap::new(),
            devices: HashMap::new(),
            switches: HashMap::new(),
            order: 0,
            was_active: false,
            quiet_override: false,
        }
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }

    pub fn switches(&self, profile: &str) -> Switches {
        self.switches.get(profile).copied().unwrap_or_default()
    }

    /// A bot's switches, from now on. An item held while he was there is dropped when its switch
    /// goes off; a notification that is up stays until its next change.
    pub fn set_switches(&mut self, profile: &str, switches: Switches) {
        self.switches.insert(profile.to_string(), switches);
        self.convs.retain(|_, conv| {
            if conv.place.profile != profile || switches.allow(conv.place.bot_chat) {
                return true;
            }
            conv.items.retain(|item| !item.held);
            conv.shown || !conv.items.is_empty()
        });
    }

    pub fn hook(&mut self, hook: Hook) -> Vec<Out> {
        let mut outs = Vec::new();
        self.expire(&mut outs);
        match hook {
            Hook::Prompt {
                place,
                prompt_id,
                kind,
                text,
                deadline_ms,
            } => {
                let known = self.convs.values().flat_map(|c| &c.items);
                if known
                    .into_iter()
                    .any(|i| i.prompt_id.as_ref() == Some(&prompt_id))
                {
                    return outs;
                }
                let item = self.item(Some(prompt_id), kind, &text, deadline_ms);
                self.open(place, item, &mut outs);
            }
            Hook::Reply { place, text } if place.bot_chat => {
                if let Some(conv) = self.convs.get_mut(&place.conversation) {
                    conv.items.retain(|item| item.kind != Kind::Reply);
                }
                let item = self.item(None, Kind::Reply, &text, None);
                self.open(place, item, &mut outs);
            }
            Hook::Reply { .. } => {}
            Hook::Settled { prompt_id } => {
                let owner = self.convs.iter_mut().find_map(|(id, conv)| {
                    let at = conv
                        .items
                        .iter()
                        .position(|item| item.prompt_id.as_ref() == Some(&prompt_id))?;
                    conv.items.remove(at);
                    Some(id.clone())
                });
                if let Some(id) = owner {
                    self.closed(&id, &mut outs);
                }
            }
        }
        self.settle(&mut outs);
        outs
    }

    /// A device's report. Answers what to send and whether another device is active.
    pub fn presence(
        &mut self,
        device: &str,
        active: bool,
        open: Option<String>,
    ) -> (Vec<Out>, bool) {
        let mut outs = Vec::new();
        self.expire(&mut outs);
        let beat_ms = self.now();
        if let Some(open) = &open {
            let had_reply = self.convs.get_mut(open).is_some_and(|conv| {
                let before = conv.items.len();
                conv.items.retain(|item| item.kind != Kind::Reply);
                conv.items.len() < before
            });
            if had_reply {
                self.closed(open, &mut outs);
            }
        }
        let report = Device { active, beat_ms };
        self.devices.insert(device.to_string(), report);
        self.settle(&mut outs);
        let now = self.now();
        let others = self.devices.iter().filter(|(id, _)| id.as_str() != device);
        let others_active = others.into_iter().any(|(_, d)| is_active(d, now));
        (outs, others_active)
    }

    /// A device that signed out says nothing more.
    pub fn forget_device(&mut self, device: &str) -> Vec<Out> {
        let mut outs = Vec::new();
        self.expire(&mut outs);
        self.devices.remove(device);
        self.settle(&mut outs);
        outs
    }

    /// Time passed: prompts past their deadline close, and silent devices go away.
    pub fn tick(&mut self) -> Vec<Out> {
        let mut outs = Vec::new();
        self.expire(&mut outs);
        self.settle(&mut outs);
        outs
    }

    /// Sets an explicit quiet state (used by the Mac: true while active on Mac or another device).
    /// When `quiet` turns from true to false, every conversation with an open item rings.
    pub fn set_quiet(&mut self, quiet: bool) -> Vec<Out> {
        let mut outs = Vec::new();
        self.expire(&mut outs);
        self.quiet_override = quiet;
        self.settle(&mut outs);
        outs
    }

    /// Closes every open item of `conversation` (e.g. when opened on the Mac).
    pub fn close_conversation(&mut self, conversation: &str) -> Vec<Out> {
        let mut outs = Vec::new();
        self.expire(&mut outs);
        let had = self.convs.get_mut(conversation).is_some_and(|conv| {
            let had = !conv.items.is_empty();
            conv.items.clear();
            had
        });
        if had {
            self.closed(conversation, &mut outs);
        }
        self.settle(&mut outs);
        outs
    }

    /// Closes any reply item in `conversation` (e.g. when another device reads that bot chat).
    pub fn close_reply(&mut self, conversation: &str) -> Vec<Out> {
        let mut outs = Vec::new();
        self.expire(&mut outs);
        let had = self.convs.get_mut(conversation).is_some_and(|conv| {
            let before = conv.items.len();
            conv.items.retain(|item| item.kind != Kind::Reply);
            conv.items.len() < before
        });
        if had {
            self.closed(conversation, &mut outs);
        }
        self.settle(&mut outs);
        outs
    }

    fn item(
        &mut self,
        prompt_id: Option<String>,
        kind: Kind,
        text: &str,
        deadline: Option<i64>,
    ) -> Item {
        self.order += 1;
        Item {
            prompt_id,
            kind,
            text: one_line(text),
            deadline_ms: deadline,
            order: self.order,
            held: false,
        }
    }

    fn anyone_active(&self) -> bool {
        if self.quiet_override {
            return true;
        }
        let now = self.now();
        self.devices.values().any(|d| is_active(d, now))
    }

    fn open(&mut self, place: Place, mut item: Item, outs: &mut Vec<Out>) {
        if !self.switches(&place.profile).allow(place.bot_chat) {
            return;
        }
        let quiet = self.anyone_active();
        item.held = quiet;
        let id = place.conversation.clone();
        let conv = self.convs.entry(id.clone()).or_insert_with(|| Conv {
            place: place.clone(),
            items: Vec::new(),
            shown: false,
            last_alert_ms: None,
        });
        conv.place = place;
        conv.items.push(item);
        if !quiet {
            self.show(&id, true, outs);
        }
    }

    /// An item of the conversation closed: the phone's notification follows at once.
    fn closed(&mut self, id: &str, outs: &mut Vec<Out>) {
        let Some(conv) = self.convs.get_mut(id) else {
            return;
        };
        if conv.shown && !conv.items.is_empty() {
            self.show(id, false, outs);
        } else if conv.shown {
            conv.shown = false;
            outs.push(Out::Clear {
                conversation: id.to_string(),
            });
        }
        let conv = &self.convs[id];
        if !conv.shown && conv.items.is_empty() {
            self.convs.remove(id);
        }
    }

    /// A `show` of the newest item. `ring`: it may alert, if none did within `ALERT_GAP_MS`.
    fn show(&mut self, id: &str, ring: bool, outs: &mut Vec<Out>) {
        let now = self.now();
        let Some(conv) = self.convs.get_mut(id) else {
            return;
        };
        let Some(newest) = conv.items.iter().max_by_key(|item| item.order) else {
            return;
        };
        let alert = ring && conv.last_alert_ms.is_none_or(|at| now - at >= ALERT_GAP_MS);
        let show = Show {
            v: 1,
            kind_of_message: "show",
            conversation: id.to_string(),
            profile: conv.place.profile.clone(),
            bot: conv.place.bot.clone(),
            title: conv.place.title.clone(),
            bot_chat: conv.place.bot_chat,
            kind: newest.kind,
            text: newest.text.clone(),
            count: conv.items.len() as u32,
            alert,
            at: now,
        };
        if alert {
            conv.last_alert_ms = Some(now);
        }
        conv.shown = true;
        for item in &mut conv.items {
            item.held = false;
        }
        outs.push(Out::Show(show));
    }

    /// Closes the prompts whose deadline has passed.
    fn expire(&mut self, outs: &mut Vec<Out>) {
        let now = self.now();
        let mut changed = Vec::new();
        for (id, conv) in &mut self.convs {
            let before = conv.items.len();
            conv.items
                .retain(|item| item.deadline_ms.is_none_or(|at| at > now));
            if conv.items.len() < before {
                changed.push(id.clone());
            }
        }
        for id in changed {
            self.closed(&id, outs);
        }
    }

    /// When the last active device went away, every conversation with an open item rings.
    fn settle(&mut self, outs: &mut Vec<Out>) {
        let active = self.anyone_active();
        let went_away = self.was_active && !active;
        self.was_active = active;
        if !went_away {
            return;
        }
        let waiting: Vec<String> = self.convs.keys().cloned().collect();
        for id in waiting {
            self.show(&id, true, outs);
        }
    }
}

fn is_active(device: &Device, now: i64) -> bool {
    device.active && now - device.beat_ms < AWAY_AFTER_MS
}

#[cfg(test)]
mod tests {
    use crate::ManualClock;

    use super::*;

    const START: i64 = 1_800_000_000_000;
    const PHONE: &str = "phone-1";
    const MAC: &str = "mac-1";
    const SESSION: &str = "local-session";
    const CHAT: &str = "local-chat";

    struct Test {
        clock: Arc<ManualClock>,
        rules: Rules,
    }

    fn setup() -> Test {
        let clock = Arc::new(ManualClock::new(START));
        let rules = Rules::new(clock.clone());
        Test { clock, rules }
    }

    fn place(conversation: &str, bot_chat: bool) -> Place {
        Place {
            conversation: conversation.to_string(),
            profile: "alpha".to_string(),
            bot: "Alpha".to_string(),
            title: if bot_chat { "Bot chat" } else { "Atlas notes" }.to_string(),
            bot_chat,
        }
    }

    fn prompt(conversation: &str, id: &str, kind: Kind, text: &str) -> Hook {
        Hook::Prompt {
            place: place(conversation, conversation == CHAT),
            prompt_id: id.to_string(),
            kind,
            text: text.to_string(),
            deadline_ms: None,
        }
    }

    fn approval(id: &str) -> Hook {
        prompt(SESSION, id, Kind::Approval, "recursive delete: rm -rf ./x")
    }

    fn settled(id: &str) -> Hook {
        Hook::Settled {
            prompt_id: id.to_string(),
        }
    }

    fn reply(text: &str) -> Hook {
        Hook::Reply {
            place: place(CHAT, true),
            text: text.to_string(),
        }
    }

    /// `(conversation, kind, count, alert)` of each show, `(conversation, "clear")` of a clear.
    fn said(outs: &[Out]) -> Vec<String> {
        outs.iter()
            .map(|out| match out {
                Out::Show(s) => {
                    let kind = serde_json::to_value(s.kind).unwrap();
                    let alert = if s.alert { "alert" } else { "silent" };
                    format!(
                        "show {} {} {} {alert}",
                        s.conversation,
                        kind.as_str().unwrap(),
                        s.count
                    )
                }
                Out::Clear { conversation } => format!("clear {conversation}"),
            })
            .collect()
    }

    impl Test {
        fn hook(&mut self, hook: Hook) -> Vec<String> {
            said(&self.rules.hook(hook))
        }

        fn presence(&mut self, device: &str, active: bool, open: Option<&str>) -> Vec<String> {
            said(
                &self
                    .rules
                    .presence(device, active, open.map(str::to_string))
                    .0,
            )
        }

        fn after(&mut self, ms: i64) -> Vec<String> {
            self.clock.advance(ms);
            said(&self.rules.tick())
        }
    }

    #[test]
    fn an_item_rings_at_once_while_nobody_is_there() {
        let mut t = setup();
        let outs = t.rules.hook(approval("p1"));
        let Out::Show(show) = &outs[0] else {
            panic!("a show: {outs:?}")
        };
        let payload: serde_json::Value = serde_json::from_slice(&outs[0].payload()).unwrap();
        assert_eq!(
            payload,
            serde_json::json!({
                "v": 1, "type": "show", "conversation": SESSION, "profile": "alpha",
                "bot": "Alpha", "title": "Atlas notes", "bot_chat": false, "kind": "approval",
                "text": "recursive delete: rm -rf ./x", "count": 1, "alert": true, "at": START,
            })
        );
        assert_eq!(show.at, START);
        assert_eq!(outs[0].urgency(), "high");
    }

    #[test]
    fn nothing_is_sent_while_a_device_is_active() {
        let mut t = setup();
        assert!(t.presence(PHONE, true, None).is_empty());
        assert!(t.hook(approval("p1")).is_empty());
        assert!(t.hook(reply("Done.")).is_empty());
        // Beats keep him there.
        assert!(t.after(30_000).is_empty());
        assert!(t.presence(PHONE, true, None).is_empty());
        assert!(t.after(50_000).is_empty());
    }

    #[test]
    fn a_held_item_rings_when_he_goes_away() {
        let mut t = setup();
        t.presence(MAC, true, None);
        t.hook(approval("p1"));
        assert_eq!(
            t.presence(MAC, false, None),
            ["show local-session approval 1 alert"]
        );
    }

    #[test]
    fn a_device_with_no_beat_for_60_seconds_is_away() {
        let mut t = setup();
        t.presence(PHONE, true, None);
        t.hook(approval("p1"));
        assert!(t.after(59_999).is_empty());
        assert_eq!(t.after(1), ["show local-session approval 1 alert"]);
    }

    #[test]
    fn going_away_rings_every_conversation_with_an_open_item_once() {
        let mut t = setup();
        t.presence(PHONE, true, None);
        t.hook(approval("p1"));
        t.hook(approval("p2"));
        t.hook(reply("Done."));
        assert_eq!(
            t.presence(PHONE, false, None),
            [
                "show local-chat reply 1 alert",
                "show local-session approval 2 alert"
            ]
        );
        assert!(t.after(120_000).is_empty());
    }

    #[test]
    fn only_the_last_device_going_away_rings() {
        let mut t = setup();
        t.presence(PHONE, true, None);
        let (_, others) = t.rules.presence(MAC, true, None);
        assert!(others);
        t.hook(approval("p1"));
        assert!(t.presence(PHONE, false, None).is_empty());
        let (outs, others) = t.rules.presence(MAC, false, None);
        assert!(!others);
        assert_eq!(said(&outs), ["show local-session approval 1 alert"]);
    }

    #[test]
    fn a_conversation_alerts_once_in_2_minutes() {
        let mut t = setup();
        assert_eq!(
            t.hook(approval("p1")),
            ["show local-session approval 1 alert"]
        );
        t.clock.advance(30_000);
        assert_eq!(
            t.hook(approval("p2")),
            ["show local-session approval 2 silent"]
        );
        t.clock.advance(89_999);
        let question = prompt(SESSION, "q1", Kind::Question, "Which colour?");
        assert_eq!(t.hook(question), ["show local-session question 3 silent"]);
        t.clock.advance(1);
        let sudo = prompt(SESSION, "s1", Kind::Sudo, "Password for sudo");
        assert_eq!(t.hook(sudo), ["show local-session sudo 4 alert"]);
        // Another conversation has its own 2 minutes.
        assert_eq!(t.hook(reply("Done.")), ["show local-chat reply 1 alert"]);
    }

    #[test]
    fn a_held_item_rings_even_when_a_silent_show_went_out_before() {
        let mut t = setup();
        t.hook(approval("p1"));
        t.clock.advance(150_000);
        t.presence(PHONE, true, None);
        t.hook(approval("p2"));
        // Closing an item sends the silent show at once, active or not.
        assert_eq!(
            t.hook(settled("p1")),
            ["show local-session approval 1 silent"]
        );
        assert_eq!(
            t.presence(PHONE, false, None),
            ["show local-session approval 1 alert"]
        );
    }

    #[test]
    fn a_change_of_count_sends_a_silent_show_of_the_newest_item() {
        let mut t = setup();
        t.hook(approval("p1"));
        t.hook(prompt(SESSION, "q1", Kind::Question, "Which colour?"));
        let outs = t.rules.hook(settled("q1"));
        assert_eq!(said(&outs), ["show local-session approval 1 silent"]);
        let Out::Show(show) = &outs[0] else { panic!() };
        assert_eq!(show.text, "recursive delete: rm -rf ./x");
        // A settled prompt that is not known changes nothing.
        assert!(t.hook(settled("q1")).is_empty());
    }

    #[test]
    fn the_last_item_closing_sends_a_clear() {
        let mut t = setup();
        t.hook(approval("p1"));
        let outs = t.rules.hook(settled("p1"));
        assert_eq!(said(&outs), ["clear local-session"]);
        assert_eq!(outs[0].urgency(), "normal");
        let payload: serde_json::Value = serde_json::from_slice(&outs[0].payload()).unwrap();
        assert_eq!(
            payload,
            serde_json::json!({"v": 1, "type": "clear", "conversation": SESSION})
        );
        // Also while he is there.
        t.hook(approval("p2"));
        t.presence(PHONE, true, None);
        assert_eq!(t.hook(settled("p2")), ["clear local-session"]);
    }

    #[test]
    fn an_item_closed_before_it_rang_sends_nothing() {
        let mut t = setup();
        t.presence(PHONE, true, None);
        t.hook(approval("p1"));
        assert!(t.hook(settled("p1")).is_empty());
        assert!(t.presence(PHONE, false, None).is_empty());
    }

    #[test]
    fn a_prompt_past_its_deadline_closes() {
        let mut t = setup();
        let mut question = prompt(SESSION, "q1", Kind::Question, "Which colour?");
        if let Hook::Prompt { deadline_ms, .. } = &mut question {
            *deadline_ms = Some(START + 90_000);
        }
        t.hook(question);
        assert!(t.after(89_999).is_empty());
        assert_eq!(t.after(1), ["clear local-session"]);
    }

    #[test]
    fn a_reply_closes_when_a_device_opens_its_chat() {
        let mut t = setup();
        assert_eq!(
            t.hook(reply("Hello from the bot chat.")),
            ["show local-chat reply 1 alert"]
        );
        assert!(t.presence(PHONE, true, Some(SESSION)).is_empty());
        assert_eq!(t.presence(PHONE, true, Some(CHAT)), ["clear local-chat"]);
    }

    #[test]
    fn a_reply_counts_once_beside_the_prompts_of_its_chat() {
        let mut t = setup();
        t.hook(prompt(
            CHAT,
            "p1",
            Kind::Approval,
            "recursive delete: rm -rf ./x",
        ));
        t.clock.advance(1000);
        assert_eq!(t.hook(reply("First.")), ["show local-chat reply 2 silent"]);
        assert_eq!(t.hook(reply("Second.")), ["show local-chat reply 2 silent"]);
        assert_eq!(
            t.presence(PHONE, false, Some(CHAT)),
            ["show local-chat approval 1 silent"]
        );
    }

    #[test]
    fn a_reply_in_a_session_opens_nothing() {
        let mut t = setup();
        let in_session = Hook::Reply {
            place: place(SESSION, false),
            text: "Done.".to_string(),
        };
        assert!(t.hook(in_session).is_empty());
        t.presence(PHONE, true, None);
        assert!(t.presence(PHONE, false, None).is_empty());
    }

    #[test]
    fn a_bot_chat_item_opens_only_with_its_bot_chat_switch_on() {
        let mut t = setup();
        let off = Switches {
            bot_chat: false,
            sessions: true,
        };
        t.rules.set_switches("alpha", off);
        assert!(t.hook(reply("Done.")).is_empty());
        assert!(t.hook(prompt(CHAT, "p1", Kind::Approval, "rm")).is_empty());
        assert_eq!(
            t.hook(approval("p2")),
            ["show local-session approval 1 alert"]
        );
        // Another bot keeps its own switches.
        let mut other = place(CHAT, true);
        other.profile = "beta".to_string();
        let beta = Hook::Reply {
            place: other,
            text: "Done.".to_string(),
        };
        assert_eq!(t.hook(beta), ["show local-chat reply 1 alert"]);
    }

    #[test]
    fn a_session_prompt_opens_only_with_its_sessions_switch_on() {
        let mut t = setup();
        let off = Switches {
            bot_chat: true,
            sessions: false,
        };
        t.rules.set_switches("alpha", off);
        assert!(t.hook(approval("p1")).is_empty());
        assert!(t.hook(settled("p1")).is_empty());
        assert_eq!(t.hook(reply("Done.")), ["show local-chat reply 1 alert"]);
        t.rules.set_switches("alpha", Switches::default());
        assert_eq!(
            t.hook(approval("p2")),
            ["show local-session approval 1 alert"]
        );
    }

    #[test]
    fn a_held_item_is_dropped_when_its_switch_goes_off() {
        let mut t = setup();
        t.presence(PHONE, true, None);
        t.hook(approval("p1"));
        t.hook(reply("Done."));
        let off = Switches {
            bot_chat: true,
            sessions: false,
        };
        t.rules.set_switches("alpha", off);
        assert_eq!(
            t.presence(PHONE, false, None),
            ["show local-chat reply 1 alert"]
        );
        assert!(t.hook(settled("p1")).is_empty());
    }

    #[test]
    fn a_notification_that_is_up_stays_until_its_next_change() {
        let mut t = setup();
        t.hook(approval("p1"));
        let off = Switches {
            bot_chat: true,
            sessions: false,
        };
        t.rules.set_switches("alpha", off);
        assert!(t.hook(approval("p2")).is_empty());
        assert_eq!(t.hook(settled("p1")), ["clear local-session"]);
    }

    #[test]
    fn a_prompt_heard_twice_opens_once() {
        let mut t = setup();
        t.hook(approval("p1"));
        assert!(t.hook(approval("p1")).is_empty());
        assert_eq!(t.hook(settled("p1")), ["clear local-session"]);
    }

    #[test]
    fn text_is_one_line_of_140_characters_and_a_payload_fits_2800_bytes() {
        let long = format!("{}\nsecond line", "é".repeat(300));
        let text = one_line(&long);
        assert_eq!(text.chars().count(), 140);
        assert!(text.ends_with('…'));
        assert_eq!(one_line("\n  first \nsecond"), "first");

        let mut t = setup();
        let mut hook = approval("p1");
        if let Hook::Prompt { place, .. } = &mut hook {
            place.title = "名".repeat(2000);
        }
        let outs = t.rules.hook(hook);
        let payload = outs[0].payload();
        assert!(payload.len() <= PAYLOAD_BYTES, "{}", payload.len());
        let read: serde_json::Value = serde_json::from_slice(&payload).unwrap();
        assert!(read["title"].as_str().unwrap().ends_with('…'));
    }

    #[test]
    fn set_quiet_holds_and_releases_notices_and_close_conversation_clears_all() {
        let mut t = setup();
        assert!(said(&t.rules.set_quiet(true)).is_empty());
        assert!(t.hook(approval("p1")).is_empty());
        assert!(t.hook(reply("Done.")).is_empty());
        // Opening the bot chat while quiet drops its held reply silently.
        assert!(said(&t.rules.close_conversation(CHAT)).is_empty());
        // Leaving quiet rings only the remaining open session prompt.
        assert_eq!(
            said(&t.rules.set_quiet(false)),
            ["show local-session approval 1 alert"]
        );
        // Opening that session on the Mac removes its notification.
        assert_eq!(
            said(&t.rules.close_conversation(SESSION)),
            ["clear local-session"]
        );
    }

    #[test]
    fn close_reply_leaves_open_prompt_as_silent_show() {
        let mut t = setup();
        assert_eq!(
            t.hook(prompt(CHAT, "p1", Kind::Approval, "rm")),
            ["show local-chat approval 1 alert"]
        );
        assert_eq!(t.hook(reply("Done.")), ["show local-chat reply 2 silent"]);
        assert_eq!(
            said(&t.rules.close_reply(CHAT)),
            ["show local-chat approval 1 silent"]
        );
    }
}
