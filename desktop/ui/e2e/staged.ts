// A conversation that holds what a test puts in it, and changes only as the test says.
import type { Locator, Page } from '@playwright/test';
import type { Change, Item, Push, StatusLine } from '../src/core/types';
import { expect } from './harness';

export const main = (page: Page) => page.getByRole('main');
export const box = async (at: Locator) => (await at.boundingBox())!;
export const scroller = (page: Page) => main(page).locator('.scroll');
export const toEnd = (page: Page) =>
  scroller(page).evaluate((node) => node.scrollHeight - node.scrollTop - node.clientHeight);

export const reply = (id: string, markdown: string): Item => ({
  id,
  timeMs: 0,
  body: { type: 'reply', markdown, streaming: false, to: null, parts: [] },
});
export const replies = (name: string, count: number) =>
  Array.from({ length: count }, (_, i) => reply(`${name}${i}`, `Short ${name} ${i}.`));

/** The app with these items in its first conversation. An item that is sent replaces its own. */
export async function staged(
  page: Page,
  site: string,
  core: string,
  items: Item[],
  status: StatusLine | null = null,
) {
  let send = (_push: Push) => {};
  let at = { conversationId: '', revision: 0 };
  await page.routeWebSocket(core, (socket) => {
    send = (push) => socket.send(JSON.stringify(push));
    socket.connectToServer().onMessage((message) => {
      const push = JSON.parse(String(message)) as Push;
      if ('event' in push && push.event === 'patch') return;
      if (!('event' in push) || push.event !== 'conversation') return socket.send(message);
      const { id, revision } = push.payload;
      at = { conversationId: id, revision };
      const held = { items, status, firstNewItemId: null, hasOlder: false };
      send({ ...push, payload: { ...push.payload, ...held } });
    });
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await expect(scroller(page).locator('[data-index]')).not.toHaveCount(0);
  return (next: Item | Change) => {
    const change = 'type' in next ? next : { type: 'itemReplaced' as const, item: next };
    at = { ...at, revision: at.revision + 1 };
    send({ event: 'patch', payload: { ...at, change } });
  };
}

/** Presses `at` with the mouse itself, as `click` may scroll the view first. It must not move. */
export async function pressInPlace(page: Page, at: Locator) {
  const { x, y, height } = await box(at);
  await page.mouse.click(x + 40, y + height / 2);
  await page.waitForTimeout(500);
  expect((await box(at)).y).toBeCloseTo(y, 0);
}
