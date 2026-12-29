// The web addresses in his words. His words are not markdown, so they are found here.
const ADDRESS = /https?:\/\/[^\s<>"`]+/gi;
const OPENING: Record<string, string> = { ')': '(', ']': '[', '}': '{' };

const count = (text: string, mark: string) => text.split(mark).length - 1;

/** Without the punctuation of the sentence around it. A bracket stays if the address opened it. */
function trim(found: string): string {
  const last = found.slice(-1);
  const opening = OPENING[last];
  const around = opening ? count(found, last) > count(found, opening) : /[.,;:!?']/.test(last);
  return around ? trim(found.slice(0, -1)) : found;
}

/** The text in pieces: every second one, from the second, is an address. */
export function splitAddresses(text: string): string[] {
  const parts: string[] = [];
  let from = 0;
  for (const match of text.matchAll(ADDRESS)) {
    const address = trim(match[0]);
    if (/^https?:\/*$/i.test(address)) continue;
    parts.push(text.slice(from, match.index), address);
    from = match.index + address.length;
  }
  parts.push(text.slice(from));
  return parts;
}
