// Every key of the app, in the order of the help sheet. This one list drives the keys, the sheet and
// the commands of the finder.
import type { CoreStore } from '../core/store';
import { showNews, updates } from '../update/store';
import { archiveSession, canUndoArchive, undoArchive } from './archive';
import { copyLastReply, lastReply } from './chat/copy';
import { openFind } from './chat/find';
import { setColumnClosed } from './column/useColumn';
import { MAC } from './keys';
import { composerField, newHere } from './newSession';
import { getPrefs, type Prefs, setPinned, setPrefs } from './prefs';
import { toggleBots } from './rail/BotColumn';
import { togglePinnedSession } from './pins';
import { botOf, hasColumn, placeOf, sessionRow, shownBot } from './roster';
import {
  approvalsAwaited,
  finder,
  help,
  QUOTA,
  railPanel,
  renamingChat,
  renamingPinned,
  renamingRow,
  settings,
} from './screen';
import { stepText } from './textSize';

export type GroupId = 'everywhere' | 'chat' | 'lists' | 'needsYou' | 'composer';

export const GROUPS: readonly { id: GroupId; title: string }[] = [
  { id: 'everywhere', title: 'Everywhere' },
  { id: 'chat', title: 'In a chat' },
  { id: 'lists', title: 'Lists: bots and sessions' },
  { id: 'needsYou', title: 'When a chat needs you' },
  { id: 'composer', title: 'Composer' },
];

/** A row of a list: `data-row` says which it is. */
export type RowKind = 'bot' | 'botChat' | 'project' | 'session';

interface Combo {
  /** `event.key`, in any case, or `event.code`. */
  key: string;
  mod?: true;
  alt?: true;
  shift?: true;
  /** `key` is a bracket, and this is the `event.code` of its key on a US keyboard. */
  bracket?: 'BracketLeft' | 'BracketRight';
}

export interface Command {
  id: string;
  /** None: only the finder has it. */
  group?: GroupId;
  label: string;
  /** The name in the finder, where the label of the sheet says too little there. */
  name?: string;
  /** The ways to type it, each as key caps. */
  keys?: string[][];
  /** Said after the caps. */
  note?: string;
  /** What is heard. None: a field, a list or the browser does it. */
  combos?: Combo[];
  /** The rows on which a list command acts. With the keys it acts on the focused row only. */
  rows?: RowKind[];
  /** The rows that show its key while they have the focus: three at most for a kind of row. */
  caps?: RowKind[];
  /** Heard before what a field would do with the key. */
  first?: true;
  /** The browser never gets the key, also where it does nothing. */
  ours?: true;
  /** A key that is held down does it again and again, not once. */
  repeats?: true;
  /** More words that the finder finds it by. */
  words?: string;
  /** Whether the finder offers it now. None: it never does. */
  offered?(store: CoreStore): boolean;
  /**
   * `event` is the key that asked, none from the finder. `false`: the key was not for this, and
   * does what it would do without it.
   */
  run?(store: CoreStore, event?: KeyboardEvent): void | boolean;
}

export const MOD = MAC ? '⌘' : 'Ctrl';
const always = () => true;

/** The control that does it, if it is on screen: a key does what a click would do. */
export const control = (act: string) =>
  [...document.querySelectorAll<HTMLButtonElement>(`[data-act="${act}"]`)]
    // A folded card or a closed list holds controls that he cannot see.
    .filter((button) => !button.closest('[inert]'))
    .at(-1);
const has = (act: string) => () => !!control(act);
export function press(act: string): boolean {
  const button = control(act);
  if (!button || button.disabled) return false;
  button.click();
  return true;
}

/** The composer's one chip says which parts its drop-down has. */
const hasPart = (part: 'effort' | 'approvals') => () => control('model')?.dataset[part] !== undefined;

/** Its keys press it with the part that they are for. `false`: there is no such part. */
export function openControls(section: 'model' | 'effort' | 'approvals'): boolean {
  if (section !== 'model' && !hasPart(section)()) return false;
  const chip = control('model');
  if (!chip) return false;
  chip.dataset.section = section;
  const pressed = press('model');
  delete chip.dataset.section;
  return pressed;
}

/**
 * A chat that opens has its approvals read again, and its page is not there until then. The key
 * waits for it.
 */
function openApprovals(store: CoreStore) {
  const { openId, draft } = store.getState();
  const ready = chatOnScreen(store) && hasPart('approvals')();
  if (draft || !openId || ready) return openControls('approvals');
  approvalsAwaited.set(openId);
  return true;
}

export const focusedRow = () =>
  document.activeElement?.closest<HTMLElement>('[data-row]') ?? null;

/** What a list command acts on: from a key the focused row, from the finder the open chat. */
interface Subject {
  conversationId?: string;
  botId?: string;
  projectId: string | null;
}

function subject(store: CoreStore, event?: KeyboardEvent): Subject {
  const state = store.getState();
  const botId = shownBot(state)?.id;
  const row = event && focusedRow();
  if (!row) {
    const { openId, conversation } = state;
    return { conversationId: openId ?? undefined, botId, projectId: conversation?.projectId ?? null };
  }
  // A row of the Pinned section stands in no project: the roster says where its session is.
  const session = row.dataset.session;
  const place = session ? placeOf(state.roster, session) : undefined;
  if (place) return { conversationId: session, ...place };
  const bot = state.roster?.bots.find((b) => b.id === row.dataset.bot);
  return {
    conversationId: row.dataset.session ?? row.dataset.conversation ?? bot?.chat.conversationId,
    botId: bot?.id ?? botId,
    projectId: row.closest<HTMLElement>('[data-project]')?.dataset.project || null,
  };
}

/** The open conversation, if it is a session and not a bot chat. */
function openSession(store: CoreStore) {
  const { openId, roster } = store.getState();
  return openId && botOf(roster, openId)?.chat.conversationId !== openId ? openId : null;
}

function nextNeedsYou(store: CoreStore) {
  const { roster, openId } = store.getState();
  const waiting = roster?.needsYou ?? [];
  const next = waiting[(waiting.findIndex((row) => row.conversationId === openId) + 1) % waiting.length];
  if (next) store.open(next.conversationId);
}

function toggleSessions(store: CoreStore) {
  const bot = shownBot(store.getState());
  // A bot without a session or a project has no column to close.
  if (bot && hasColumn(bot)) setColumnClosed(bot.id, !getPrefs().closed[bot.id]);
}

function focusComposer() {
  const field = composerField();
  field?.focus();
  return !!field;
}

function togglePin(store: CoreStore, event?: KeyboardEvent) {
  const { botId } = subject(store, event);
  const bot = store.getState().roster?.bots.find((b) => b.id === botId);
  if (!bot) return;
  setPinned(bot.id, !bot.pinned);
  store.tellPins();
}

/** The pin of the focused session, else of the open one. */
function pinnable(store: CoreStore, event?: KeyboardEvent) {
  const conversationId = event ? subject(store, event).conversationId : openSession(store);
  const session = conversationId && sessionRow(store.getState().roster, conversationId);
  return session && session.pin.allowed ? session : undefined;
}

const toggleHelp = (store: CoreStore) => help.set(help.get() ? null : whereHeIs(store));

/** The group that the sheet puts first. */
function whereHeIs(store: CoreStore): GroupId {
  if (focusedRow()) return 'lists';
  if (document.activeElement === composerField()) return 'composer';
  if (control('allow-once') || control('choice-1')) return 'needsYou';
  const { conversation, draft } = store.getState();
  return conversation || draft ? 'chat' : 'everywhere';
}

export const turnRuns = (store: CoreStore) =>
  !!store.getState().conversation?.composer.turnRunning;

/** `false` when no turn runs. */
export function stopTurn(store: CoreStore) {
  const { conversation } = store.getState();
  if (!conversation?.composer.turnRunning) return false;
  void store.send({ method: 'stop', params: { conversationId: conversation.id } });
  return true;
}

/** The conversation on screen, once it is the one that he asked for. */
function chatOnScreen(store: CoreStore) {
  const { conversation, openId } = store.getState();
  return conversation && conversation.id === openId ? conversation.id : null;
}

/** Opens the find bar, or goes back to it with its text selected. */
function findHere(store: CoreStore) {
  const id = chatOnScreen(store);
  if (!id) return;
  const field = document.querySelector<HTMLInputElement>('[data-find]');
  if (!field) return openFind(id);
  field.focus();
  field.select();
}

/** A page of the chat: most of the view, so that a little of what he read stays in sight. */
const PAGE = 0.875;

/** What is open over the chat, or hangs from the composer, and keeps these keys. */
const OPEN_OVER = '[role="dialog"], [role="menu"], [role="listbox"]';

/** Scrolls the chat. `false`: the keys are another field's, or of what is open. */
function scrollChat(event: KeyboardEvent | undefined, to: (view: HTMLElement) => number) {
  const view = document.querySelector<HTMLElement>('[data-transcript]');
  const at = event?.target as Element | undefined;
  if (!view || document.querySelector(OPEN_OVER)) return false;
  if (at !== composerField() && at?.closest?.(TYPING)) return false;
  view.scrollTop = to(view);
}

/** A key that scrolls the chat, in the composer too: the draft and the caret stay. */
const scrolls = (
  id: string,
  label: string,
  cap: string[],
  combo: Combo,
  to: (view: HTMLElement) => number,
): Command => ({
  id,
  group: 'chat',
  label,
  keys: [cap],
  combos: [combo],
  first: true,
  repeats: true,
  run: (_store, event) => scrollChat(event, to),
});

const DIGITS = [1, 2, 3, 4, 5, 6, 7, 8, 9];

/** Back (-1) or forward (1). The key does nothing at either end, and is never the browser's. */
const travel = (id: string, label: string, direction: -1 | 1, combo: Combo): Command => ({
  id,
  group: 'everywhere',
  label,
  keys: [[MOD, combo.key]],
  combos: [combo],
  // In a field too, before it can do anything else with the key.
  first: true,
  ours: true,
  offered: (store) => store.canGo(direction),
  run: (store) => void store.go(direction),
});

/** ⌘+, ⌘− and ⌘0, in a field too. */
const sized = (id: string, label: string, by: -1 | 0 | 1, cap: string, keys: string[]): Command => ({
  id,
  group: 'everywhere',
  label,
  keys: [[MOD, cap]],
  combos: keys.map((key) => ({ key, mod: true })),
  words: 'text size zoom font',
  offered: always,
  run: () => stepText(by),
});

/** Only the finder has these, the one that applies. */
function sidebarTo(side: Prefs['side']): Command {
  return {
    id: `sidebar-${side}`,
    label: `Move the sidebar to the ${side}`,
    words: 'layout side bots sessions',
    offered: () => getPrefs().side !== side,
    run: () => setPrefs(() => ({ side })),
  };
}

export const COMMANDS: readonly Command[] = [
  {
    id: 'finder',
    group: 'everywhere',
    label: 'Search and commands',
    keys: [[MOD, 'K']],
    combos: [{ key: 'k', mod: true }],
    run: () => finder.set(finder.get() ? null : { mode: 'search' }),
  },
  // A browser keeps ⌘N for itself, hence the Alt forms. In the app the ⌘ forms reach the page.
  {
    id: 'newHere',
    group: 'everywhere',
    label: 'New session here',
    keys: [[MOD, 'N']],
    combos: [
      { key: 'n', mod: true },
      { key: 'n', alt: true },
    ],
    offered: always,
    run: newHere,
  },
  {
    id: 'newPlace',
    group: 'everywhere',
    label: 'New session, choose where',
    keys: [['⇧', MOD, 'N']],
    combos: [
      { key: 'n', mod: true, shift: true },
      { key: 'n', alt: true, shift: true },
    ],
    offered: always,
    run: () => finder.set({ mode: 'places' }),
  },
  {
    id: 'bot',
    group: 'everywhere',
    label: 'Bot 1 to 9',
    keys: [[MOD, '1–9']],
    combos: DIGITS.map((n) => ({ key: `Digit${n}`, mod: true })),
    run(store, event) {
      const bot = store.getState().roster?.bots[Number(event?.code.slice('Digit'.length)) - 1];
      if (bot) store.open(bot.chat.conversationId);
    },
  },
  {
    id: 'nextNeedsYou',
    group: 'everywhere',
    label: 'Next chat that needs you',
    keys: [[MOD, 'J']],
    combos: [{ key: 'j', mod: true }],
    offered: (store) => !!store.getState().roster?.needsYou.length,
    run: nextNeedsYou,
  },
  travel('back', 'Back', -1, { key: '[', mod: true, bracket: 'BracketLeft' }),
  travel('forward', 'Forward', 1, { key: ']', mod: true, bracket: 'BracketRight' }),
  {
    id: 'rail',
    group: 'everywhere',
    label: 'Bots as a rail or a list',
    keys: [[MOD, 'B']],
    combos: [{ key: 'b', mod: true }],
    offered: always,
    run: toggleBots,
  },
  {
    id: 'sessions',
    group: 'everywhere',
    label: 'Show or hide the sessions',
    keys: [[MOD, '.']],
    combos: [{ key: '.', mod: true }],
    offered: (store) => {
      const bot = shownBot(store.getState());
      return !!bot && hasColumn(bot);
    },
    run: toggleSessions,
  },
  // Where Shift makes the plus, ⌘= is heard as well.
  sized('largerText', 'Larger text', 1, '+', ['+', '=']),
  sized('smallerText', 'Smaller text', -1, '−', ['-']),
  sized('usualText', 'Usual text size', 0, '0', ['0']),
  {
    id: 'settings',
    group: 'everywhere',
    label: 'Settings',
    keys: [[MOD, ',']],
    combos: [{ key: ',', mod: true }],
    words: 'preferences options sidebar gateway disconnect version',
    offered: always,
    // It only opens: the app's menu can hear the same chord.
    run: () => settings.set(true),
  },
  {
    id: 'help',
    group: 'everywhere',
    label: 'This sheet',
    name: 'Keyboard shortcuts',
    keys: [['?'], [MOD, '/']],
    combos: [{ key: '?' }, { key: '/', mod: true }],
    words: 'help keys',
    offered: always,
    run: toggleHelp,
  },

  {
    id: 'compose',
    group: 'chat',
    label: 'Type a message',
    keys: [['/'], [MOD, 'L']],
    combos: [{ key: '/' }, { key: 'l', mod: true }],
    offered: () => !!composerField(),
    run: focusComposer,
  },
  {
    id: 'stop',
    group: 'chat',
    label: 'Stop the turn',
    // Heard by the Esc handler, after everything else that takes Esc.
    keys: [['Esc']],
    offered: turnRuns,
    run: stopTurn,
  },
  {
    id: 'model',
    group: 'chat',
    label: 'Change the model',
    keys: [['⇧', MOD, 'M']],
    combos: [{ key: 'm', mod: true, shift: true }],
    offered: has('model'),
    run: () => openControls('model'),
  },
  {
    id: 'effort',
    group: 'chat',
    label: 'Change the effort',
    keys: [['⇧', MOD, 'E']],
    combos: [{ key: 'e', mod: true, shift: true }],
    // A model without levels has no effort part, and the key does nothing.
    offered: hasPart('effort'),
    run: () => openControls('effort'),
  },
  {
    id: 'approvals',
    group: 'chat',
    label: 'Change the approvals',
    keys: [['⇧', MOD, 'A']],
    combos: [{ key: 'a', mod: true, shift: true }],
    // There is no approvals part until the settings are read.
    offered: hasPart('approvals'),
    run: openApprovals,
  },
  {
    id: 'copyReply',
    group: 'chat',
    label: 'Copy the last reply',
    keys: [['⇧', MOD, 'C']],
    combos: [{ key: 'c', mod: true, shift: true }],
    words: 'clipboard answer message',
    offered: (store) => !!lastReply(store),
    run: copyLastReply,
  },
  {
    id: 'attach',
    group: 'chat',
    label: 'Attach files',
    keys: [[MOD, 'U']],
    combos: [{ key: 'u', mod: true }],
    words: 'file picture upload',
    offered: has('attach'),
    run: () => press('attach'),
  },
  {
    id: 'voice',
    group: 'chat',
    label: 'Record a voice note, then send it',
    keys: [[MOD, 'D']],
    combos: [{ key: 'd', mod: true }],
    words: 'microphone dictate',
    offered: () => has('voice')() || has('voice-send')(),
    run: () => press('voice-send') || press('voice'),
  },
  {
    id: 'tasks',
    group: 'chat',
    label: 'Running tasks',
    keys: [['T']],
    combos: [{ key: 't' }],
    offered: has('tasks'),
    run() {
      // A list that is open takes the focus. A closed one opens, and takes it then.
      const open = document.querySelector<HTMLElement>('[data-task]');
      if (open) open.focus();
      else return press('tasks');
    },
  },
  // A row of the open list hears its own keys.
  { id: 'taskDetail', group: 'chat', label: 'Full command of a task', keys: [['↵'], ['Space']], note: 'on a running task' },
  scrolls('pageUp', 'Page up', ['Page Up'], { key: 'PageUp' },
    (view) => view.scrollTop - view.clientHeight * PAGE),
  scrolls('pageDown', 'Page down', ['Page Down'], { key: 'PageDown' },
    (view) => view.scrollTop + view.clientHeight * PAGE),
  scrolls('oldest', 'Oldest loaded message', [MOD, '↑'], { key: 'ArrowUp', mod: true }, () => 0),
  {
    id: 'newest',
    group: 'chat',
    label: 'Newest message',
    keys: [[MOD, '↓']],
    combos: [{ key: 'ArrowDown', mod: true }],
    words: 'bottom latest',
    offered: has('newest'),
    run: () => press('newest'),
  },
  {
    id: 'find',
    group: 'chat',
    label: 'Find in this chat',
    keys: [[MOD, 'F']],
    combos: [{ key: 'f', mod: true }],
    words: 'search text messages',
    ours: true,
    offered: (store) => !!chatOnScreen(store),
    run: findHere,
  },
  {
    id: 'renameChat',
    group: 'chat',
    label: 'Rename this session',
    keys: [['R']],
    combos: [{ key: 'r' }],
    offered: (store) => !!openSession(store),
    run(store) {
      const id = openSession(store);
      if (!id) return false;
      renamingChat.set(id);
    },
  },

  { id: 'move', group: 'lists', label: 'Move down and up', keys: [['J', 'K', '↓', '↑']] },
  { id: 'columns', group: 'lists', label: 'Between the columns', keys: [['←', '→']] },
  {
    id: 'open',
    group: 'lists',
    label: 'Open',
    keys: [['↵']],
    rows: ['bot', 'botChat', 'project', 'session'],
    caps: ['bot', 'botChat', 'project', 'session'],
  },
  {
    id: 'newInProject',
    group: 'lists',
    label: 'New session in this project',
    keys: [['C']],
    combos: [{ key: 'c' }],
    rows: ['project', 'session'],
    caps: ['project'],
    run(store, event) {
      const { botId, projectId } = subject(store, event);
      if (botId) void store.startDraft({ botId, projectId });
    },
  },
  {
    id: 'archive',
    group: 'lists',
    label: 'Archive',
    keys: [['E']],
    combos: [{ key: 'e' }],
    rows: ['session'],
    caps: ['session'],
    // An archived session is open and in no list: it has nothing left to archive.
    offered: (store) => {
      const id = openSession(store);
      return !!id && !!sessionRow(store.getState().roster, id);
    },
    run(store, event) {
      const { conversationId } = subject(store, event);
      if (conversationId) void archiveSession(store, conversationId);
    },
  },
  {
    id: 'rename',
    group: 'lists',
    label: 'Rename',
    keys: [['R']],
    combos: [{ key: 'r' }],
    rows: ['session'],
    caps: ['session'],
    run(store, event) {
      const renaming = focusedRow()?.hasAttribute('data-pinned') ? renamingPinned : renamingRow;
      renaming.set(subject(store, event).conversationId ?? null);
    },
  },
  {
    id: 'pinSession',
    group: 'lists',
    label: 'Pin or unpin the session',
    keys: [['P']],
    combos: [{ key: 'p' }],
    // No cap: a session row shows three already.
    rows: ['session'],
    offered: (store) => !!pinnable(store),
    run(store, event) {
      const session = pinnable(store, event);
      if (session) togglePinnedSession(store, session.conversationId, session.pin);
    },
  },
  {
    id: 'pin',
    group: 'lists',
    label: 'Pin or unpin the bot',
    keys: [['P']],
    combos: [{ key: 'p' }],
    rows: ['bot'],
    caps: ['bot'],
    offered: (store) => !!shownBot(store.getState()),
    run: togglePin,
  },
  {
    id: 'unread',
    group: 'lists',
    label: 'Mark unread',
    keys: [['U']],
    combos: [{ key: 'u' }],
    rows: ['bot', 'botChat', 'session'],
    caps: ['botChat'],
    offered: (store) => !!store.getState().openId,
    run(store, event) {
      const { conversationId } = subject(store, event);
      if (conversationId) void store.send({ method: 'markUnread', params: { conversationId } });
    },
  },
  {
    id: 'undo',
    group: 'lists',
    label: 'Undo an archive',
    keys: [[MOD, 'Z']],
    combos: [{ key: 'z', mod: true }],
    offered: canUndoArchive,
    run: undoArchive,
  },

  {
    id: 'allowOnce',
    group: 'needsYou',
    label: 'Allow once',
    keys: [['A'], [MOD, '↵']],
    combos: [{ key: 'a' }, { key: 'Enter', mod: true }],
    // ⌘↵ in a composer with text in it must not queue that text.
    first: true,
    words: 'approve',
    offered: has('allow-once'),
    run: () => press('allow-once'),
  },
  {
    id: 'allowSession',
    group: 'needsYou',
    label: 'Always in this session',
    name: 'Allow always in this session',
    keys: [['⇧', 'A']],
    combos: [{ key: 'a', shift: true }],
    words: 'approve',
    offered: has('allow-session'),
    run: () => press('allow-session'),
  },
  {
    id: 'deny',
    group: 'needsYou',
    label: 'Deny',
    keys: [['X']],
    combos: [{ key: 'x' }],
    words: 'refuse reject',
    offered: has('deny'),
    run: () => press('deny'),
  },
  {
    id: 'pick',
    group: 'needsYou',
    label: 'Pick an answer',
    keys: [['1–9']],
    combos: DIGITS.map((n) => ({ key: String(n) })),
    run: (_store, event) => !!event && press(`choice-${event.key}`),
  },
  {
    id: 'ownWords',
    group: 'needsYou',
    label: 'Answer in your own words',
    keys: [['W']],
    combos: [{ key: 'w' }],
    offered: has('choice-1'),
    run: () => has('choice-1')() && focusComposer(),
  },

  // The composer hears its own keys.
  { id: 'send', group: 'composer', label: 'Send', keys: [['↵']] },
  { id: 'newLine', group: 'composer', label: 'New line', keys: [['⇧', '↵']] },
  {
    id: 'editQueued',
    group: 'composer',
    label: 'Edit the last queued message',
    keys: [['↑']],
    note: 'in an empty field',
  },
  {
    id: 'leave',
    group: 'composer',
    label: 'Leave the field',
    keys: [['Esc']],
    note: 'when no turn runs',
  },

  sidebarTo('right'),
  sidebarTo('left'),
  {
    id: 'quota',
    label: QUOTA,
    words: 'usage limits left reset providers claude codex',
    offered: always,
    run: () => railPanel.set({ title: QUOTA, held: true }),
  },
  {
    id: 'news',
    label: 'What’s new',
    words: 'updates release changelog',
    offered: () => !!updates.get().version,
    run: showNews,
  },
];

/** These are no text: they are heard in a field too, and the command says which field. */
const PAST_FIELDS = new Set(['PageUp', 'PageDown']);

/** Punctuation takes Shift on some layouts and not on others. */
const ANY_SHIFT = new Set(['?', '/', '.', '+', '=', '-', '0']);

/**
 * What a physical bracket key may type and still be another shortcut's: the text sizes, the help
 * sheet and the rest.
 */
const NOT_A_BRACKET = new Set(['+', '=', '-', '_', '0', '?', '/', '.', '[', ']']);

/**
 * On many layouts a bracket needs Option, and the bracket keys type other things. So the character
 * counts with ⌘, Option or not, and so does the place of the key. Ctrl with Alt is AltGr, which
 * only types.
 */
function hearsBracket({ key, bracket }: Combo, event: KeyboardEvent, mod: boolean) {
  if (event.key === key) return mod || event.metaKey;
  return mod && !event.shiftKey && event.code === bracket && !NOT_A_BRACKET.has(event.key);
}

/**
 * Back, forward or find, under a layer too, where the key does nothing and must still not be the
 * browser's.
 */
export const isOurs = (event: KeyboardEvent) =>
  COMMANDS.some((c) => c.ours && c.combos?.some((o) => hears(o, event, hasMod(event))));

/** AltGr arrives as Ctrl and Alt on some systems: it types. In a field on a Mac, Ctrl moves. */
const hasMod = (event: KeyboardEvent) =>
  (event.metaKey || (event.ctrlKey && !(MAC && isTyping(event)))) && !event.altKey;

const isTyping = (event: KeyboardEvent) => !!(event.target as Element).closest?.(TYPING);

function hears(combo: Combo, event: KeyboardEvent, mod: boolean) {
  if (combo.bracket) return hearsBracket(combo, event, mod);
  const alt = event.altKey && !event.metaKey && !event.ctrlKey;
  if (mod !== !!combo.mod || alt !== !!combo.alt) return false;
  if (!ANY_SHIFT.has(combo.key) && event.shiftKey !== !!combo.shift) return false;
  // With Option the character changes, so there the place of the key counts.
  if (combo.alt) return event.code === `Key${combo.key.toUpperCase()}`;
  return event.key.toLowerCase() === combo.key.toLowerCase() || event.code === combo.key;
}

/** Where letters are text, or an open menu or drop-down keeps them. */
const TYPING =
  'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="menu"], [data-typing]';

/** The command that a key asks for, among those that are heard `first` or later. */
export function commandFor(event: KeyboardEvent, first: boolean): Command | undefined {
  const typing = isTyping(event);
  const mod = hasMod(event);
  const bare = !mod && !event.altKey && !event.ctrlKey && !event.metaKey;
  if (bare && typing && !PAST_FIELDS.has(event.key)) return;
  const row = focusedRow()?.dataset.row as RowKind | '' | undefined;
  /** The finder and the sheet hear only the key that closes them. */
  const layer = help.get() ? 'help' : finder.get() ? 'finder' : null;
  const heard = COMMANDS.filter((c) => c.combos?.some((combo) => hears(combo, event, mod)));
  // A letter of the lists belongs to the focused row, also where that row has no use for it.
  const listLetter = heard.some((c) => c.rows);
  return heard.find(
    (c) =>
      !!c.first === first &&
      (!layer || c.id === layer) &&
      (c.rows ? !!row && c.rows.includes(row) : !(row && listLetter)),
  );
}
