// Whether the sessions column shows. A bot with nothing to list has none; else it is as he left it.
import { useCore } from '../core';
import { setPrefs, usePrefs } from '../prefs';
import { hasColumn, shownBot } from '../roster';

export const setColumnClosed = (botId: string, closed: boolean) =>
  setPrefs((p) => ({ closed: { ...p.closed, [botId]: closed } }));

export function useColumn() {
  const botId = useCore((s) => shownBot(s)?.id);
  const has = useCore((s) => {
    const bot = shownBot(s);
    return !!bot && hasColumn(bot);
  });
  const closed = usePrefs((p) => !!(botId && p.closed[botId]));
  return { botId, has, off: !has || closed };
}
