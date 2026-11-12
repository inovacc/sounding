// Organizar (read-only): the shapes of `organize::duplicates` (docs/ORGANIZE.md section 5) and the pure
// helpers the window uses to decide what to suggest. No logic about duplicates lives here: the report
// comes from the Rust command and is only filtered and worded.

export type Verdict = "redundante" | "aporta" | "desconocido";

export interface OrganizeBranch {
  name: string;
  own_commits: number | null;
}

export interface OrganizeCopy {
  root: string;
  slug: string;
  head: string | null;
  branches: OrganizeBranch[];
  stashes: number | null;
  dirty: number | null;
  verdict: Verdict;
  reasons: string[];
}

export interface OrganizeProject {
  key: string;
  org: string | null;
  repo: string;
  canonical: string;
  canonical_head: string | null;
  canonical_dirty: number | null;
  canonical_stashes: number | null;
  copies: OrganizeCopy[];
}

export interface DuplicatesReport {
  generated_at: string;
  projects: OrganizeProject[];
  nested: { root: string; parent: string }[];
  possible_forks: { root_commit: string; projects: string[] }[];
  unclassified: { root: string; reason: string }[];
}

/** Lowercase, forward slashes, no trailing slash: enough to compare Windows paths as the index writes them. */
function norm(path: string): string {
  return path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

function inside(root: string, folder: string): boolean {
  const r = norm(root);
  const f = norm(folder);
  return r === f || r.startsWith(`${f}/`);
}

/** The projects with at least one copy (or the canonical one) inside `folder`. */
export function projectsUnder(report: DuplicatesReport, folder: string): OrganizeProject[] {
  return report.projects.filter((p) => inside(p.canonical, folder) || p.copies.some((c) => inside(c.root, folder)));
}

export function suggestionText(count: number, folder: string): string {
  return `Encontré ${count} ${count === 1 ? "proyecto" : "proyectos"} con copias repetidas en ${folder}`;
}

export function verdictLabel(v: Verdict): string {
  return v;
}
