// Which release is newer, and what the ones in between bring. The entries are those of
// `changelog.json` at the root of the repository.

export interface Change {
  title: string;
  text: string;
}

export interface Release {
  version: string;
  date: string;
  changes: Change[];
}

const SHAPE = /^(\d+)\.(\d+)\.(\d+)$/;

/** Above zero when `a` is the newer one. `null` when either is not a version. */
function compare(a: string, b: string): number | null {
  const [one, two] = [SHAPE.exec(a), SHAPE.exec(b)];
  if (!one || !two) return null;
  for (let part = 1; part <= 3; part++) {
    const difference = Number(one[part]) - Number(two[part]);
    if (difference) return difference;
  }
  return 0;
}

export const isNewer = (version: string, than: string) => (compare(version, than) ?? 0) > 0;

/**
 * The releases after `mine`, up to and with `upTo`, newest first. The list may come from a release
 * file, so it is not taken at its word.
 */
export function releasesBetween(releases: readonly Release[], mine: string, upTo: string): Release[] {
  if (!Array.isArray(releases)) return [];
  return releases
    .filter((r: Release | null) => r && Array.isArray(r.changes))
    .filter((r) => isNewer(r.version, mine) && !isNewer(r.version, upTo))
    .sort((a, b) => compare(b.version, a.version)!);
}
