//! The view models, built from the state. Every order rule is here.

use std::cmp::Reverse;
use std::collections::HashSet;

use crate::files;
use crate::finder::{Kind, Query};
use crate::marks;
use crate::said::Search;
use crate::state::{Bot, Conv, Model, World};
use crate::steps::Doing;
use crate::view::*;

/// How many idle sessions an open bot shows, and how long one counts as recent.
const RECENT_IN_BOT: usize = 5;
const RECENT_MS: i64 = 24 * 60 * 60 * 1000;
const RECENT_IN_FINDER: usize = 5;
const PLACES_IN_SEARCH: usize = 3;
const NO_PROJECT: &str = "No project";
const BOT_CHAT: &str = "Bot chat";
const ARCHIVED: &str = "Archived";

/// Every word of the query must be in the text. An empty query matches everything.
fn matches(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

/// What a row of the roster says of a conversation: what it asks, or else its last line.
fn preview(conv: &Conv) -> String {
    match &conv.request {
        Some(request) => request.title().to_string(),
        None => last_line(conv),
    }
}

/// The last message of a conversation as its row shows it: from its items, or else as it was
/// listed.
pub(crate) fn last_line(conv: &Conv) -> String {
    if !conv.loaded {
        return conv.stored_preview.clone();
    }
    last_said(conv)
}

/// The last finished message as one line without markdown marks. A reply that is still streaming
/// does not count, so the roster does not change with every word of it.
pub(crate) fn last_said(conv: &Conv) -> String {
    let mut finished = items(conv).rev().filter(|i| !Conv::is_streaming(i));
    let last = finished.find_map(|item| match &item.body {
        // A message of files only is its files.
        ItemBody::User { text, files, .. } if text.is_empty() => Some(files::names(files)),
        ItemBody::User { text, .. } => Some(text.clone()),
        ItemBody::Reply { markdown, .. } => Some(markdown.clone()),
        // A message of another bot is not the last word: the answer to it is. So it is with what
        // subagents found. Nor is what a command answered: the gateway does not keep it.
        ItemBody::Receipt { .. }
        | ItemBody::Failed { .. }
        | ItemBody::Peer { .. }
        | ItemBody::Subagents { .. }
        | ItemBody::Page { .. }
        | ItemBody::Worked { .. }
        | ItemBody::Ran { .. } => None,
    });
    first_line(last.as_deref().unwrap_or_default())
}

/// The first line that says something, without markdown marks.
pub(crate) fn first_line(markdown: &str) -> String {
    let says = |line: &&str| !line.trim().is_empty() && !line.trim_start().starts_with("```");
    let line = markdown.lines().find(says).unwrap_or_default();
    line.trim_start_matches(['#', '-', '>', ' '])
        .replace("**", "")
        .replace('`', "")
}

/// What the conversation shows: its items, then what he sent that waits behind a voice note.
pub(crate) fn items(conv: &Conv) -> impl DoubleEndedIterator<Item = &Item> {
    conv.items.iter().chain(&conv.held)
}

/// The queue as it shows, with what he queued that waits behind a voice note.
pub(crate) fn queue(conv: &Conv) -> Queue {
    let mut queue = conv.queue.clone();
    queue.messages.extend_from_slice(&conv.held_queued);
    queue
}

fn path(world: &World, bot: &Bot, project_id: Option<&str>) -> String {
    match project_id.and_then(|id| world.project(&bot.id, id)) {
        Some(project) => format!("{} › {}", bot.name, project.name),
        None => bot.name.clone(),
    }
}

fn bot_of<'a>(world: &'a World, conv: &Conv) -> &'a Bot {
    world.bot(&conv.bot_id).expect("a conversation has a bot")
}

fn sessions<'a>(world: &'a World, bot_id: &'a str) -> impl Iterator<Item = &'a Conv> {
    world
        .convs
        .iter()
        .filter(move |c| c.kind == ConversationKind::Session && c.bot_id == bot_id && !c.archived)
}

fn strongest(marks: impl Iterator<Item = Mark>) -> Mark {
    marks.min_by_key(|m| rank(*m)).unwrap_or(Mark::None)
}

fn rank(mark: Mark) -> u8 {
    match mark {
        Mark::NeedsYou => 1,
        Mark::Working => 2,
        Mark::Unread => 3,
        Mark::None => 4,
    }
}

/// The strongest first: sessions created here, needs you, working, unread, the rest by recency.
fn strength(conv: &Conv) -> impl Ord + use<> {
    let group = if conv.created > 0 {
        0
    } else {
        rank(conv.mark())
    };
    (group, Reverse(conv.created), Reverse(conv.updated_ms))
}

fn project_row(id: Option<&str>, name: &str, mut convs: Vec<&Conv>) -> ProjectRow {
    convs.sort_by_key(|c| strength(c));
    ProjectRow {
        id: id.map(str::to_string),
        name: name.to_string(),
        count: convs.len() as u32,
        mark: strongest(convs.iter().map(|c| c.mark())),
        sessions: convs.into_iter().map(session_row).collect(),
    }
}

fn session_row(conv: &Conv) -> SessionRow {
    SessionRow {
        conversation_id: conv.id.clone(),
        title: conv.title.clone(),
        time_ms: conv.updated_ms,
        mark: conv.mark(),
        unread: conv.unread,
        archive: conv.archive_state(),
        pin: conv.pin_state(),
    }
}

/// What an open bot shows on the phone's home: every active session, and the latest idle ones of
/// the last day. The groups come in the order of their strongest session.
fn short_list(world: &World, bot: &Bot, now_ms: i64) -> Vec<SessionGroup> {
    let (mut shown, mut recent): (Vec<&Conv>, Vec<&Conv>) =
        sessions(world, &bot.id).partition(|c| c.mark() != Mark::None);
    recent.retain(|c| now_ms - c.updated_ms < RECENT_MS);
    recent.sort_by_key(|c| Reverse(c.updated_ms));
    shown.extend(recent.into_iter().take(RECENT_IN_BOT));
    shown.sort_by_key(|c| strength(c));

    let mut groups: Vec<SessionGroup> = Vec::new();
    for conv in shown {
        // A project that is not there any more counts as none, as in `path`.
        let project = conv
            .project_id
            .as_deref()
            .and_then(|id| world.project(&bot.id, id));
        let id = project.map(|p| p.id.as_str());
        let at = groups.iter().position(|g| g.project_id.as_deref() == id);
        let at = at.unwrap_or_else(|| {
            groups.push(SessionGroup {
                project_id: id.map(str::to_string),
                name: project.map_or(NO_PROJECT, |p| p.name.as_str()).to_string(),
                sessions: Vec::new(),
            });
            groups.len() - 1
        });
        groups[at].sessions.push(session_row(conv));
    }
    groups
}

/// The Pinned section. A session in it has the row that its project gives it.
fn pinned_rows(bots: &[BotRow]) -> Vec<PinnedRow> {
    let mut pinned: Vec<PinnedRow> = bots
        .iter()
        .flat_map(|bot| {
            let sessions = bot.projects.iter().flat_map(|p| &p.sessions);
            sessions.filter(|s| s.pin.pinned).map(|session| PinnedRow {
                bot_id: bot.id.clone(),
                face: bot.face.clone(),
                session: session.clone(),
            })
        })
        .collect();
    // The gateway keeps no order of the pins.
    pinned.sort_by_key(|row| Reverse(row.session.time_ms));
    pinned
}

fn bot_row(world: &World, bot: &Bot, now_ms: i64) -> BotRow {
    let chat = world.conv(&bot.chat_id).expect("a bot has a bot chat");

    let mut counts = SessionCounts::default();
    for c in sessions(world, &bot.id) {
        counts.needs_you += u32::from(c.request.is_some());
        counts.working += u32::from(c.mark() == Mark::Working);
        counts.unread += u32::from(c.unread);
        counts.total += 1;
    }

    let groups = world
        .projects
        .iter()
        .filter(|p| p.bot_id == bot.id)
        .map(|p| (Some(p.id.as_str()), p.name.as_str()))
        .chain([(None, NO_PROJECT)]);
    let projects = groups
        .filter_map(|(id, name)| {
            let convs: Vec<&Conv> = sessions(world, &bot.id)
                .filter(|c| c.project_id.as_deref() == id)
                .collect();
            // A project shows also when it is empty, so that a session can start in it.
            (id.is_some() || !convs.is_empty()).then(|| project_row(id, name, convs))
        })
        .collect();

    BotRow {
        id: bot.id.clone(),
        name: bot.name.clone(),
        face: bot.face.clone(),
        chat: BotChatRow {
            conversation_id: chat.id.clone(),
            preview: preview(chat),
            time_ms: chat.updated_ms,
            mark: chat.mark(),
            unread: chat.unread,
        },
        sessions: counts,
        projects,
        short_list: short_list(world, bot, now_ms),
        pinned: world.pinned.contains(&bot.id),
    }
}

/// The pinned bots in his order, then the others by their latest activity, the newest first:
/// that of the bot chat or of a session that shows. Equal ones keep the order of the world.
fn ordered(world: &World) -> Vec<&Bot> {
    let latest = |bot: &Bot| {
        let shown = world.convs.iter().filter(|c| !c.archived);
        let own = shown.filter(|c| c.bot_id == bot.id);
        own.map(|c| c.updated_ms).max().unwrap_or_default()
    };
    let mut bots: Vec<&Bot> = world.bots.iter().collect();
    bots.sort_by_cached_key(
        |bot| match world.pinned.iter().position(|id| *id == bot.id) {
            Some(at) => (false, at, Reverse(0)),
            None => (true, 0, Reverse(latest(bot))),
        },
    );
    bots
}

/// The chats that need him, the longest waiting first. Archived ones never.
fn asking(world: &World) -> Vec<(&Conv, &Request)> {
    let live = world.convs.iter().filter(|c| !c.archived);
    let mut asking: Vec<(&Conv, &Request)> = live
        .filter_map(|c| Some((c, c.request.as_ref()?)))
        .collect();
    asking.sort_by_key(|(_, request)| request.since_ms());
    asking
}

/// The roster with revision 0. The core numbers it when it publishes.
pub(crate) fn roster(world: &World, now_ms: i64) -> Roster {
    let needs_you: Vec<NeedsYouRow> = asking(world)
        .into_iter()
        .map(|(c, request)| {
            let bot = bot_of(world, c);
            NeedsYouRow {
                conversation_id: c.id.clone(),
                bot_id: bot.id.clone(),
                face: bot.face.clone(),
                asked: request.title().to_string(),
                place: path(world, bot, c.project_id.as_deref()),
                conversation_title: c.title.clone(),
                since_ms: request.since_ms(),
            }
        })
        .collect();
    let bots: Vec<BotRow> = ordered(world)
        .into_iter()
        .map(|b| bot_row(world, b, now_ms))
        .collect();

    Roster {
        revision: 0,
        needs_you,
        pinned: pinned_rows(&bots),
        bots,
        connection: Some(world.connection.clone()),
        quota: Some(world.quotas.blocks(now_ms, |bot_id| {
            world.bot(bot_id).map(|bot| (bot.name.as_str(), &bot.face))
        })),
    }
}

pub(crate) fn composer(world: &World, conv: &Conv) -> Composer {
    Composer {
        model_id: conv.model_id.clone(),
        model_name: model_name(world, &conv.model_id),
        effort: conv.effort,
        turn_running: conv.status.is_some(),
        waits: conv.status.as_ref().is_some_and(|doing| doing.compresses),
        refused: world.refused.get(&conv.id).cloned(),
        confirm: world.question(&conv.id).map(|question| Confirm {
            text: question.text.clone(),
            model_id: question.model_id.clone(),
            effort: question.effort,
        }),
        fallback: world.fallbacks.get(&conv.id).map(|it| it.line.clone()),
        approvals: world
            .unasked
            .get(&conv.id)
            .and_then(|&unasked| approvals(world, &conv.bot_id, conv.kind, unasked)),
        provider: match world.fallbacks.get(&conv.id) {
            Some(fallback) if fallback.unsure => None,
            _ => serving(world, &conv.model_id, conv.provider.as_deref()),
        },
    }
}

/// Who serves a model: the provider that lists it, else the one that the gateway `named`.
pub(crate) fn serving(world: &World, model_id: &str, named: Option<&str>) -> Option<ProviderSign> {
    if model_id.is_empty() {
        return None;
    }
    if let Some(model) = world.model(model_id) {
        return Some(marks::sign(&model.group, &model.provider));
    }
    let named = named.filter(|named| !named.is_empty())?;
    let known = world
        .models
        .iter()
        .find(|m| m.group == named || m.spellings.iter().any(|s| s == named));
    Some(known.map_or_else(
        || marks::sign(named, named),
        |m| marks::sign(&m.group, &m.provider),
    ))
}

/// The approval selector of a chat of a bot, whose own switch is on when `unasked`. `None` until
/// the bot's mode is read.
pub(crate) fn approvals(
    world: &World,
    bot_id: &str,
    kind: ConversationKind,
    unasked: bool,
) -> Option<Approvals> {
    let mode = *world.approval_modes.get(bot_id)?;
    let name = &world.bots.iter().find(|bot| bot.id == bot_id)?.name;
    let off = unasked || mode == Approval::Off;
    let row = |choice, detail: &str| ApprovalRow {
        choice,
        label: approval_label(choice).to_string(),
        detail: detail.to_string(),
        disabled: false,
    };
    Some(match kind {
        ConversationKind::BotChat => Approvals {
            title: format!("Approvals · every chat of {name}"),
            current: if off { Approval::Off } else { mode },
            rows: vec![
                row(Approval::Manual, "Ask before every risky action"),
                row(Approval::Smart, "Judge each action, ask when in doubt"),
                row(Approval::Off, "Run without asking"),
            ],
        },
        ConversationKind::Session => {
            let ask = match mode {
                // The gateway cannot make one chat ask then.
                Approval::Off => ApprovalRow {
                    disabled: true,
                    ..row(
                        Approval::Ask,
                        &format!("{name} is set to Off. Change it in its bot chat."),
                    )
                },
                _ => row(
                    Approval::Ask,
                    &format!("As {name} is set: {}", approval_label(mode)),
                ),
            };
            Approvals {
                title: "Approvals · this chat".to_string(),
                current: if off { Approval::Off } else { Approval::Ask },
                rows: vec![
                    ask,
                    row(Approval::Off, "Run without asking, in this chat only"),
                ],
            }
        }
    })
}

fn approval_label(choice: Approval) -> &'static str {
    match choice {
        Approval::Manual => "Manual",
        Approval::Smart => "Smart",
        Approval::Off => "Off",
        Approval::Ask => "Ask",
    }
}

/// The subagents of one place, with what a group says over them.
pub(crate) fn subagents(subagents: Vec<Subagent>) -> ItemBody {
    let all = subagents.len();
    let count = |state| subagents.iter().filter(|s| s.state == state).count();
    let running = count(SubagentState::Running);
    let line = if running == 0 {
        // The first word that fits some of them says how many it fits; the others follow it.
        let words = [
            (SubagentState::Finished, "finished"),
            (SubagentState::Failed, "failed"),
            (SubagentState::Stopped, "stopped"),
            (SubagentState::Ended, "ended"),
        ];
        let mut counts = words
            .map(|(state, word)| (count(state), word))
            .into_iter()
            .filter(|(count, _)| *count > 0);
        let (first, word) = counts.next().unwrap_or_default();
        let rest: String = counts.map(|(n, word)| format!(", {n} {word}")).collect();
        format!("{}{rest}", of_all(first, all, word))
    } else {
        of_all(running, all, "running")
    };
    let started_ms = subagents.iter().map(|s| s.started_ms).min();
    let ended_ms = subagents.iter().filter_map(|s| s.ended_ms).max();
    let took_ms = ended_ms.zip(started_ms).map(|(end, start)| end - start);
    ItemBody::Subagents {
        line: (all > 1).then_some(line),
        took_ms: took_ms.filter(|_| running == 0),
        subagents,
    }
}

fn of_all(count: usize, all: usize, word: &str) -> String {
    if count == all {
        format!("{all} subagents {word}")
    } else {
        format!("{count} of {all} subagents {word}")
    }
}

/// While a request waits there is no status line, though its turn still runs.
pub(crate) fn status(conv: &Conv) -> Option<&Doing> {
    conv.status.as_ref().filter(|_| conv.request.is_none())
}

fn model_name(world: &World, id: &str) -> String {
    world
        .model(id)
        .map_or_else(|| id.to_string(), |m| m.name.clone())
}

/// Whether he holds the card that is there folded.
pub(crate) fn folded(world: &World, conv: &Conv) -> bool {
    let card = conv.request.as_ref().map(Request::id);
    card.is_some() && world.folded.get(&conv.id).map(String::as_str) == card
}

pub(crate) fn conversation(world: &World, conv: &Conv) -> Conversation {
    let bot = bot_of(world, conv);
    let project = conv
        .project_id
        .as_deref()
        .and_then(|id| world.project(&bot.id, id));
    Conversation {
        id: conv.id.clone(),
        revision: conv.revision,
        kind: conv.kind,
        bot_id: bot.id.clone(),
        bot_name: bot.name.clone(),
        face: bot.face.clone(),
        project_id: conv.project_id.clone(),
        project_name: project.map(|p| p.name.clone()),
        title: conv.title.clone(),
        path: path(world, bot, conv.project_id.as_deref()),
        items: items(conv).cloned().collect(),
        has_older: conv.has_older,
        first_new_item_id: conv.first_new_item_id.clone(),
        status: status(conv).map(Doing::line),
        queue: queue(conv),
        request: conv.request.clone(),
        request_folded: folded(world, conv),
        composer: composer(world, conv),
        archive: conv.archive_state(),
        pin: conv.pin_state(),
        tasks: conv.tasks.clone(),
        came: Vec::new(),
    }
}

pub(crate) fn place(world: &World, place: &PlaceRef) -> Option<Place> {
    let bot = world.bot(&place.bot_id)?;
    let project = match &place.project_id {
        Some(id) => Some(world.project(&bot.id, id)?),
        None => None,
    };
    Some(Place {
        bot_id: bot.id.clone(),
        project_id: place.project_id.clone(),
        bot_name: bot.name.clone(),
        project_name: project.map(|p| p.name.clone()),
        face: bot.face.clone(),
        label: path(world, bot, place.project_id.as_deref()),
    })
}

/// The rows that match, those with the greater key first, and equal ones as they came.
fn ranked<K: Ord, T>(rows: impl Iterator<Item = (Option<K>, T)>) -> Vec<T> {
    let mut found: Vec<(K, T)> = rows.filter_map(|(key, row)| Some((key?, row))).collect();
    found.sort_by(|(a, _), (b, _)| b.cmp(a));
    found.into_iter().map(|(_, row)| row).collect()
}

/// What orders the rows of conversations: where they match, then the latest activity, then how
/// well they match.
fn match_key(terms: &Query, texts: &[&str], time_ms: i64) -> Option<(Kind, i64, i64)> {
    let (kind, score) = terms.rank(texts)?;
    Some((kind, time_ms, score))
}

fn all_places(world: &World, query: &str) -> Vec<Place> {
    let query = Query::new(query);
    let places = world
        .bots
        .iter()
        .flat_map(|bot| {
            let projects = world.projects.iter().filter(|p| p.bot_id == bot.id);
            [None]
                .into_iter()
                .chain(projects.map(|p| Some(p.id.clone())))
                .map(|project_id| PlaceRef {
                    bot_id: bot.id.clone(),
                    project_id,
                })
        })
        .filter_map(|r| place(world, &r));
    ranked(places.map(|p| (query.score(&[&p.label]), p)))
}

pub(crate) fn places(world: &World, query: &str) -> Places {
    let recent = if query.trim().is_empty() {
        world
            .recent_places
            .iter()
            .filter_map(|r| place(world, r))
            .collect()
    } else {
        Vec::new()
    };
    Places {
        recent,
        all: all_places(world, query),
    }
}

pub(crate) fn models(
    world: &World,
    query: &str,
    bot_id: Option<&str>,
    conversation_id: Option<&str>,
    all: bool,
    in_use: Option<&str>,
) -> ModelList {
    let conv = conversation_id.and_then(|id| world.conv(id));
    let offered = world.offered(conv.map(|c| c.bot_id.as_str()).or(bot_id), in_use);
    let mut kept = world.kept_models();
    if world.prefs.kept.is_none() {
        kept.extend(in_use);
    }
    let option = |m: &Model| ModelOption {
        id: m.id.clone(),
        name: m.name.clone(),
        provider: m.provider.clone(),
        sign: marks::sign(&m.group, &m.provider),
        kept: kept.contains(m.id.as_str()),
        efforts: m.efforts.clone(),
        last_effort: world.remembered(&m.id),
        start_effort: world.start_effort(&m.id),
        price: m.price.clone(),
    };
    // A search reaches every model, kept or not.
    let search = !query.trim().is_empty();
    let listed = |m: &Model| {
        if search {
            return matches(query, &format!("{} {}", m.name, m.provider));
        }
        all || kept.contains(m.id.as_str()) || in_use == Some(m.id.as_str())
    };
    // Every provider has its place before the models are filtered, so a search and the list
    // have the same order.
    let mut groups: Vec<ModelGroup> = Vec::new();
    for (model, _) in &offered {
        let at = groups.iter().position(|g| g.id == model.group);
        let at = at.unwrap_or_else(|| {
            groups.push(ModelGroup {
                id: model.group.clone(),
                provider: model.provider.clone(),
                models: Vec::new(),
            });
            groups.len() - 1
        });
        if listed(model) {
            groups[at].models.push(option(model));
        }
    }
    groups.retain(|g| !g.models.is_empty());
    ModelList {
        groups,
        efforts: Effort::ALL.to_vec(),
    }
}

fn found(world: &World, conv: &Conv) -> FoundConversation {
    let bot = bot_of(world, conv);
    let bot_chat = conv.kind == ConversationKind::BotChat;
    FoundConversation {
        conversation_id: conv.id.clone(),
        bot_id: bot.id.clone(),
        face: bot.face.clone(),
        title: if bot_chat {
            bot.name.clone()
        } else {
            conv.title.clone()
        },
        path: if bot_chat {
            BOT_CHAT.to_string()
        } else {
            path(world, bot, conv.project_id.as_deref())
        },
        time_ms: conv.updated_ms,
        mark: conv.mark(),
    }
}

/// The ids of the shell's commands that match, the best first.
fn commands(query: &Query, commands: &[SearchCommand]) -> Vec<String> {
    ranked(commands.iter().map(|command| {
        let words = command.words.as_deref().unwrap_or_default();
        (query.score(&[&command.label, words]), command.id.clone())
    }))
}

/// `read_on_leaving`: the conversation is open, and leaving it would mark it read.
pub(crate) fn search(
    world: &World,
    query: &str,
    offered: &[SearchCommand],
    read_on_leaving: impl Fn(&Conv) -> bool,
) -> SearchResults {
    let terms = Query::new(query);
    let empty = terms.is_empty();
    // Without a query, the bot chats and the archived keep their order.
    let newer = |time_ms| if empty { 0 } else { time_ms };
    let key = |conv: &Conv| {
        let bot = bot_of(world, conv);
        let title = match conv.kind {
            ConversationKind::BotChat => &bot.name,
            ConversationKind::Session => &conv.title,
        };
        let place = path(world, bot, conv.project_id.as_deref());
        match_key(
            &terms,
            &[title, &place, &preview(conv)],
            newer(conv.updated_ms),
        )
    };
    let of_kind = |kind| {
        let convs = world.convs.iter();
        convs.filter(move |c| c.kind == kind && !c.archived)
    };

    let of_sessions = || of_kind(ConversationKind::Session);
    // Without a query what waits for him comes first: what needs him, then what is unread,
    // also while it works, but not what he is reading on screen. Then the chats of both kinds
    // that were active last, of the rest. A session comes first of two of one time. A bot chat
    // with no activity has no time. The sessions show only so.
    let all = || of_sessions().chain(of_kind(ConversationKind::BotChat));
    let mut unread: Vec<&Conv> = all()
        .filter(|c| empty && c.unread && c.request.is_none() && !read_on_leaving(c))
        .collect();
    unread.sort_by_key(|c| Reverse(c.updated_ms));
    let asking = asking(world).into_iter().map(|(c, _)| c);
    let waiting: Vec<&Conv> = asking.filter(|_| empty).chain(unread).collect();
    let mut shown: HashSet<&str> = waiting.iter().map(|c| c.id.as_str()).collect();
    let mut recent: Vec<&Conv> = all()
        .filter(|c| empty && !shown.contains(c.id.as_str()))
        .filter(|c| c.kind == ConversationKind::Session || c.updated_ms > 0)
        .collect();
    recent.sort_by_key(|c| Reverse(c.updated_ms));
    recent.truncate(RECENT_IN_FINDER);
    shown.extend(recent.iter().map(|c| c.id.as_str()));
    let bot_chats = ranked(
        of_kind(ConversationKind::BotChat)
            .filter(|c| !shown.contains(c.id.as_str()))
            .map(|c| (key(c), found(world, c))),
    );
    let sessions = ranked(of_sessions().filter(|_| !empty).map(|c| (key(c), c)));

    let archived = world.convs.iter().filter(|c| c.archived).map(|c| {
        let bot = bot_of(world, c);
        let more = FoundMore {
            conversation_id: Some(c.id.clone()),
            face: Some(bot.face.clone()),
            title: c.title.clone(),
            path: path(world, bot, c.project_id.as_deref()),
            time_ms: c.updated_ms,
            reason: ARCHIVED.to_string(),
        };
        (key(c), more)
    });
    let others = world.other_results.iter().filter(|_| !empty).map(|o| {
        let more = FoundMore {
            conversation_id: None,
            face: world.bot(&o.bot_id).map(|b| b.face.clone()),
            title: o.title.clone(),
            path: o.path.clone(),
            time_ms: o.time_ms,
            reason: o.reason.clone(),
        };
        (match_key(&terms, &[&o.title, &o.path], o.time_ms), more)
    });

    let mut new_session = if empty {
        Vec::new()
    } else {
        all_places(world, query)
    };
    new_session.truncate(PLACES_IN_SEARCH);

    SearchResults {
        waiting: waiting.into_iter().map(|c| found(world, c)).collect(),
        recent: recent.into_iter().map(|c| found(world, c)).collect(),
        bot_chats,
        sessions: sessions.into_iter().map(|c| found(world, c)).collect(),
        new_session,
        more: ranked(archived.chain(others)),
        commands: if empty {
            Vec::new()
        } else {
            commands(&terms, offered)
        },
    }
}

/// The chats where the words of the finder were said, without those that `search` gives too.
pub(crate) fn said(world: &World) -> FoundMessages {
    let Search {
        query, hits, done, ..
    } = &world.said;
    let mut rows = Vec::new();
    if !hits.is_empty() {
        // With a query nothing waits, so nothing open matters.
        let local = search(world, query, &[], |_| false);
        let chats = local.bot_chats.into_iter().chain(local.sessions);
        let more = local.more.into_iter().filter_map(|m| m.conversation_id);
        let mut given: HashSet<String> = chats.map(|c| c.conversation_id).chain(more).collect();
        for hit in hits {
            let Some(conv) = world.conv(&hit.conversation_id) else {
                continue;
            };
            if !given.insert(conv.id.clone()) {
                continue;
            }
            let chat = found(world, conv);
            let line = hit.line.clone();
            rows.push(FoundMessage {
                conversation_id: chat.conversation_id,
                bot_id: chat.bot_id,
                face: chat.face,
                title: chat.title,
                path: chat.path,
                time_ms: chat.time_ms,
                his: hit.his,
                before: line.before,
                hit: line.hit,
                after: line.after,
                words: line.words,
                reason: conv.archived.then(|| ARCHIVED.to_string()),
            });
        }
        rows.sort_by_key(|row| Reverse(row.time_ms));
    }
    FoundMessages {
        query: query.clone(),
        rows,
        done: *done,
    }
}
