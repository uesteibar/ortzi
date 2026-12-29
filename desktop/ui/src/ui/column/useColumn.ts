// Whether the sessions column shows. A bot without sessions has none; else it is as he left it.
import { useCore } from '../core';
import { setPrefs, usePrefs } from '../prefs';
import { botOf, hasSessions } from '../roster';

export const setColumnClosed = (botId: string, closed: boolean) =>
  setPrefs((p) => ({ closed: { ...p.closed, [botId]: closed } }));

export function useColumn() {
  const botId = useCore((s) => botOf(s.roster, s.openId)?.id);
  const has = useCore((s) => {
    const bot = botOf(s.roster, s.openId);
    return !!bot && hasSessions(bot);
  });
  const closed = usePrefs((p) => !!(botId && p.closed[botId]));
  return { botId, has, off: !has || closed };
}
