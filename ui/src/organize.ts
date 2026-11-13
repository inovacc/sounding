// Organizar: the shapes of `organize::duplicates` (docs/ORGANIZE.md section 5), of `organize::plan` and of
// `organize::apply`'s outcome, and the pure helpers the window uses to decide what to suggest. No logic about duplicates lives here: the report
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

/** The words `organize::Action` serializes as. */
export type PlanAction = "crear" | "añadir ramas" | "ya está" | "recuperable" | "omitir" | "conflicto";

export const PLAN_ACTIONS: PlanAction[] = ["crear", "añadir ramas", "ya está", "recuperable", "omitir", "conflicto"];

export interface PlanBranch {
  name: string;
  kind: string;
  source: string;
  source_ref: string | null;
  oid: string | null;
}

export interface PlanItem {
  key: string;
  org: string | null;
  repo: string | null;
  target: string | null;
  action: PlanAction;
  class: string;
  source: string;
  head_ref: string | null;
  branches: PlanBranch[];
  notes: string[];
  reason: string;
}

export interface OrganizePlan {
  generated_at: string;
  dest: string;
  refused: string | null;
  items: PlanItem[];
  by_action: Record<string, number>;
}

export type ApplyStatus = "done" | "skipped" | "failed" | "cancelled";

export interface ApplyProject {
  key: string;
  target: string | null;
  action: PlanAction;
  status: ApplyStatus;
  steps_done: number;
  steps_skipped: number;
  refs_written: number;
  refs_present: number;
  refs_verified: number;
  conflicts: string[];
  error: string | null;
  reason: string | null;
}

export interface ApplyOutcome {
  dest: string;
  projects: ApplyProject[];
  cancelled: boolean;
}

/** What apply writes: `crear`, `añadir ramas` and a `recuperable` that has a target. Mirrors `organize::apply`. */
export function writesItem(i: PlanItem): boolean {
  return i.action === "crear" || i.action === "añadir ramas" || (i.action === "recuperable" && i.target !== null);
}

export function itemName(i: PlanItem): string {
  return i.org && i.repo ? `${i.org}/${i.repo}` : i.key;
}

export interface AlmanacAnswer {
  error?: string;
  drive?: string;
  found?: number;
  indexed?: number;
  unreadable_recorded?: number;
  failed?: number;
  already_in_index?: number;
}
