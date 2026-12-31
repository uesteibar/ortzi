// What the core says of the bots, changed on its way to the page.
import type { Page } from '@playwright/test';
import type { Mark, Roster } from '../src/core/types';

/**
 * Listens to the core's rosters. `send` gives the page the last one with a change in it, as a new
 * roster of the core. Call it before the page loads.
 */
export async function changeRoster(page: Page, core: string) {
  let last: Roster | null = null;
  // A roster of the test is newer than every one of the core.
  let ahead = 1_000_000;
  let toPage: (roster: Roster) => void = () => {};
  await page.routeWebSocket(core, (socket) => {
    socket.connectToServer().onMessage((message) => {
      const sent = JSON.parse(String(message)) as { event?: string; payload?: Roster };
      if (sent.event === 'roster') last = sent.payload!;
      socket.send(message);
    });
    toPage = (payload) => socket.send(JSON.stringify({ event: 'roster', payload }));
  });
  const send = (change: (roster: Roster) => void) => {
    last = structuredClone(last!);
    change(last);
    last.revision = ahead++;
    toPage(last);
  };
  return {
    send,
    /** Sets the mark of a bot chat. `first`: the bot also moves to the top. */
    mark: (botId: string, mark: Mark, first = false) =>
      send((roster) => {
        const bot = roster.bots.find((b) => b.id === botId)!;
        bot.chat.mark = mark;
        if (first) roster.bots = [bot, ...roster.bots.filter((b) => b !== bot)];
      }),
  };
}
