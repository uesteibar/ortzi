// How times read, as the mock writes them.
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

const pad = (n: number) => String(n).padStart(2, '0');

const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

/** Calendar days here, not spans of 24 hours: a change of the clocks makes a day of 23 or 25. */
const daysBetween = (from: number, to: number) =>
  Math.round((startOfDay(to) - startOfDay(from)) / (24 * HOUR));

export const sameDay = (a: number, b: number) => startOfDay(a) === startOfDay(b);

/** When a conversation last moved. */
export function when(timeMs: number, now: number): string {
  const age = now - timeMs;
  if (age < MINUTE) return 'now';
  if (age < HOUR) return `${Math.floor(age / MINUTE)} min`;
  const days = daysBetween(timeMs, now);
  if (days === 0) return `${Math.floor(age / HOUR)} h`;
  if (days === 1) return 'Yesterday';
  const date = new Date(timeMs);
  if (days < 7) return WEEKDAYS[date.getDay()]!;
  return `${date.getDate()} ${MONTHS[date.getMonth()]}`;
}

/** When a limit resets: the time, with its weekday on another day, or a date that is far away. */
export function resets(timeMs: number, now: number): string {
  const days = daysBetween(now, timeMs);
  const date = new Date(timeMs);
  if (days > 6) return `${date.getDate()} ${MONTHS[date.getMonth()]}`;
  return days === 0 ? clock(timeMs) : `${WEEKDAYS[date.getDay()]} ${clock(timeMs)}`;
}

/** How long a request has waited. */
export function since(sinceMs: number, now: number): string {
  const age = now - sinceMs;
  return age < HOUR ? `${Math.max(1, Math.floor(age / MINUTE))} min` : `${Math.floor(age / HOUR)} h`;
}

/** How long the running turn has taken. */
export function elapsed(startedAtMs: number, now: number): string {
  const seconds = Math.max(0, Math.floor((now - startedAtMs) / 1000));
  const minutes = Math.floor(seconds / 60);
  return minutes ? `${minutes}m ${pad(seconds % 60)}s` : `${seconds}s`;
}

/** The length of a voice note. */
export const duration = (seconds: number) => `${Math.floor(seconds / 60)}:${pad(seconds % 60)}`;

/** The time of day of a message or a step. */
export function clock(timeMs: number): string {
  const date = new Date(timeMs);
  return `${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

const FULL_WEEKDAYS = [
  'Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday',
];
const FULL_MONTHS = [
  'January', 'February', 'March', 'April', 'May', 'June',
  'July', 'August', 'September', 'October', 'November', 'December',
];

/** What a day of the chat is called. */
export function dayName(timeMs: number, now: number): string {
  const days = daysBetween(timeMs, now);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  const date = new Date(timeMs);
  if (days < 7) return FULL_WEEKDAYS[date.getDay()]!;
  const name = `${date.getDate()} ${FULL_MONTHS[date.getMonth()]}`;
  return date.getFullYear() === new Date(now).getFullYear() ? name : `${name} ${date.getFullYear()}`;
}
