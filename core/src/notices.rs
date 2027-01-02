//! Mac notification engine (`docs/push.md`, section 6): watches the core's own gateway state,
//! feeds the shared notification rules (`crate::push_rules::Rules`), and emits `Notice` events for
//! the desktop shell to mirror (show, replace in place, or remove, with `alert` true or false).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::Clock;
use crate::gateway::silent;
use crate::push::{BotSwitches, PushPresenceSnapshot};
use crate::push_rules::{Hook, Kind, Out, Place, Rules, Show, Switches, one_line};
use crate::state::{Conv, World};
use crate::view::{ConnectionState, ConversationKind, ItemBody, Notice, Request, SecretKind};
use crate::webpush::PushKind;

const BOT_CHAT_TITLE: &str = "Bot chat";

#[derive(Default)]
struct SeenConv {
    /// Currently open request id on `conv.request`, if any.
    request_id: Option<String>,
    /// `(item_id, one_line_text, finished_reply_count)` of the newest finished reply in a bot chat.
    last_reply: Option<(String, String, usize)>,
    /// Previous `conv.unread`, to detect read-elsewhere transitions on bot chats.
    was_unread: bool,
    /// True after `OrtziCore::stop` until a new turn begins, so a stopped turn opens nothing.
    suppress_stopped: bool,
    /// Number of user items at the time of stop, to know when a new turn starts.
    stopped_user_count: usize,
}

pub(crate) struct MacNotices {
    rules: Rules,
    enabled: bool,
    baseline_ready: bool,
    seen: HashMap<String, SeenConv>,
    applied_switches: BTreeMap<String, BotSwitches>,
    shown: HashSet<String>,
    last_viewing: Option<String>,
    last_mac_active: bool,
}

impl MacNotices {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            rules: Rules::new(clock),
            enabled: false,
            baseline_ready: false,
            seen: HashMap::new(),
            applied_switches: BTreeMap::new(),
            shown: HashSet::new(),
            last_viewing: None,
            last_mac_active: false,
        }
    }

    /// Marks `conversation_id` as stopped so any partial reply closed by `stop` opens no notice.
    pub fn note_stopped(&mut self, world: &World, conversation_id: &str) {
        let Some(conv) = world.conv(conversation_id) else {
            return;
        };
        let entry = self.seen.entry(conversation_id.to_string()).or_default();
        entry.suppress_stopped = true;
        entry.stopped_user_count = user_count(conv);
        if conv.kind == ConversationKind::BotChat && conv.loaded {
            entry.last_reply = newest_finished_reply(conv);
        }
    }

    /// Reconciles `world` and `snap` with the shared rules and returns any `Notice` changes.
    pub fn sync(&mut self, world: &World, snap: &PushPresenceSnapshot) -> Vec<Notice> {
        if !snap.is_mac {
            self.enabled = false;
            return Vec::new();
        }

        let online_whole =
            world.connection.state == ConnectionState::Online && !world.partial_roster;
        if !self.enabled {
            self.enabled = true;
            self.baseline_ready = false;
            self.seen.clear();
            self.last_viewing = snap.in_front.then(|| snap.open.clone()).flatten();
            self.last_mac_active = snap.mac_active;
            self.sync_switches(&snap.switches);
            let _ = self.rules.set_quiet(snap.quiet);
        }

        if !self.baseline_ready {
            if online_whole {
                self.snapshot_baseline(world);
                self.baseline_ready = true;
                self.sync_switches(&snap.switches);
                let _ = self.rules.set_quiet(snap.quiet);
                self.last_viewing = snap.in_front.then(|| snap.open.clone()).flatten();
                self.last_mac_active = snap.mac_active;
            }
            return Vec::new();
        }

        let mut outs = Vec::new();

        // 1. Apply any per-bot switch changes (drops held items if a switch turned off).
        self.sync_switches(&snap.switches);

        // 2. Apply quiet state before opening new items, so items arriving while active are held,
        //    and leaving quiet releases held items.
        outs.extend(self.rules.set_quiet(snap.quiet));

        // 3. If the user just opened a conversation on the Mac (or focused/interacted on it),
        //    close any notice for that conversation immediately.
        let viewing = snap.in_front.then_some(snap.open.as_deref()).flatten();
        let just_viewed = viewing.is_some()
            && (self.last_viewing.as_deref() != viewing
                || (!self.last_mac_active && snap.mac_active));
        if let Some(id) = viewing.filter(|_| just_viewed) {
            outs.extend(self.rules.close_conversation(id));
        }
        self.last_viewing = viewing.map(str::to_string);
        self.last_mac_active = snap.mac_active;

        // 4. Inspect every conversation for request opens/settles and finished bot chat replies.
        let mut live_ids = HashSet::with_capacity(world.convs.len());
        for conv in &world.convs {
            live_ids.insert(conv.id.clone());
            let prev = self.seen.entry(conv.id.clone()).or_default();

            // Clear stop suppression once a new turn runs or a new user message is added.
            if prev.suppress_stopped
                && (conv.status.is_some() || user_count(conv) > prev.stopped_user_count)
            {
                prev.suppress_stopped = false;
            }

            // Requests: detect settled and newly opened requests.
            let current_req = conv.request.as_ref().and_then(request_info);
            let current_req_id = current_req.as_ref().map(|(id, _, _)| id.clone());
            if prev.request_id != current_req_id {
                if let Some(old_id) = prev.request_id.take() {
                    outs.extend(self.rules.hook(Hook::Settled { prompt_id: old_id }));
                }
                if let Some((id, kind, text)) = current_req {
                    prev.request_id = Some(id.clone());
                    let place = place_of(world, conv);
                    outs.extend(self.rules.hook(Hook::Prompt {
                        place,
                        prompt_id: id,
                        kind,
                        text,
                        deadline_ms: None,
                    }));
                }
            }

            // Bot chat replies: finished replies only, never in a session, never failed/stopped.
            if conv.kind == ConversationKind::BotChat && conv.loaded {
                let latest = newest_finished_reply(conv);
                let is_new_reply = match (&prev.last_reply, &latest) {
                    (
                        Some((prev_id, prev_text, prev_count)),
                        Some((new_id, new_text, new_count)),
                    ) => {
                        if new_id == prev_id {
                            false
                        } else {
                            // A live turn retiring into its persisted row replaces `prev_id` with
                            // the stored row id without adding a new reply.
                            let prev_still_there = conv.items.iter().any(|i| i.id == *prev_id);
                            let retired = !prev_still_there
                                && (*new_text == *prev_text || *new_count <= *prev_count);
                            !retired
                        }
                    }
                    (None, Some(_)) => true,
                    (_, None) => false,
                };
                if let Some(ref info) = latest {
                    prev.last_reply = Some(info.clone());
                }
                if is_new_reply
                    && !prev.suppress_stopped
                    && let Some((_, text, _)) = latest
                {
                    let actively_viewing = viewing == Some(conv.id.as_str()) && snap.mac_active;
                    if !actively_viewing {
                        let place = place_of(world, conv);
                        outs.extend(self.rules.hook(Hook::Reply { place, text }));
                    }
                }

                // Read elsewhere (e.g. phone opened the bot chat and cleared its gateway unread mark).
                if prev.was_unread && !conv.unread {
                    outs.extend(self.rules.close_reply(&conv.id));
                }
                prev.was_unread = conv.unread;
            }
        }

        // Conversations that disappeared from the roster settle any tracked request.
        let gone: Vec<String> = self
            .seen
            .keys()
            .filter(|id| !live_ids.contains(*id))
            .cloned()
            .collect();
        for id in gone {
            if let Some(old) = self.seen.remove(&id)
                && let Some(prompt_id) = old.request_id
            {
                outs.extend(self.rules.hook(Hook::Settled { prompt_id }));
            }
        }

        self.emit_notices(outs)
    }

    fn snapshot_baseline(&mut self, world: &World) {
        self.seen.clear();
        for conv in &world.convs {
            let request_id = conv
                .request
                .as_ref()
                .and_then(request_info)
                .map(|(id, _, _)| id);
            let last_reply = if conv.kind == ConversationKind::BotChat && conv.loaded {
                newest_finished_reply(conv)
            } else {
                None
            };
            self.seen.insert(
                conv.id.clone(),
                SeenConv {
                    request_id,
                    last_reply,
                    was_unread: conv.unread,
                    suppress_stopped: false,
                    stopped_user_count: user_count(conv),
                },
            );
        }
    }

    fn sync_switches(&mut self, next: &BTreeMap<String, BotSwitches>) {
        if self.applied_switches == *next {
            return;
        }
        for profile in self.applied_switches.keys() {
            if !next.contains_key(profile) {
                self.rules.set_switches(profile, Switches::default());
            }
        }
        for (profile, switches) in next {
            if self.applied_switches.get(profile) != Some(switches) {
                self.rules.set_switches(
                    profile,
                    Switches {
                        bot_chat: switches.bot_chat,
                        sessions: switches.sessions,
                    },
                );
            }
        }
        self.applied_switches = next.clone();
    }

    fn emit_notices(&mut self, outs: Vec<Out>) -> Vec<Notice> {
        outs.into_iter()
            .map(|out| match out {
                Out::Show(show) => {
                    let replace = !self.shown.insert(show.conversation.clone());
                    let title = format_title(&show);
                    let subtitle = format_subtitle(&show);
                    Notice::Show {
                        conversation_id: show.conversation,
                        bot_id: show.profile,
                        kind: map_kind(show.kind),
                        title,
                        subtitle,
                        text: show.text,
                        count: show.count,
                        alert: show.alert,
                        replace,
                        at_ms: show.at,
                    }
                }
                Out::Clear { conversation } => {
                    self.shown.remove(&conversation);
                    Notice::Remove {
                        conversation_id: conversation,
                    }
                }
            })
            .collect()
    }
}

fn map_kind(kind: Kind) -> PushKind {
    match kind {
        Kind::Approval => PushKind::Approval,
        Kind::Question => PushKind::Question,
        Kind::Sudo => PushKind::Sudo,
        Kind::Secret => PushKind::Secret,
        Kind::Vault => PushKind::Vault,
        Kind::Reply => PushKind::Reply,
    }
}

fn format_title(show: &Show) -> String {
    let base = match show.kind {
        Kind::Reply => show.bot.clone(),
        Kind::Approval => format!("{} wants approval", show.bot),
        Kind::Question => format!("{} asks", show.bot),
        Kind::Sudo => format!("{} needs sudo", show.bot),
        Kind::Secret => format!("{} needs a secret", show.bot),
        Kind::Vault => format!("{} needs vault access", show.bot),
    };
    if show.kind != Kind::Reply && show.count > 1 {
        format!("{base} ({})", show.count)
    } else {
        base
    }
}

fn format_subtitle(show: &Show) -> Option<String> {
    if show.kind == Kind::Reply {
        (show.count > 1).then(|| format!("{} unread", show.count))
    } else if show.bot_chat {
        Some(BOT_CHAT_TITLE.to_string())
    } else if !show.title.trim().is_empty() {
        Some(show.title.clone())
    } else {
        None
    }
}

fn place_of(world: &World, conv: &Conv) -> Place {
    let bot = world
        .bot(&conv.bot_id)
        .map_or_else(|| conv.bot_id.clone(), |b| b.name.clone());
    let bot_chat = conv.kind == ConversationKind::BotChat;
    let title = if bot_chat {
        BOT_CHAT_TITLE.to_string()
    } else if conv.title.trim().is_empty() {
        "Untitled".to_string()
    } else {
        conv.title.clone()
    };
    Place {
        conversation: conv.id.clone(),
        profile: conv.bot_id.clone(),
        bot,
        title,
        bot_chat,
    }
}

fn trimmed(s: &str) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty()).then_some(s)
}

fn request_info(request: &Request) -> Option<(String, Kind, String)> {
    match request {
        Request::Approval {
            id,
            command,
            reason,
            ..
        } => {
            let text = match (trimmed(reason), trimmed(command)) {
                (Some(r), Some(c)) => format!("{r}: {c}"),
                (r, c) => r.or(c).unwrap_or("An approval").to_string(),
            };
            Some((id.clone(), Kind::Approval, text))
        }
        Request::Question { id, title, .. } => Some((
            id.clone(),
            Kind::Question,
            trimmed(title).unwrap_or("A question").to_string(),
        )),
        Request::Secret {
            id,
            kind,
            title,
            detail,
            prompt,
            ..
        } => match kind {
            SecretKind::Sudo => {
                let text = trimmed(detail)
                    .map(|c| format!("Password for sudo: {c}"))
                    .unwrap_or_else(|| "The password for sudo".to_string());
                Some((id.clone(), Kind::Sudo, text))
            }
            SecretKind::Key => {
                let text = trimmed(prompt)
                    .map(str::to_string)
                    .or_else(|| trimmed(detail).map(|k| format!("The key {k}")))
                    .unwrap_or_else(|| "A key".to_string());
                Some((id.clone(), Kind::Secret, text))
            }
            SecretKind::Unlock => Some((
                id.clone(),
                Kind::Vault,
                trimmed(title).unwrap_or("The password manager").to_string(),
            )),
            SecretKind::Code => {
                let text = trimmed(detail)
                    .map(|s| format!("A code for {s}"))
                    .unwrap_or_else(|| "The password manager".to_string());
                Some((id.clone(), Kind::Vault, text))
            }
        },
        Request::Login { id, site, .. } => {
            let text = trimmed(site)
                .map(|s| format!("Save the login for {s}"))
                .unwrap_or_else(|| "The password manager".to_string());
            Some((id.clone(), Kind::Vault, text))
        }
        Request::Connection { .. } => None,
        Request::Unsupported { .. } => None,
    }
}

fn user_count(conv: &Conv) -> usize {
    conv.items
        .iter()
        .filter(|i| matches!(i.body, ItemBody::User { .. }))
        .count()
}

/// The newest non-streaming, non-silent reply that is not followed immediately by a failure.
fn newest_finished_reply(conv: &Conv) -> Option<(String, String, usize)> {
    let mut count = 0usize;
    let mut latest = None;
    for (idx, item) in conv.items.iter().enumerate() {
        let ItemBody::Reply {
            markdown,
            streaming: false,
            ..
        } = &item.body
        else {
            continue;
        };
        if markdown.trim().is_empty() || silent::is_silent(markdown) {
            continue;
        }
        let failed_next = conv
            .items
            .get(idx + 1)
            .is_some_and(|next| matches!(next.body, ItemBody::Failed { .. }));
        if failed_next {
            continue;
        }
        count += 1;
        latest = Some((item.id.clone(), one_line(markdown)));
    }
    latest.map(|(id, text)| (id, text, count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ManualClock;
    use crate::push_rules::ALERT_GAP_MS;
    use crate::quota::Quotas;
    use crate::said::Search;
    use crate::state::Bot;
    use crate::view::{
        ApprovalDecision, Connection, ConnectionPhase, Effort, Face, FaceShape, Item, ModelPrefs,
        Queue,
    };

    const START: i64 = 1_800_000_000_000;

    fn test_world() -> World {
        World {
            connection: Connection {
                state: ConnectionState::Online,
                message: None,
                retry: None,
            },
            partial_roster: false,
            bots: vec![Bot {
                id: "alpha".into(),
                name: "Alpha".into(),
                face: Face {
                    shape: FaceShape::Circle,
                    color: "#000000".into(),
                    paths: Vec::new(),
                    image: None,
                },
                picture: None,
                chat_id: "c_alpha".into(),
            }],
            pinned: Vec::new(),
            projects: Vec::new(),
            held: Default::default(),
            convs: vec![
                make_conv("c_alpha", "alpha", ConversationKind::BotChat, "Bot chat"),
                make_conv("s_1", "alpha", ConversationKind::Session, "Atlas notes"),
            ],
            models: Vec::new(),
            bot_offers: HashMap::new(),
            prefs: ModelPrefs::default(),
            used_model_ids: Vec::new(),
            listed_in_use: None,
            folded: HashMap::new(),
            refused: HashMap::new(),
            questions: HashMap::new(),
            fallbacks: HashMap::new(),
            default_model_id: String::new(),
            bot_model_ids: HashMap::new(),
            recent_places: Vec::new(),
            other_results: Vec::new(),
            next_id: 0,
            models_listed: 0,
            catalogs: HashMap::new(),
            approval_modes: HashMap::new(),
            unasked: HashMap::new(),
            quotas: Quotas::default(),
            said: Search::default(),
            came: Vec::new(),
        }
    }

    fn make_conv(id: &str, bot_id: &str, kind: ConversationKind, title: &str) -> Conv {
        Conv {
            id: id.into(),
            bot_id: bot_id.into(),
            kind,
            project_id: None,
            title: title.into(),
            updated_ms: START,
            items: Vec::new(),
            status: None,
            queue: Queue::default(),
            request: None,
            model_id: String::new(),
            provider: None,
            effort: Effort::High,
            unread: false,
            archived: false,
            pinned: None,
            unread_before_archive: false,
            created: 0,
            first_new_item_id: None,
            revision: 0,
            loaded: true,
            partial: false,
            has_older: false,
            seen_ms: None,
            held: Vec::new(),
            held_queued: Vec::new(),
            stored_preview: String::new(),
            tasks: Vec::new(),
            subagents_run: false,
            unsaid: false,
        }
    }

    fn snap_away() -> PushPresenceSnapshot {
        PushPresenceSnapshot {
            is_mac: true,
            mac_active: false,
            quiet: false,
            in_front: false,
            open: None,
            switches: BTreeMap::new(),
        }
    }

    fn approval(id: &str, cmd: &str, reason: &str) -> Request {
        Request::Approval {
            id: id.into(),
            title: "Alpha wants to run a command".into(),
            command: cmd.into(),
            reason: reason.into(),
            choices: vec![ApprovalDecision::AllowOnce, ApprovalDecision::Deny],
            since_ms: START,
        }
    }

    fn reply_item(id: &str, text: &str, streaming: bool) -> Item {
        Item {
            id: id.into(),
            time_ms: START,
            body: ItemBody::Reply {
                markdown: text.into(),
                parts: Vec::new(),
                streaming,
                to: None,
            },
        }
    }

    #[test]
    fn approval_and_bot_chat_reply_open_replace_and_remove_notices() {
        let clock = Arc::new(ManualClock::new(START));
        let mut notices = MacNotices::new(clock.clone());
        let mut world = test_world();

        // Baseline: existing state produces nothing.
        assert!(notices.sync(&world, &snap_away()).is_empty());

        // New approval in session opens an alerting notice.
        world.conv_mut("s_1").unwrap().request =
            Some(approval("p1", "rm -rf ./x", "recursive delete"));
        let out = notices.sync(&world, &snap_away());
        assert_eq!(
            out,
            vec![Notice::Show {
                conversation_id: "s_1".into(),
                bot_id: "alpha".into(),
                kind: PushKind::Approval,
                title: "Alpha wants approval".into(),
                subtitle: Some("Atlas notes".into()),
                text: "recursive delete: rm -rf ./x".into(),
                count: 1,
                alert: true,
                replace: false,
                at_ms: START,
            }]
        );

        // Answering it anywhere removes the notice.
        world.conv_mut("s_1").unwrap().request = None;
        assert_eq!(
            notices.sync(&world, &snap_away()),
            vec![Notice::Remove {
                conversation_id: "s_1".into()
            }]
        );

        // Streaming reply in bot chat opens nothing; finished reply opens alerting notice.
        world
            .conv_mut("c_alpha")
            .unwrap()
            .items
            .push(reply_item("r1", "Hello there", true));
        assert!(notices.sync(&world, &snap_away()).is_empty());

        world.conv_mut("c_alpha").unwrap().items[0] = reply_item("r1", "Hello there.", false);
        assert_eq!(
            notices.sync(&world, &snap_away()),
            vec![Notice::Show {
                conversation_id: "c_alpha".into(),
                bot_id: "alpha".into(),
                kind: PushKind::Reply,
                title: "Alpha".into(),
                subtitle: None,
                text: "Hello there.".into(),
                count: 1,
                alert: true,
                replace: false,
                at_ms: START,
            }]
        );

        // Retiring the live reply into a persisted row does not emit a duplicate notice.
        world.conv_mut("c_alpha").unwrap().items[0] = reply_item("row-42", "Hello there.", false);
        assert!(notices.sync(&world, &snap_away()).is_empty());

        // Second reply within 2 minutes replaces silently.
        clock.advance(30_000);
        world
            .conv_mut("c_alpha")
            .unwrap()
            .items
            .push(reply_item("r2", "Second reply.", false));
        assert_eq!(
            notices.sync(&world, &snap_away()),
            vec![Notice::Show {
                conversation_id: "c_alpha".into(),
                bot_id: "alpha".into(),
                kind: PushKind::Reply,
                title: "Alpha".into(),
                subtitle: None,
                text: "Second reply.".into(),
                count: 1,
                alert: false,
                replace: true,
                at_ms: START + 30_000,
            }]
        );

        // After 2 minutes from the first alert, another change alerts again and still replaces.
        clock.advance(ALERT_GAP_MS - 30_000);
        world
            .conv_mut("c_alpha")
            .unwrap()
            .items
            .push(reply_item("r3", "Third reply.", false));
        assert_eq!(
            notices.sync(&world, &snap_away()),
            vec![Notice::Show {
                conversation_id: "c_alpha".into(),
                bot_id: "alpha".into(),
                kind: PushKind::Reply,
                title: "Alpha".into(),
                subtitle: None,
                text: "Third reply.".into(),
                count: 1,
                alert: true,
                replace: true,
                at_ms: START + ALERT_GAP_MS,
            }]
        );
    }

    #[test]
    fn session_reply_failed_turn_and_stopped_turn_open_nothing() {
        let clock = Arc::new(ManualClock::new(START));
        let mut notices = MacNotices::new(clock);
        let mut world = test_world();
        notices.sync(&world, &snap_away());

        // Reply in a session opens nothing.
        world
            .conv_mut("s_1")
            .unwrap()
            .items
            .push(reply_item("sr1", "Session reply.", false));
        assert!(notices.sync(&world, &snap_away()).is_empty());

        // Failed turn in bot chat (even with a partial reply before Failed) opens nothing.
        let chat = world.conv_mut("c_alpha").unwrap();
        chat.items
            .push(reply_item("r_partial", "Halfway...", false));
        chat.items.push(Item {
            id: "f1".into(),
            time_ms: START,
            body: ItemBody::Failed {
                reason: "Rate limited".into(),
                resets_ms: None,
                said: String::new(),
            },
        });
        assert!(notices.sync(&world, &snap_away()).is_empty());

        // Stopped turn in bot chat opens nothing.
        let chat = world.conv_mut("c_alpha").unwrap();
        chat.items
            .push(reply_item("r_stop", "Stopped halfway", false));
        notices.note_stopped(&world, "c_alpha");
        assert!(notices.sync(&world, &snap_away()).is_empty());

        // Silent marker reply opens nothing.
        let chat = world.conv_mut("c_alpha").unwrap();
        chat.items.push(Item {
            id: "u2".into(),
            time_ms: START,
            body: ItemBody::User {
                text: "hi".into(),
                steer: false,
                voice_seconds: None,
                files: Vec::new(),
                not_sent: None,
            },
        });
        chat.items.push(reply_item("r_silent", "[SILENT]", false));
        assert!(notices.sync(&world, &snap_away()).is_empty());
    }

    #[test]
    fn held_while_active_or_others_active_and_released_when_quiet_ends() {
        let clock = Arc::new(ManualClock::new(START));
        let mut notices = MacNotices::new(clock);
        let mut world = test_world();

        let active = PushPresenceSnapshot {
            is_mac: true,
            mac_active: true,
            quiet: true,
            in_front: true,
            open: Some("c_alpha".into()),
            switches: BTreeMap::new(),
        };
        assert!(notices.sync(&world, &active).is_empty());

        // Approval arrives in s_1 while Mac is active -> held.
        world.conv_mut("s_1").unwrap().request = Some(approval("p1", "ls", "list"));
        assert!(notices.sync(&world, &active).is_empty());

        // Mac goes away, but another device is still active -> still held.
        let others = PushPresenceSnapshot {
            is_mac: true,
            mac_active: false,
            quiet: true,
            in_front: false,
            open: None,
            switches: BTreeMap::new(),
        };
        assert!(notices.sync(&world, &others).is_empty());

        // Neither is active any more -> held notice appears now.
        let out = notices.sync(&world, &snap_away());
        assert_eq!(out.len(), 1);
        assert!(matches!(
            &out[0],
            Notice::Show {
                conversation_id,
                alert: true,
                replace: false,
                ..
            } if conversation_id == "s_1"
        ));
    }

    #[test]
    fn opening_on_mac_or_reading_elsewhere_closes_notice_and_switches_filter() {
        let clock = Arc::new(ManualClock::new(START));
        let mut notices = MacNotices::new(clock);
        let mut world = test_world();
        notices.sync(&world, &snap_away());

        // Open approval on s_1 -> shows.
        world.conv_mut("s_1").unwrap().request = Some(approval("p1", "rm", "delete"));
        assert_eq!(notices.sync(&world, &snap_away()).len(), 1);

        // User opens s_1 on the Mac -> notice removed, and leaving does not re-notify same request.
        let viewing_s1 = PushPresenceSnapshot {
            is_mac: true,
            mac_active: true,
            quiet: true,
            in_front: true,
            open: Some("s_1".into()),
            switches: BTreeMap::new(),
        };
        assert_eq!(
            notices.sync(&world, &viewing_s1),
            vec![Notice::Remove {
                conversation_id: "s_1".into()
            }]
        );
        assert!(notices.sync(&world, &snap_away()).is_empty());

        // Bot chat reply with unread=true -> shows; unread flips false (read on another device) -> removes.
        let chat = world.conv_mut("c_alpha").unwrap();
        chat.unread = true;
        chat.items.push(reply_item("r1", "Hi!", false));
        assert_eq!(notices.sync(&world, &snap_away()).len(), 1);
        world.conv_mut("c_alpha").unwrap().unread = false;
        assert_eq!(
            notices.sync(&world, &snap_away()),
            vec![Notice::Remove {
                conversation_id: "c_alpha".into()
            }]
        );

        // Per-bot switches filter bot_chat and sessions independently.
        let mut off_sessions = snap_away();
        off_sessions.switches.insert(
            "alpha".into(),
            BotSwitches {
                bot_chat: true,
                sessions: false,
            },
        );
        world.conv_mut("s_1").unwrap().request = Some(approval("p2", "rm", "delete"));
        assert!(notices.sync(&world, &off_sessions).is_empty());

        world
            .conv_mut("c_alpha")
            .unwrap()
            .items
            .push(reply_item("r2", "Still allowed!", false));
        assert_eq!(notices.sync(&world, &off_sessions).len(), 1);
    }

    #[test]
    fn connection_request_opens_no_notice() {
        let clock = Arc::new(ManualClock::new(START));
        let mut notices = MacNotices::new(clock);
        let mut world = test_world();
        assert!(notices.sync(&world, &snap_away()).is_empty());

        world.conv_mut("s_1").unwrap().request = Some(Request::Connection {
            id: "conn-1".into(),
            title: "Add GitHub MCP".into(),
            target: "npx -y @example/mcp".into(),
            detail: "Needs an API token".into(),
            fields: Vec::new(),
            action: "Allow".into(),
            phase: ConnectionPhase::Pending,
            attempt: 0,
            step: None,
            since_ms: START,
        });
        assert!(notices.sync(&world, &snap_away()).is_empty());
    }
}
