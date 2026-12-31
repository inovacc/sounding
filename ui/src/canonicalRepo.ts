// Which indexed folders are the canonical copy of a project, from the folders saved in Configuración and the
// organizations' own homes. No path of one machine is written here (BUG-182).

/** The two folders of repositories as saved (`repository_folders`); null when not set. */
export interface CanonicalFolders {
  repositories: string | null;
  workspace: string | null;
}

/** org (lower case) -> the root it lives under. */
export type Homes = Map<string, string>;

/** The same folder however it is written: any case, `/` or `\`, repeated or trailing separators ignored. */
export function folderKey(folder: string): string {
  return folder.toLowerCase().split(/[\\/]+/).filter(Boolean).join("\\");
}

/** How canonical the folder `root` is, lower is preferred; null when it is not canonical. Only `<folder>\<org>\<repo>`
 * itself counts. 0: under the folder of the repositories in use, which the duplicates report prefers too
 * (`preferred_folders`). 1: under the folder of every repository, or under its organization's own home. */
export function canonicalRank(root: string, folders: CanonicalFolders, homes: Homes): number | null {
  const parts = folderKey(root).split("\\");
  if (parts.length < 3) return null;
  const org = parts[parts.length - 2];
  const base = parts.slice(0, -2).join("\\");
  // `_origen` holds source folders moved in to be converted (operator, 2026-11-13) and `worktrees` the features'
  // folders (`<home>\worktrees\<name>`): copies, never canonical.
  const holds = (folder: string | null) => !!folder && folderKey(folder) === base && !org.startsWith("_") && org !== "worktrees";
  if (holds(folders.workspace)) return 0;
  if (holds(folders.repositories)) return 1;
  const home = homes.get(org);
  return home !== undefined && folderKey(home) === base ? 1 : null;
}

/** The canonical rows, and every other row. A canonical row whose project also has one of a better rank is not a
 * second entry: it goes with the others, to be listed as a copy. */
export function splitCanonical<T>(rows: T[], rankOf: (row: T) => number | null, keyOf: (row: T) => string | null): { canon: T[]; others: T[] } {
  const best = new Map<string, number>();
  for (const row of rows) {
    const key = keyOf(row);
    const rank = rankOf(row);
    if (key !== null && rank !== null) best.set(key, Math.min(rank, best.get(key) ?? rank));
  }
  const canon: T[] = [];
  const others: T[] = [];
  for (const row of rows) {
    const key = keyOf(row);
    const rank = rankOf(row);
    if (rank !== null && (key === null || rank === best.get(key))) canon.push(row);
    else others.push(row);
  }
  return { canon, others };
}
