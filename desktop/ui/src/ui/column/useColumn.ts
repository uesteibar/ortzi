// Whether the sessions column shows. A bot without sessions has none; else it is as he left it.
import { useCore } from '../core';
import { setPrefs, usePrefs } from '../prefs';
import { hasSessions, shownBot } from '../roster';

export const setColumnClosed = (botId: string, closed: boolean) =>
  setPrefs((p) => ({ closed: { ...p.closed, [botId]: closed } }));

export function useColumn() {
  const botId = useCore((s) => shownBot(s)?.id);
  const has = useCore((s) => {
    const bot = shownBot(s);
    return !!bot && hasSessions(bot);
  });
  const closed = usePrefs((p) => !!(botId && p.closed[botId]));
  return { botId, has, off: !has || closed };
}
