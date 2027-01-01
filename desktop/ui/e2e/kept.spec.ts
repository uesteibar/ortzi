// A start with the list that was kept from the last run: the bots are there and the chat is not,
// until the gateway answers. The fixture core keeps nothing, so the test stands between it and the
// page and says what a core with a kept list says.
import type { Connection, Push, Roster } from '../src/core/types';
import { botRow, expect, test } from './harness';

const AWAY = 'This chat opens when the gateway answers.';
const UNREACHABLE = 'The gateway cannot be reached';

test('a chat waits for the gateway, says so while it is away, and opens when it answers', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  let connection: Connection | null = { state: 'returning', message: null, retry: null };
  let roster: Roster | null = null;
  let revision = 0;
  const held: (string | Buffer)[] = [];
  let toPage: (message: string | Buffer) => void = () => {};
  const say = () => {
    const payload = { ...roster!, connection, revision: ++revision };
    toPage(JSON.stringify({ event: 'roster', payload }));
  };
  await page.routeWebSocket(core, (socket) => {
    toPage = (message) => socket.send(message);
    socket.connectToServer().onMessage((message) => {
      const sent = JSON.parse(String(message)) as Push | { event?: undefined };
      if (sent.event === 'roster') {
        roster = sent.payload;
        say();
      } else if (sent.event === 'conversation' && connection) held.push(message);
      else socket.send(message);
    });
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  const main = page.getByRole('main');
  const chat = (text: string) => main.getByRole('status').filter({ hasText: text });

  await expect(botRow(page, 'Orbit')).toBeVisible();
  await expect(chat('Loading…')).toBeVisible();
  await expect(page.getByRole('status', { name: 'Connecting' })).toBeVisible();

  connection = { state: 'offline', message: UNREACHABLE, retry: null };
  say();
  await expect(chat(AWAY)).toBeVisible();
  await expect(chat('Loading…')).toHaveCount(0);
  await expect(page.getByRole('status', { name: 'Connection' })).toHaveText(
    `Offline · ${UNREACHABLE}`,
  );
  await expect(botRow(page, 'Orbit')).toBeVisible();

  connection = null;
  say();
  for (const message of held.splice(0)) toPage(message);
  await expect(main.getByRole('heading', { name: 'Orbit' })).toBeVisible();
  await expect(main.getByRole('textbox', { name: 'Message' })).toBeVisible();
  await expect(chat(AWAY)).toHaveCount(0);
});
