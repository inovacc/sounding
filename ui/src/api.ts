// Typed wrappers over the Tauri commands in crates/app/src/main.rs. The shapes
// mirror the serde output of the Rust types field for field.
import { invoke } from "@tauri-apps/api/core";
import type { LumiContentBlock } from "panel";
import type { ApplyOutcome, DuplicatesReport, OrganizePlan } from "./organize";

/** The plan as `organize_plan` answers it: with the fingerprint Aplicar sends back. */
export type ShownPlan = OrganizePlan & { fingerprint: string };

/** The first words of the backend's refusal when the plan is no longer the one shown (`PLAN_CHANGED` in main.rs). */
export const PLAN_CHANGED = "El plan cambió desde que se mostró";

/** One Organizar apply run (or part `I/N` of a parallel one), from whichever process started it. */
export type OrganizeRun = {
  dest: string;
  part: string;
  total: number;
  done: number;
  failed: number;
  project: string | null;
  step: string | null;
  started_at: string;
  updated_at: string;
  state: "running" | "finished" | "stopped";
};

/** What /doctor shows (`lumi::PlatformReport`): the health check's sentence and, on a failure, net's redacted diagnosis. */
export type PlatformReport = {
  ok: boolean;
  detail: string;
  diagnosis: string | null;
};

/** Every apply on the index; the totals are over the running ones. */
export type Activity = {
  id: number;
  label: string;
  done: number;
  total: number;
  current: string | null;
  started: number;
  failed: boolean;
};

export type OrganizeProgress = {
  runs: OrganizeRun[];
  running: number;
  done: number;
  total: number;
  failed: number;
  percent: number;
};

export interface RepositoryRow {
  id: number;
  root: string;
  head: string | null;
  head_ref: string | null;
  commits: number;
  files: number;
  commits_truncated: boolean;
  scanned_at: number;
  /** The project identity of `origin` (no credentials); null without a usable origin. */
  origin_key: string | null;
  /** The oldest parentless commit reachable from HEAD; null when it could not be told. */
  root_commit: string | null;
}

/** A request that left for the platform, as its upload row keeps it: sizes, a digest and codes, never the body. */
/** The two folders of repositories (Configuración): every repository, and the ones in use. */
export interface RepositoryFolders {
  repositories: string | null;
  workspace: string | null;
}

/** One organization of the index and the root it lives under (null: the folder of every repository). */
export interface OrganizationArea {
  org: string;
  repositories: number;
  home: string | null;
}

/** The window event Configuración sends after saving the folders; its detail is the saved [`RepositoryFolders`]. */
export const REPOSITORY_FOLDERS_SAVED = "sounding:repository-folders-saved";
/** Sent with `true` when Configuración starts saving folders or an area, and `false` when it ends: Organizar computes and
 *  applies nothing in between. */
export const REPOSITORY_FOLDERS_SAVING = "sounding:repository-folders-saving";
/** Whether a save is running now, for a view opened while it runs. Set only by [`announceFolderSave`]. */
export const folderSaveState = { active: false, running: 0 };
/** Marks one folder or area save as started or ended, and tells every open view whether any is still running: a
 *  count, so the end of one save never clears the mark of another (Codex review of PR #34, pass 39). */
export function announceFolderSave(started: boolean) {
  folderSaveState.running = Math.max(0, folderSaveState.running + (started ? 1 : -1));
  folderSaveState.active = folderSaveState.running > 0;
  window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVING, { detail: folderSaveState.active }));
}

export interface UploadRow {
  id: number;
  at: number;
  provider: string;
  model: string;
  route: string;
  bytes: number;
  sha256: string;
  kinds: string;
  status: string;
  outcome: string | null;
  response_bytes: number | null;
  duration_ms: number | null;
}

/** Lumi's gate on this computer (spec/19 section 3.1): its state, as text too, the delay left and when the PIN was set. */
export type GateState = "UNINITIALIZED" | "INITIALIZATION_PENDING" | "PIN_ENROLLMENT" | "ACTIVE" | "LOCKED" | "RECOVERY_REQUIRED" | "RECOVERY_IN_PROGRESS";
export interface GateStatus {
  state: GateState;
  text: string;
  retry_after_s: number;
  enrolled_at: number | null;
}

/** A security event (spec/19 section 5.5): never the PIN or anything derived from it. */
export interface SecurityEvent {
  at: string;
  surface: string;
  actor: string;
  outcome: string;
  counter?: number;
  transition?: string;
  retry_after_s?: number;
  form?: string;
}

export interface GitHubRemoteRow {
  repo_id: number;
  owner: string | null;
  name: string | null;
}

export interface CommitInfo {
  id: string;
  parents: string[];
  author_name: string;
  author_email: string;
  author_time: number;
  committer_time: number;
  summary: string;
}

export type DiffLineKind = "context" | "added" | "removed";

export interface DiffLine {
  kind: DiffLineKind;
  old_no: number | null;
  new_no: number | null;
  text: string;
}

export interface DiffHunk {
  header: string;
  lines: DiffLine[];
}

export type FileChangeKind = "added" | "deleted" | "modified" | "renamed" | "copied" | "typechange" | "other";

export interface FileDiff {
  path: string;
  old_path: string | null;
  change: FileChangeKind;
  additions: number;
  deletions: number;
  binary: boolean;
  truncated: boolean;
  hunks: DiffHunk[];
}

export interface WorktreeDiff {
  head: string | null;
  files: FileDiff[];
  files_truncated: boolean;
}

export interface Count {
  label: string;
  count: number;
}

export interface Insights {
  metrics: {
    commits: number;
    authors: number;
    first_commit: number | null;
    last_commit: number | null;
    top_authors: Count[];
    by_month: Count[];
    files: number;
    total_bytes: number;
    by_extension: { extension: string; files: number; bytes: number }[];
  };
  findings: Finding[];
  per_kind: number;
}

export type FindingKind = "sensitive_name" | "large_file" | "binary" | "generated_folder";

export interface Finding {
  kind: FindingKind;
  path: string;
  size: number;
}

export interface Effort {
  score: number;
  tshirt: string;
  size: string;
  methodology: string;
  dimensions: { dimension: string; score: number; weight: number; contribution: number; at: string | null }[];
  functions: number;
  code_lines: number;
  public_items: number;
  hotspot_count: number;
  hotspot_code_share: number | null;
  top_decile_decision_share: number | null;
  mccabe: { median: number; p75: number; p90: number; p95: number; p99: number; max: number };
  confidence: { value: number; analyzed: number; source_files: number; limitations: string[] };
  languages: { language: string; files: number }[];
  revision: { commit: string; branch: string | null; dirty: boolean };
  hotspots: { function: string; score: number; tshirt: string; size: string; mccabe: number; cognitive: number; code_lines: number }[];
}

export interface KnowledgeDoc {
  doc: string;
  markdown: string;
  head: string | null;
  model: string;
  generated_at: number;
}

export interface KnowledgeEntry {
  id: string;
  title: string;
  doc: KnowledgeDoc | null;
}

export interface KnowledgeGraphNode {
  id: string;
  label: string;
  kind: string;
  path: string;
  line: number;
  content: string | null;
  /** On file nodes: the language the extractor read the file as. */
  language?: string;
}

export interface KnowledgeGraphEdge {
  source: string;
  target: string;
  kind: string;
}

/** Understand Anything with AI for one repository: the person's permission, a client's repository (never), and what
 * UA's agents wrote for the current HEAD: the domain graph, the layers, the tour and the node summaries (UA's JSON). */
export interface UaAiStatus {
  allowed: boolean;
  client: string | null;
  domain: string | null;
  generated_at: number | null;
  layers: string | null;
  layers_at: number | null;
  tour: string | null;
  tour_at: number | null;
  /** The person also allowed the source text to leave, for the node summaries. */
  source_allowed: boolean;
  summaries: string | null;
  summaries_at: number | null;
}

/** An original CodeGraph or Graphify view of the selected repository: its frame address once ready. */
export interface OriginalViewStatus {
  state: "preparing" | "ready" | "failed";
  step: string;
  url: string | null;
}

export interface KnowledgeGraph {
  repo_id: number;
  repository_name: string;
  head: string;
  truncated: boolean;
  /** Files the extractor could not read. */
  skipped_files?: number;
  parser?: string;
  nodes: KnowledgeGraphNode[];
  edges: KnowledgeGraphEdge[];
}

export interface KnowledgeSourceFile {
  path: string;
  language: string;
  content: string;
  sizeBytes: number;
  lineCount: number;
}

export interface ChangeEstimate {
  size: string;
  tshirt: string;
  score: number;
  model: string;
  factors: { name: string; input: string; score: number; weight: number; contribution: number }[];
  affected: { targets: number; direct_importers: number; reachable_files: number; related_tests: number; packages: number };
  effort: { status: string; reason?: string; [k: string]: unknown };
  targets: { id: string; code_lines: number; score: number; size: string }[];
  commits_matched: number;
  candidates: number;
}

export interface LumiTurn {
  /** Stable identity within the persisted conversation; absent only on pre-migration records. */
  id?: string;
  role: "user" | "assistant";
  content: string;
  /** Versioned, independently renderable Lumi blocks. Omitted by older hosts and stored responses. */
  content_blocks?: LumiContentBlock[];
  /** The panel's note that an image rode with this question; the image itself is not kept. */
  attached?: boolean;
  /** Set on a person's note typed into a running agent session (never sent to the platform model): the session's id and name. */
  session?: string;
  via?: string;
}

/** One image riding with the next question (base64); never stored. */
export interface LumiImage {
  mime_type: "image/png" | "image/jpeg";
  data: string;
}

export interface LumiAnswer {
  text: string;
  /** Structured content blocks when a host/provider supplies them; legacy text remains supported. */
  content_blocks?: LumiContentBlock[];
  prompt_tokens: number;
  completion_tokens: number;
  cut_short: boolean;
  selected_repo_id?: number;
  organization_view?: string;
  activities: string[];
}

export interface LumiArtifact {
  id: string;
  workspace_id: string;
  conversation_id: string;
  message_id: string;
  author: string;
  mime_type: string;
  filename: string | null;
  checksum: string;
  current_revision: number;
  draft: boolean;
  metadata_json: string;
  created_at: number;
  updated_at: number;
  content: string;
}

export interface LumiArtifactRevision {
  artifact_id: string;
  revision: number;
  content: string;
  checksum: string;
  author: string;
  created_at: number;
  audit_json: string;
}

export interface LumiArtifactCreate {
  id: string;
  workspace_id: string;
  conversation_id: string;
  message_id: string;
  author: string;
  mime_type: string;
  filename: string | null;
  content: string;
  draft: boolean;
  metadata_json: string;
  audit_json: string;
}

export type LumiSetupResult = "stored" | "stored_for_session" | "rejected" | "no_connection" | "audit_failed" | "unreachable" | "malformed";

export interface CommitDiff {
  commit: string;
  parent: string | null;
  parent_count: number;
  files: FileDiff[];
  files_truncated: boolean;
}

export interface FileEntry {
  path: string;
  size: number;
  blob_id: string;
}

export interface CommitHit {
  repo_id: number;
  oid: string;
  summary: string;
  author_name: string;
  author_time: number;
}

export interface FileHit {
  repo_id: number;
  path: string;
  size: number;
}

export interface SearchResult {
  commits: CommitHit[];
  files: FileHit[];
}

export interface ScanReport {
  found: number;
  saved: number;
  failed: { root: string; error: string }[];
}

export const api = {
  indexLocation: () => invoke<string>("index_location"),
  repositoryDestination: () => invoke<string | null>("repository_destination"),
  repositoryFolders: () => invoke<RepositoryFolders>("repository_folders"),
  organizationAreas: () => invoke<OrganizationArea[]>("organization_areas"),
  setOrganizationArea: (org: string, root: string) => invoke<OrganizationArea[]>("set_organization_area", { org, root }),
  setRepositoryFolders: (repositories: string, workspace: string) =>
    invoke<RepositoryFolders>("set_repository_folders", { repositories, workspace }),
  uploadRows: (limit: number) => invoke<UploadRow[]>("upload_rows", { limit }),
  gateStatus: () => invoke<GateStatus>("gate_status"),
  gateOpenEnrollment: () => invoke<GateStatus>("gate_open_enrollment"),
  gateAbandonEnrollment: () => invoke<GateStatus>("gate_abandon_enrollment"),
  gateEnroll: (pin: string) => invoke<GateStatus>("gate_enroll", { pin }),
  gateLock: () => invoke<GateStatus>("gate_lock"),
  gateUnlock: (pin: string) => invoke<GateStatus>("gate_unlock", { pin }),
  gateEvents: (limit: number) => invoke<SecurityEvent[]>("gate_events", { limit }),
  repositories: () => invoke<RepositoryRow[]>("list_repositories"),
  /** The person's own organizations and the root each lives under, as the index keeps them. */
  organizeHomes: () => invoke<[string, string][]>("organize_homes"),
  githubRemoteRepositories: () => invoke<GitHubRemoteRow[]>("github_remote_repositories"),
  commits: (repoId: number, offset: number, limit: number) =>
    invoke<CommitInfo[]>("list_commits", { repoId, offset, limit }),
  commitDiff: (repoId: number, commit: string) => invoke<CommitDiff>("commit_diff", { repoId, commit }),
  rangeDiff: (repoId: number, base: string, commit: string) => invoke<CommitDiff>("range_diff", { repoId, base, commit }),
  files: (repoId: number) => invoke<FileEntry[]>("list_files", { repoId }),
  worktree: (repoId: number) => invoke<WorktreeDiff>("worktree_diff", { repoId }),
  lumiStatus: () => invoke<boolean>("lumi_status"),
  lumiKeySessionOnly: () => invoke<boolean>("lumi_key_session_only"),
  lumiCheckPlatform: () => invoke<PlatformReport>("lumi_check_platform"),
  lumiSaveKey: (apiKey: string) => invoke<void>("lumi_save_key", { apiKey }),
  lumiConfigureKey: (key: string) => invoke<LumiSetupResult>("lumi_configure_key", { key }),
  effort: (repoId: number) => invoke<Effort>("repository_effort", { repoId }),
  estimateChange: (repoId: number, change: string, flags: { externalIntegration: boolean; schemaChange: boolean; migration: boolean }) =>
    invoke<ChangeEstimate>("estimate_change", { repoId, change, ...flags }),
  knowledge: (repoId: number) => invoke<KnowledgeEntry[]>("knowledge_list", { repoId }),
  knowledgeGraph: (repoId: number) => invoke<KnowledgeGraph>("knowledge_graph", { repoId }),
  uaAiStatus: (repoId: number) => invoke<UaAiStatus>("ua_ai_status", { repoId }),
  uaAiAllow: (repoId: number, allow: boolean) => invoke<UaAiStatus>("ua_ai_allow", { repoId, allow }),
  uaDomainGenerate: (repoId: number) => invoke<string>("ua_domain_generate", { repoId }),
  uaLayersGenerate: (repoId: number) => invoke<string>("ua_layers_generate", { repoId }),
  uaTourGenerate: (repoId: number) => invoke<string>("ua_tour_generate", { repoId }),
  uaAiAllowSource: (repoId: number, allow: boolean) => invoke<UaAiStatus>("ua_ai_allow_source", { repoId, allow }),
  uaSummariesGenerate: (repoId: number) => invoke<string>("ua_summaries_generate", { repoId }),
  originalView: (repoId: number, tool: "codegraph" | "graphify", retry = false) =>
    invoke<OriginalViewStatus>("original_view", { repoId, tool, retry }),
  knowledgeSourceFile: (repoId: number, path: string) =>
    invoke<KnowledgeSourceFile>("knowledge_source_file", { repoId, path }),
  knowledgeGenerate: (repoId: number, doc: string) =>
    invoke<KnowledgeDoc>("knowledge_generate", { repoId, doc, utcOffsetMinutes: -new Date().getTimezoneOffset() }),
  insights: (repoId: number) => invoke<Insights>("repository_insights", { repoId, utcOffsetMinutes: -new Date().getTimezoneOffset() }),
  lumiAsk: (repoId: number | null, turns: LumiTurn[], image: LumiImage | null = null, currentView = "Inicio") =>
    invoke<LumiAnswer>("lumi_ask", { repoId, turns, utcOffsetMinutes: -new Date().getTimezoneOffset(), image, currentView }),
  lumiCaptureScreen: () => invoke<LumiImage>("lumi_capture_screen"),
  lumiReadImage: (path: string) => invoke<LumiImage>("lumi_read_image", { path }),
  lumiTranscribe: (mimeType: string, data: string) => invoke<string>("lumi_transcribe", { audio: { mime_type: mimeType, data } }),
  lumiArtifactCreate: (artifact: LumiArtifactCreate) => invoke<LumiArtifact>("lumi_artifact_create", { artifact }),
  lumiArtifactRead: (id: string) => invoke<LumiArtifact>("lumi_artifact_read", { id }),
  lumiArtifactUpdate: (id: string, expectedRevision: number, author: string, content: string, auditJson: string) =>
    invoke<LumiArtifact>("lumi_artifact_update", { id, expectedRevision, author, content, auditJson }),
  lumiArtifactPatch: (id: string, expectedRevision: number, author: string, startByte: number, deleteBytes: number, insert: string) =>
    invoke<LumiArtifact>("lumi_artifact_patch", { id, expectedRevision, author, startByte, deleteBytes, insert }),
  lumiArtifactCompare: (id: string, leftRevision: number, rightRevision: number) =>
    invoke<[LumiArtifactRevision, LumiArtifactRevision]>("lumi_artifact_compare", { id, leftRevision, rightRevision }),
  lumiArtifactRestore: (id: string, expectedRevision: number, restoreRevision: number, author: string) =>
    invoke<LumiArtifact>("lumi_artifact_restore", { id, expectedRevision, restoreRevision, author }),
  lumiArtifactValidate: (id: string) => invoke<{ artifact_id: string; revision: number; valid: boolean; reason: string | null }>("lumi_artifact_validate", { id }),
  lumiArtifactExport: (id: string) => invoke<string | null>("lumi_artifact_export", { id }),
  search: (query: string) => invoke<SearchResult>("search", { query }),
  scanFolder: (path: string, depth?: number) => invoke<ScanReport>("scan_folder", { path, depth }),
  duplicatesReport: () => invoke<DuplicatesReport>("duplicates_report"),
  organizePlan: (dest: string) => invoke<ShownPlan>("organize_plan", { dest }),
  // `fingerprint` is the shown plan's: the backend writes nothing when the plan it computes now has another.
  organizeApply: (dest: string, fingerprint: string) => invoke<ApplyOutcome>("organize_apply", { dest, fingerprint }),
  organizeProgress: () => invoke<OrganizeProgress>("organize_progress"),
  activity: () => invoke<Activity[]>("activity"),
  rescan: (repoIds: number[]) => invoke<ScanReport>("rescan_repositories", { repoIds }),
  removeRepository: (repoId: number) => invoke<boolean>("remove_repository", { repoId }),
};

/** Tauri rejects with the command's error string; anything else is unexpected. */
export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}
