// The patch rule of docs/seam.md.
import type { Change, Conversation, ConversationPatch, Item, Step } from './types';

/** `gap`: a revision is missing, so only a new snapshot helps. */
export type Patched = Conversation | 'ignore' | 'gap';

export function applyPatch(held: Conversation | null, patch: ConversationPatch): Patched {
  if (held?.id !== patch.conversationId || patch.revision <= held.revision) return 'ignore';
  if (patch.revision > held.revision + 1) return 'gap';
  return { ...held, ...changed(held, patch.change), revision: patch.revision };
}

// Items are never removed or moved, and the one that changes is near the end.
function replace(items: Item[], id: string, next: (item: Item) => Item): Item[] {
  const at = items.findLastIndex((item) => item.id === id);
  if (at < 0) return items;
  const copy = items.slice();
  copy[at] = next(items[at]!);
  return copy;
}

/** The steps that changed in their places, and the new ones at the end. */
function joined(steps: readonly Step[], changed: readonly Step[]): Step[] {
  const next = steps.slice();
  for (const step of changed) {
    const at = next.findLastIndex((held) => held.id === step.id);
    if (at < 0) next.push(step);
    else next[at] = step;
  }
  return next;
}

/** A reply that grows at its end: what stands before its last words stays as it is. */
function grown({ body, ...item }: Item, text: string): Item {
  if (body.type !== 'reply') return { ...item, body };
  const last = body.parts.at(-1);
  const parts =
    last?.type === 'markdown'
      ? body.parts.with(-1, { ...last, text: last.text + text })
      : body.parts;
  return { ...item, body: { ...body, markdown: body.markdown + text, parts } };
}

function changed(held: Conversation, change: Change): Partial<Conversation> {
  switch (change.type) {
    case 'itemAdded':
      return { items: [...held.items, change.item] };
    case 'textAppended':
      return { items: replace(held.items, change.itemId, (item) => grown(item, change.text)) };
    case 'itemReplaced':
      return { items: replace(held.items, change.item.id, () => change.item) };
    case 'itemsInserted': {
      const before = change.beforeItemId;
      const at = before === null ? held.items.length : held.items.findIndex((i) => i.id === before);
      return at < 0 ? {} : { items: held.items.toSpliced(at, 0, ...change.items) };
    }
    case 'olderChanged':
      return { hasOlder: change.hasOlder };
    case 'statusChanged':
      return { status: change.status };
    case 'statusSaid': {
      const { type: _, ...said } = change;
      return { status: held.status && { ...held.status, ...said } };
    }
    case 'stepsChanged':
      return {
        status: held.status && { ...held.status, steps: joined(held.status.steps, change.steps) },
      };
    case 'queueChanged':
      return { queue: change.queue };
    case 'requestChanged':
      return { request: change.request, requestFolded: change.folded };
    case 'composerChanged':
      return { composer: change.composer };
    case 'archiveChanged':
      return { archive: change.archive };
    case 'pinChanged':
      return { pin: change.pin };
    case 'titleChanged':
      return { title: change.title };
    case 'tasksChanged':
      return { tasks: change.tasks };
    case 'cameChanged':
      return { came: change.came };
  }
}
