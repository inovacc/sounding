// The workbench screen of Figma frame "D-coder · Workbench · History"
// (IG1gDRsAOOHHhyanW2ObUj, node 273:2), backed by the local index and git.
import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { api, errorText, REPOSITORY_FOLDERS_SAVED, type CommitDiff, type CommitInfo, type FileEntry, type WorktreeDiff, type RepositoryRow, type GitHubRemoteRow, type ScanReport, type SearchResult, type GateStatus } from "./api";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { AgentIcon, ChevronDownIcon, ChevronLeftIcon, ChevronRightIcon, CloseIcon, HistoryIcon, MoonIcon, SearchIcon, SunIcon } from "./icons";
import { setGroupsCollapsed } from "./repoGroupState";
import { canonicalRank, splitCanonical, type CanonicalFolders, type Homes } from "./canonicalRepo";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { WindowControls } from "./WindowControls";
import { DiffView } from "./DiffView";
import { LumiChat } from "./LumiChat";
import { FindingsView, MetricsView } from "./Insights";
import { EffortView } from "./EffortView";
import { TabGuard } from "./TabGuard";
import { OrganizeView } from "./OrganizeView";
import { OrganizeProgress } from "./OrganizeProgress";
import { projectsUnder, suggestionText, type DuplicatesReport } from "./organize";
import { KnowledgeView } from "./KnowledgeView";
import { AgentSession, type AgentStep, type PairedAgent, type ScopeGrant, type SessionGrant, type StepHandlers } from "./AgentSession";
import { AgentMark, activeAgent } from "./agentMarks";
import { UpdateCenter } from "./UpdateCenter";
import { refusal } from "./PinSettings";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { LUMI_CORE_VERSION } from "panel";

// Sounding is its own product (under the InovaCC umbrella, never named as it).
// The accent stays the App collection's provisional one until it has its own mode.
const APP = { name: "Sounding", initial: "S" };
const PAGE = 200;
// The canonical folders are the two saved in Configuración and the organizations' own homes (canonicalRepo.ts). The
// homes come from the index (organize_homes), never from a list in this code (operator, 2026-11-14).
const NO_FOLDERS: CanonicalFolders = { repositories: null, workspace: null };
/** One project however many folders hold it: its origin, else its first commit. */
function projectKey(r: RepositoryRow): string | null {
  return r.origin_key ?? (r.root_commit ? `root:${r.root_commit}` : null);
}
/** Operator, 2026-11-13 ("repos repetidos en más de un lugar"): one row per project, the canonical folder first
 * (else the one with most commits), the other folders as its copies. */
function oneRowPerProject(rows: RepositoryRow[], folders: CanonicalFolders, homes: Homes): { rows: RepositoryRow[]; copies: Map<number, RepositoryRow[]> } {
  const rank = (r: RepositoryRow) => canonicalRank(r.root, folders, homes) ?? 2;
  const byKey = new Map<string, RepositoryRow[]>();
  const alone: RepositoryRow[] = [];
  for (const r of rows) {
    const k = projectKey(r);
    if (k) byKey.set(k, [...(byKey.get(k) ?? []), r]);
    else alone.push(r);
  }
  const copies = new Map<number, RepositoryRow[]>();
  const firsts: RepositoryRow[] = [...alone];
  for (const same of byKey.values()) {
    same.sort((a, b) => rank(a) - rank(b) || b.commits - a.commits || a.root.localeCompare(b.root, "es"));
    const [first, ...rest] = same;
    firsts.push(first);
    if (rest.length > 0) copies.set(first.id, rest);
  }
  return { rows: firsts, copies };
}
const FILES_SHOWN = 2000;
const THEME_KEY = "sounding.theme";
const REPO_GROUPS_KEY = "sounding.repo-groups-collapsed";
const REPO_SIDEBAR_KEY = "sounding.repo-sidebar-collapsed";
type Theme = "light" | "dark";

function readTheme(): Theme {
  try {
    const saved = localStorage.getItem(THEME_KEY);
    if (saved === "light" || saved === "dark") return saved;
  } catch {
    // Fall back to the operating system preference when storage is unavailable.
  }
  return matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

// Lumi starts collapsed; its open state is remembered per window (spec/13 R-13.6).
const LUMI_KEY = `lumi.open.${getCurrentWindow().label}`;
function readLumiOpen(): boolean {
  try {
    return localStorage.getItem(LUMI_KEY) === "1";
  } catch {
    return false;
  }
}
const TABS = ["Historial", "Cambios", "Archivos", "Conocimiento", "Hallazgos", "Métricas", "Esfuerzo"] as const;
type Tab = (typeof TABS)[number];

const short = (id: string | null | undefined) => (id ? id.slice(0, 10) : "—");
const repoName = (root: string) => root.split(/[\\/]/).filter(Boolean).pop() ?? root;
const repoParent = (root: string) => {
  const end = Math.max(root.lastIndexOf("/"), root.lastIndexOf("\\"));
  return end < 0 ? "Repositorios" : root.slice(0, end) || root.slice(0, 1);
};
const repoParentKey = (root: string) => repoParent(root).replace(/\//g, "\\").toLocaleLowerCase();
const branchName = (ref: string | null) => (ref ? ref.replace(/^refs\/heads\//, "") : "HEAD separado");

function readCollapsedGroups(): Record<string, boolean> {
  try {
    const saved = localStorage.getItem(REPO_GROUPS_KEY);
    return saved ? (JSON.parse(saved) as Record<string, boolean>) : {};
  } catch {
    return {};
  }
}

function readRepoSidebarCollapsed(): boolean {
  try {
    return localStorage.getItem(REPO_SIDEBAR_KEY) === "1";
  } catch {
    return false;
  }
}

const rtf = new Intl.RelativeTimeFormat("es", { numeric: "auto" });
function ago(seconds: number): string {
  const diff = seconds - Date.now() / 1000;
  const abs = Math.abs(diff);
  if (abs < 60) return "hace un momento";
  if (abs < 3600) return rtf.format(Math.round(diff / 60), "minute");
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), "hour");
  if (abs < 86400 * 30) return rtf.format(Math.round(diff / 86400), "day");
  if (abs < 86400 * 365) return rtf.format(Math.round(diff / (86400 * 30)), "month");
  return rtf.format(Math.round(diff / (86400 * 365)), "year");
}
const dateFmt = new Intl.DateTimeFormat("es", { dateStyle: "medium", timeStyle: "short" });
const sizeFmt = (n: number) => (n < 1024 ? `${n} B` : n < 1024 * 1024 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`);

type BadgeKind = "success" | "warning" | "neutral" | "info" | "danger";
function Badge({ kind, children }: { kind: BadgeKind; children: ReactNode }) {
  return <span className={`badge badge-${kind} t-label`}>{children}</span>;
}

function repoStatus(r: RepositoryRow): [string, BadgeKind] {
  if (!r.head) return ["Vacío", "neutral"];
  if (r.commits_truncated) return ["Parcial", "warning"];
  return ["Indexado", "success"];
}

export function App() {
  const [theme, setTheme] = useState<Theme>(readTheme);
  const [repos, setRepos] = useState<RepositoryRow[] | null>(null);
  const [homes, setHomes] = useState<Homes>(() => new Map());
  const [reposError, setReposError] = useState<string | null>(null);
  // Null until the saved folders are read: «none set» is only said of folders that were read.
  const [savedFolders, setSavedFolders] = useState<CanonicalFolders | null>(null);
  const [foldersError, setFoldersError] = useState<string | null>(null);
  const folders = savedFolders ?? NO_FOLDERS;
  /** The folder the list's texts name; null when neither is set. */
  const canonFolder = folders.repositories || folders.workspace || null;
  const [indexPath, setIndexPath] = useState("");
  const [repoId, setRepoId] = useState<number | null>(null);
  const [commits, setCommits] = useState<CommitInfo[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [commitsError, setCommitsError] = useState<string | null>(null);
  const [commitId, setCommitId] = useState<string | null>(null);
  const [diff, setDiff] = useState<CommitDiff | null>(null);
  const [diffError, setDiffError] = useState<string | null>(null);
  const [diffLoading, setDiffLoading] = useState(false);
  const [tab, setTab] = useState<Tab>("Historial");
  const [historyCollapsed, setHistoryCollapsed] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [scanTask, setScanTask] = useState<string | null>(null);
  const [scanNote, setScanNote] = useState<{ text: string; error: boolean } | null>(null);
  const [organizeOpen, setOrganizeOpen] = useState(false);
  const [organizeReport, setOrganizeReport] = useState<DuplicatesReport | null>(null);
  const [organizeError, setOrganizeError] = useState<string | null>(null);
  const [suggestion, setSuggestion] = useState<{ folder: string; count: number } | null>(null);
  const [collapsedGroups, setCollapsedGroups] = useState<Record<string, boolean>>(readCollapsedGroups);
  const [repoSidebarCollapsed, setRepoSidebarCollapsed] = useState(readRepoSidebarCollapsed);
  const [repoView, setRepoView] = useState<"repositories" | "organizations">("repositories");
  const [githubRemotes, setGithubRemotes] = useState<GitHubRemoteRow[] | null>(null);
  const [githubRemotesLoading, setGithubRemotesLoading] = useState(false);
  const [githubRemotesError, setGithubRemotesError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResult | null>(null);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [files, setFiles] = useState<FileEntry[] | null>(null);
  const [filesError, setFilesError] = useState<string | null>(null);
  const [fileFilter, setFileFilter] = useState("");
  const [worktree, setWorktree] = useState<WorktreeDiff | null>(null);
  const [worktreeError, setWorktreeError] = useState<string | null>(null);
  // A commit picked from search in another repository, selected once its page loads.
  const pendingCommit = useRef<string | null>(null);
  // Bumped after a rescan so the open repository's commits and files are read again.
  const [reloadKey, setReloadKey] = useState(0);
  const [lumiOpen, setLumiOpen] = useState(readLumiOpen);
  const [lumiConversation, setLumiConversation] = useState(0);
  // Lumi's gate state, shown as text in the panel (spec/19 R-19.11); Configuración says when it changes.
  const [gate, setGate] = useState<GateStatus | null>(null);
  useEffect(() => {
    const read = () => { api.gateStatus().then(setGate, () => setGate(null)); };
    read();
    window.addEventListener("sounding:gate", read);
    return () => window.removeEventListener("sounding:gate", read);
  }, []);
  // "Nueva conversación" and Lumi's /new command (H-081) start the same empty conversation.
  const newLumiConversation = () => { sessionStorage.setItem("sounding.lumi.conversation-id", crypto.randomUUID()); window.dispatchEvent(new Event("sounding:lumi-new")); setAgentSteps([]); setLumiConversation((n) => n + 1); };
  const [lumiPrompt, setLumiPrompt] = useState<string | null>(null);
  // Operator, 2026-11-13: the saved folders of repositories are the source of truth, so the list shows them first: one
  // entry per project under <folder>\<org>\<repo>, with the source folders it was organized from listed under it as
  // copies. A source with no entry there yet is listed apart as pending. Copies match their entry by origin, else by
  // first commit.
  const canonical = useMemo(() => {
    const { canon, others } = splitCanonical(repos ?? [], (r) => canonicalRank(r.root, folders, homes), projectKey);
    const byKey = new Map<string, RepositoryRow>();
    for (const r of canon) {
      const k = projectKey(r);
      if (k && !byKey.has(k)) byKey.set(k, r);
    }
    const copies = new Map<number, RepositoryRow[]>();
    const pending: RepositoryRow[] = [];
    for (const r of others) {
      const k = projectKey(r);
      const home = k ? byKey.get(k) : undefined;
      if (home) copies.set(home.id, [...(copies.get(home.id) ?? []), r]);
      else pending.push(r);
    }
    const orgs = new Map<string, RepositoryRow[]>();
    for (const r of canon) {
      const org = repoName(repoParent(r.root));
      orgs.set(org, [...(orgs.get(org) ?? []), r]);
    }
    const groups = [...orgs.entries()]
      .map(([org, rows]) => ({ org, repos: rows.sort((a, b) => repoName(a.root).localeCompare(repoName(b.root), "es")) }))
      .sort((a, b) => a.org.localeCompare(b.org, "es"));
    // A project with no entry in a canonical root yet still shows once, its other folders as copies.
    const loose = oneRowPerProject(pending, folders, homes);
    loose.copies.forEach((v, k) => copies.set(k, v));
    loose.rows.sort((a, b) => repoName(a.root).localeCompare(repoName(b.root), "es"));
    return { groups, copies, pending: loose.rows, count: canon.length };
  }, [repos, folders, homes]);
  const [openCopies, setOpenCopies] = useState<Record<number, boolean>>({});
  /** The "ver copias" toggle and, when open, the project's other folders. */
  const copiesOf = (r: RepositoryRow, copies: RepositoryRow[]) => {
    if (copies.length === 0) return null;
    const open = openCopies[r.id] ?? false;
    return (
      <>
        <button type="button" className="repo-copies-toggle t-body-sm muted" aria-expanded={open} onClick={() => setOpenCopies((s) => ({ ...s, [r.id]: !open }))}>
          {open ? "ocultar las otras carpetas" : `${copies.length === 1 ? "1 carpeta más" : `${copies.length} carpetas más`} con este proyecto`}
        </button>
        {open && copies.map((c) => (
          <button key={c.id} type="button" className={`repo-row repo-copy${c.id === repoId ? " selected" : ""}`} onClick={() => setRepoId(c.id)} title={c.root}>
            <span className="repo-text">
              <span className="t-body-sm name">{c.root}</span>
              <span className="t-body-sm muted">copia · {c.head ? `${branchName(c.head_ref)} · ${c.commits} commits` : "(sin commits)"}</span>
            </span>
          </button>
        ))}
      </>
    );
  };
  const repoGroups = useMemo(() => {
    const grouped = new Map<string, { parent: string; repos: RepositoryRow[] }>();
    for (const repo of repos ?? []) {
      const parent = repoParent(repo.root);
      const key = repoParentKey(repo.root);
      const group = grouped.get(key) ?? { parent, repos: [] };
      group.repos.push(repo);
      grouped.set(key, group);
    }
    return [...grouped.entries()]
      .map(([key, group]) => ({ key, ...group, repos: group.repos.sort((a, b) => repoName(a.root).localeCompare(repoName(b.root), "es")) }))
      .sort((a, b) => a.parent.localeCompare(b.parent, "es"));
  }, [repos]);
  const githubRemoteByRepo = useMemo(
    () => new Map((githubRemotes ?? []).map((remote) => [remote.repo_id, remote])),
    [githubRemotes],
  );
  const organizationGroups = useMemo(() => {
    const groups = new Map<string, { owner: string; repos: RepositoryRow[] }>();
    const withoutRemote: RepositoryRow[] = [];
    for (const repo of repos ?? []) {
      const remote = githubRemoteByRepo.get(repo.id);
      if (!remote?.owner || !remote.name) {
        withoutRemote.push(repo);
        continue;
      }
      const key = remote.owner.toLocaleLowerCase();
      const group = groups.get(key) ?? { owner: remote.owner, repos: [] };
      group.repos.push(repo);
      groups.set(key, group);
    }
    const copies = new Map<number, RepositoryRow[]>();
    const organizations = [...groups.entries()]
      .map(([key, group]) => {
        const one = oneRowPerProject(group.repos, folders, homes);
        one.copies.forEach((v, k) => copies.set(k, v));
        return { key, owner: group.owner, repos: one.rows.sort((a, b) => (githubRemoteByRepo.get(a.id)?.name ?? "").localeCompare(githubRemoteByRepo.get(b.id)?.name ?? "", "es")) };
      })
      .sort((a, b) => a.owner.localeCompare(b.owner, "es"));
    const loose = oneRowPerProject(withoutRemote, folders, homes);
    loose.copies.forEach((v, k) => copies.set(k, v));
    loose.rows.sort((a, b) => repoName(a.root).localeCompare(repoName(b.root), "es"));
    return { organizations, withoutRemote: loose.rows, copies };
  }, [repos, githubRemoteByRepo, folders, homes]);
  const allRepoGroupKeys = [
    ...canonical.groups.map((group) => `canon:${group.org}`),
    ...(canonical.pending.length > 0 ? ["canon:pending"] : []),
    ...repoGroups.map((group) => group.key),
    ...organizationGroups.organizations.map((group) => `github:${group.key}`),
    ...(organizationGroups.withoutRemote.length > 0 ? ["github:without-remote"] : []),
  ];
  const collapseAllRepoGroups = (collapsed: boolean) =>
    setCollapsedGroups((current) => setGroupsCollapsed(current, allRepoGroupKeys, collapsed));
  // An external agent's session (MCP through Lumi): its steps, and whether the window follows its reads.
  const [agentSteps, setAgentSteps] = useState<AgentStep[]>([]);
  const busyAgent = activeAgent(agentSteps);
  const [follow, setFollow] = useState(true);
  const [peers, setPeers] = useState<PairedAgent[]>([]);
  const loadPeers = () => void invoke<PairedAgent[]>("agent_peers").then(setPeers, () => setPeers([]));
  // Coding-assistant sessions the person lets act through Lumi (Lumi spec 14 section 4.13).
  const [grants, setGrants] = useState<SessionGrant[]>([]);
  const loadGrants = () => void invoke<SessionGrant[]>("session_grants").then(setGrants, () => setGrants([]));
  // The paired agents' scope grants (Lumi spec 14 section 4.3).
  const [scopes, setScopes] = useState<ScopeGrant[]>([]);
  const loadScopes = () => void invoke<ScopeGrant[]>("scope_grants").then(setScopes, () => setScopes([]));
  // The cards the conversation carries (a held message's grant, a scope request): host surfaces, same gates as ever.
  const stepHandlers: StepHandlers = {
    onScope: (request, choice, days, onlyRepository, pin) =>
      invoke("scope_decide", { request, choice, days, onlyRepository, pin }).then(
        () => {
          loadScopes();
          return null;
        },
        (e: unknown) => {
          window.dispatchEvent(new Event("sounding:gate"));
          return refusal(e);
        },
      ),
    onGrant: (session, hours, pin) =>
      invoke("session_grant", { session, hours, pin }).then(
        () => {
          loadGrants();
          return null;
        },
        (e: unknown) => {
          loadGrants();
          window.dispatchEvent(new Event("sounding:gate"));
          return refusal(e);
        },
      ),
    onIgnore: (message) => void invoke("session_ignore", { message }),
  };
  const followRef = useRef(follow);
  followRef.current = follow;
  useEffect(() => {
    void invoke("main_ready");
    void invoke("agent_clock", { utcOffsetMinutes: -new Date().getTimezoneOffset() });
    loadPeers();
    loadGrants();
    loadScopes();
    let unlisten: (() => void) | undefined;
    let live = true;
    listen<AgentStep>("lumi-agent", (e) => {
      const s = e.payload;
      if (s.kind === "pair" || s.kind === "scope_request") s.until = Date.now() + (s.seconds ?? 600) * 1000;
      setAgentSteps((all) => [...all, s].slice(-200));
      if (s.kind === "paired" || s.kind === "resumed") loadPeers();
      if (s.kind === "session_granted") loadGrants();
      if (s.kind === "scope_answered" || s.kind === "result") loadScopes();
      if (s.kind === "pair" || s.kind === "call" || s.kind === "session_message" || s.kind === "scope_request") setLumiOpen(true);
      if (s.kind === "call" && s.follow && followRef.current) {
        setRepoId(s.follow.repo_id);
        setTab(s.follow.tab as Tab);
      }
    }).then((u) => (live ? (unlisten = u) : u()));
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);
  useEffect(() => {
    try {
      localStorage.setItem(LUMI_KEY, lumiOpen ? "1" : "0");
    } catch {
      // Storage unavailable: the state lasts for this session only.
    }
  }, [lumiOpen]);
  useEffect(() => {
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      // The theme still applies for this session.
    }
  }, [theme]);
  useEffect(() => {
    try {
      localStorage.setItem(REPO_GROUPS_KEY, JSON.stringify(collapsedGroups));
    } catch {
      // The collapsed state lasts for this session when storage is unavailable.
    }
  }, [collapsedGroups]);
  useEffect(() => {
    try {
      localStorage.setItem(REPO_SIDEBAR_KEY, repoSidebarCollapsed ? "1" : "0");
    } catch {
      // The collapsed state lasts for this session when storage is unavailable.
    }
  }, [repoSidebarCollapsed]);
  useEffect(() => {
    if (repoView !== "organizations" || !repos) return;
    let live = true;
    setGithubRemotesLoading(true);
    setGithubRemotesError(null);
    api.githubRemoteRepositories().then(
      (rows) => live && setGithubRemotes(rows),
      (error) => live && setGithubRemotesError(errorText(error)),
    ).finally(() => live && setGithubRemotesLoading(false));
    return () => {
      live = false;
    };
  }, [repoView, repos]);

  // For listeners set up once, which must call the latest loadRepos.
  const loadReposRef = useRef<(() => Promise<unknown>) | null>(null);
  const loadRepos = useCallback(() => {
    // the own organizations are read with the list, so a home set by Lumi shows on the next refresh
    void api.organizeHomes().then(
      (rows) => setHomes(new Map(rows.map(([org, root]) => [org.toLowerCase(), root.toLowerCase().replace(/[\\/]+$/, "")]))),
      () => setHomes(new Map()),
    );
    // Read with the list too, so folders saved in Configuración decide the canonical copy at once.
    void api.repositoryFolders().then(
      (f) => {
        setSavedFolders(f);
        setFoldersError(null);
      },
      (e) => {
        setSavedFolders(null);
        setFoldersError(errorText(e));
      },
    );
    return api.repositories().then(
      (rows) => {
        setRepos(rows);
        setReposError(null);
        setRepoId((cur) => (cur !== null && rows.some((r) => r.id === cur) ? cur : rows.length ? rows[0].id : null));
      },
      (e) => setReposError(errorText(e)),
    );
  }, []);
  loadReposRef.current = loadRepos;

  useEffect(() => {
    api.indexLocation().then(setIndexPath, () => {});
    loadRepos();
  }, [loadRepos]);

  const describe = (r: ScanReport, what: string) => {
    const failed = r.failed.length ? ` · ${r.failed.length} con error: ${r.failed.map((f) => `${repoName(f.root)} (${f.error})`).join("; ")}` : "";
    return { text: `${what}: ${r.saved} de ${r.found} repositorios leídos${failed}.`, error: r.failed.length > 0 };
  };

  const rescan = useCallback(
    async (ids: number[]): Promise<string> => {
      setScanning(true);
      setScanTask(ids.length ? "Leyendo el repositorio seleccionado" : "Leyendo repositorios indexados");
      setScanNote({ text: ids.length ? "Actualizando el repositorio…" : "Actualizando todos los repositorios…", error: false });
      try {
        const r = await api.rescan(ids);
        await loadRepos();
        setReloadKey((k) => k + 1);
        const summary = describe(r, "Actualizado");
        setScanNote(summary);
        return summary.text;
      } catch (e) {
        const message = `No se pudo actualizar: ${errorText(e)}`;
        setScanNote({ text: message, error: true });
        return message;
      } finally {
        setScanning(false);
        setScanTask(null);
      }
    },
    [loadRepos],
  );

  const removeRepo = useCallback(
    async (id: number, root: string) => {
      try {
        await api.removeRepository(id);
        await loadRepos();
        setScanNote({ text: `${repoName(root)} se quitó del índice; la carpeta no se tocó.`, error: false });
      } catch (e) {
        setScanNote({ text: `No se pudo quitar: ${errorText(e)}`, error: true });
      }
    },
    [loadRepos],
  );

  const scanPath = useCallback(async (picked: string, depth?: number): Promise<string> => {
    setScanning(true);
    setScanTask(`Buscando repositorios en ${picked}`);
    setScanNote({ text: `Escaneando ${picked}…`, error: false });
    try {
      const r = await api.scanFolder(picked, depth);
      await loadRepos();
      const summary = r.found === 0 ? { text: `No hay repositorios git en ${picked} (hasta 3 niveles).`, error: true } : describe(r, "Indexado");
      setScanNote(summary);
      setSuggestion(null);
      if (r.found > 0) {
        // Organizar: does the folder hold projects with more than one copy? Read-only; a failure here never blocks the scan.
        const mine = ++reportReads.current;
        try {
          const report = await api.duplicatesReport();
          if (mine === reportReads.current) {
            setOrganizeReport(report);
            setOrganizeError(null);
          }
          const count = projectsUnder(report, picked).length;
          if (count > 0) setSuggestion({ folder: picked, count });
        } catch (e) {
          if (mine === reportReads.current) setOrganizeError(errorText(e));
        }
      }
      return summary.text;
    } catch (e) {
      const message = `No se pudo escanear: ${errorText(e)}`;
      setScanNote({ text: message, error: true });
      return message;
    } finally {
      setScanning(false);
      setScanTask(null);
    }
  }, [loadRepos]);

  const addFolder = useCallback(async () => {
    const picked = await openDialog({ directory: true, multiple: false, title: "Carpeta con repositorios git" });
    if (typeof picked === "string") await scanPath(picked);
  }, [scanPath]);

  const indexDestination = useCallback(async () => {
    try {
      const destination = await api.repositoryDestination();
      if (!destination) {
        const message = "No hay un destino común configurado. Define el ajuste destination y vuelve a intentarlo.";
        setScanNote({ text: message, error: true });
        return message;
      }
      return await scanPath(destination, 2);
    } catch (e) {
      const message = `No se pudo leer el destino común: ${errorText(e)}`;
      setScanNote({ text: message, error: true });
      return message;
    }
  }, [scanPath]);

  // Each read of the report takes a number; only the latest one's answer is shown.
  const reportReads = useRef(0);
  const openOrganize = useCallback(async () => {
    setOrganizeOpen(true);
    const mine = ++reportReads.current;
    try {
      const report = await api.duplicatesReport();
      if (mine !== reportReads.current) return;
      setOrganizeReport(report);
      setOrganizeError(null);
    } catch (e) {
      if (mine === reportReads.current) setOrganizeError(errorText(e));
    }
  }, []);

  // The folders saved in Configuración decide which copy is canonical: the report is read again, open or not.
  useEffect(() => {
    // The old report is dropped at once, and only the answer to the latest save is shown (Codex review of PR #34,
    // pass 24): a failed or late read never leaves a copy labelled canonical by folders that are no longer saved.
    let live = true;
    const onSaved = () => {
      const mine = ++reportReads.current;
      setOrganizeReport(null);
      // The repository list groups by the organizations' homes too: it is read again with them (Codex review of PR #34,
      // pass 45).
      void loadReposRef.current?.();
      void api.duplicatesReport().then((report) => {
        if (!live || mine !== reportReads.current) return;
        setOrganizeReport(report);
        setOrganizeError(null);
      }).catch((e) => {
        if (live && mine === reportReads.current) setOrganizeError(errorText(e));
      });
    };
    window.addEventListener(REPOSITORY_FOLDERS_SAVED, onSaved);
    return () => {
      live = false;
      window.removeEventListener(REPOSITORY_FOLDERS_SAVED, onSaved);
    };
  }, []);

  const runSearch = useCallback(() => {
    const q = query.trim();
    if (!q) {
      setResults(null);
      return;
    }
    setSearchError(null);
    api.search(q).then(setResults, (e) => setSearchError(errorText(e)));
  }, [query]);

  const showOrganizationFromLumi = useCallback((owner: string) => {
    setRepoSidebarCollapsed(false);
    setRepoView("organizations");
    const groupKey = `github:${owner.toLocaleLowerCase()}`;
    setCollapsedGroups((state) => ({ ...state, [groupKey]: false }));
  }, []);

  const runLumiCommand = useCallback(async (name: string, args: string): Promise<string> => {
    const tokens = args.trim().split(/\s+/).filter(Boolean);
    const action = tokens[0]?.toLowerCase();
    const target = tokens.slice(1).join(" ");
    if (name === "repos") {
      setResults(null); setSearchError(null); setRepoId(null); setRepoView("repositories");
      return `${repos?.length ?? 0} repositorios en el índice.`;
    }
    if (name === "repo") {
      if (action === "index" && target.toLowerCase() === "destination") {
        return await indexDestination();
      }
      if (action === "refresh" && target) {
        const row = target.toLowerCase() === "all" ? null : repos?.find((r) => repoName(r.root).toLowerCase() === target.toLowerCase());
        if (target.toLowerCase() !== "all" && !row) return `No encuentro «${target}» en el índice.`;
        return await rescan(row ? [row.id] : []);
      }
      if (["status", "history", "files", "diff"].includes(action ?? "") && target) {
        const row = repos?.find((r) => repoName(r.root).toLowerCase() === target.toLowerCase());
        if (!row) return `No encuentro «${target}» en el índice.`;
        setResults(null); setSearchError(null); setRepoId(row.id);
        setTab(action === "history" ? "Historial" : action === "files" ? "Archivos" : "Cambios");
        if (action === "diff") setScanNote({ text: `Cambios de «${target}»; selecciona un commit en Historial para abrir su diff.`, error: false });
        return `Abrí ${target} en ${action === "history" ? "Historial" : action === "files" ? "Archivos" : "Cambios"}.`;
      }
      if (action === "search" && target) {
        setSearchError(null);
        try { setResults(await api.search(target)); return `Resultados de «${target}» en el panel principal.`; }
        catch (e) { return `No se pudo buscar «${target}»: ${errorText(e)}`; }
      }
      return "Uso: /repo index destination · /repo refresh <nombre|all> · /repo status|history|files|diff <nombre> · /repo search <texto>.";
    }
    if (name === "org") {
      const organization = args.trim().replace(/^add\s+/i, "").trim();
      if (!organization) return "Uso: /org add <nombre|https://github.com/<org>>.";
      try {
        const result = await invoke<string>("add_github_organization", { organization });
        await loadRepos();
        const owner = organization.replace(/^https:\/\/github\.com\//i, "").replace(/^@/, "").replace(/\/$/, "");
        showOrganizationFromLumi(owner);
        return result;
      } catch (e) { return `No se pudo agregar la organización: ${errorText(e)}`; }
    }
    if (name === "organize") {
      if (["duplicates", "status", "plan"].includes(action ?? "")) {
        await openOrganize();
        return action === "plan" ? "Abrí Organizar; ahí puedes revisar duplicados, estado y el plan." : `Abrí Organizar: ${action === "duplicates" ? "duplicados" : "estado"}.`;
      }
      return "Uso: /organize duplicates, /organize plan o /organize status.";
    }
    if (name === "links") {
      type Link = { name: string; instance: string | null; active: boolean; paired: boolean; waiting: boolean };
      try {
        const { rows, unreadable } = await invoke<{ rows: Link[]; unreadable: number }>("lumi_links");
        const skipped = unreadable > 0 ? [`${unreadable} entrada(s) del registro no se pudieron leer.`] : [];
        if (rows.length === 0) return ["No hay otras instancias de Lumi en este equipo ni agentes vinculados.", ...skipped].join("\n");
        const line = (l: Link) => [
          l.name,
          l.active ? "activo" : "no activo",
          l.paired ? "vinculado" : l.waiting ? "pide emparejarse: el código está en el panel" : "sin vincular",
        ].join(" · ");
        return [...rows.map(line), ...skipped].join("\n");
      } catch (e) {
        return `No se pudo leer el registro de instancias: ${errorText(e)}`;
      }
    }
    if (name === "worktrees" && action) {
      try { return await invoke<string>("list_worktrees", { repo: action }); }
      catch (e) { return `No se pudieron leer los worktrees: ${errorText(e)}`; }
    }
    if (name === "worktree" && action === "create" && tokens.length === 3) {
      try { const result = await invoke<string>("create_worktree", { repo: tokens[1], name: tokens[2] }); await loadRepos(); return result; }
      catch (e) { return `No se pudo crear el worktree: ${errorText(e)}`; }
    }
    if (name === "worktree" && action === "remove" && tokens.length === 2) {
      try { return await invoke<string>("remove_worktree", { name: tokens[1] }); }
      catch (e) { return `No se pudo quitar el worktree: ${errorText(e)}`; }
    }
    return "Comando incompleto. Escribe / para ver las acciones disponibles.";
  }, [repos, indexDestination, rescan, openOrganize, loadRepos, showOrganizationFromLumi]);

  const repo = useMemo(() => repos?.find((r) => r.id === repoId) ?? null, [repos, repoId]);
  // What an agent session asks about when it names no repository.
  useEffect(() => {
    void invoke("agent_focus", { repoId });
  }, [repoId]);

  // Load the first page of commits whenever the repository changes.
  useEffect(() => {
    if (repoId === null) return;
    let live = true;
    setCommits([]);
    setCommitId(null);
    setDiff(null);
    setCommitsError(null);
    api.commits(repoId, 0, PAGE).then(
      (page) => {
        if (!live) return;
        setCommits(page);
        setHasMore(page.length === PAGE);
        const pending = pendingCommit.current;
        pendingCommit.current = null;
        if (pending) setCommitId(pending);
        else if (page.length) setCommitId(page[0].id);
      },
      (e) => live && setCommitsError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [repoId, reloadKey]);

  const loadMore = useCallback(() => {
    if (repoId === null) return;
    api.commits(repoId, commits.length, PAGE).then(
      (page) => {
        setCommits((c) => [...c, ...page]);
        setHasMore(page.length === PAGE);
      },
      (e) => setCommitsError(errorText(e)),
    );
  }, [repoId, commits.length]);

  // The diff is read from git on demand for the selected commit.
  useEffect(() => {
    if (repoId === null || commitId === null) return;
    let live = true;
    setDiffLoading(true);
    setDiffError(null);
    api.commitDiff(repoId, commitId).then(
      (d) => {
        if (!live) return;
        setDiff(d);
        setDiffLoading(false);
      },
      (e) => {
        if (!live) return;
        setDiff(null);
        setDiffError(errorText(e));
        setDiffLoading(false);
      },
    );
    return () => {
      live = false;
    };
  }, [repoId, commitId]);

  // The HEAD tree of the selected repository, read from the index when its tab opens.
  useEffect(() => {
    if (tab !== "Archivos" || repoId === null) return;
    let live = true;
    setFiles(null);
    setFilesError(null);
    api.files(repoId).then(
      (f) => live && setFiles(f),
      (e) => live && setFilesError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [tab, repoId, reloadKey]);

  // Uncommitted changes, read from the working tree each time the tab opens.
  useEffect(() => {
    if (tab !== "Cambios" || repoId === null) return;
    let live = true;
    setWorktree(null);
    setWorktreeError(null);
    api.worktree(repoId).then(
      (w) => live && setWorktree(w),
      (e) => live && setWorktreeError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [tab, repoId, reloadKey]);

  const shownFiles = useMemo(() => {
    const f = fileFilter.trim().toLowerCase();
    return (files ?? []).filter((x) => !f || x.path.toLowerCase().includes(f));
  }, [files, fileFilter]);

  const closeSearch = () => {
    setResults(null);
    setSearchError(null);
  };
  const openCommit = (rid: number, oid: string) => {
    closeSearch();
    setTab("Historial");
    if (rid === repoId) setCommitId(oid);
    else {
      pendingCommit.current = oid;
      setRepoId(rid);
    }
  };
  const openFile = (rid: number, path: string) => {
    closeSearch();
    setFileFilter(path);
    setRepoId(rid);
    setTab("Archivos");
  };
  const nameOf = (rid: number) => repoName(repos?.find((r) => r.id === rid)?.root ?? "");

  const commit = commits.find((c) => c.id === commitId) ?? null;

  const listRef = useRef<HTMLDivElement>(null);
  const onListKey = (e: KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const i = commits.findIndex((c) => c.id === commitId);
    const next = commits[Math.max(0, Math.min(commits.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
    if (next) {
      setCommitId(next.id);
      listRef.current?.querySelector(`[data-id="${next.id}"]`)?.scrollIntoView({ block: "nearest" });
    }
  };

  const counts = useMemo(() => {
    const rows = repos ?? [];
    return {
      total: rows.length,
      indexed: rows.filter((r) => r.head && !r.commits_truncated).length,
      empty: rows.filter((r) => !r.head).length,
      partial: rows.filter((r) => r.commits_truncated).length,
    };
  }, [repos]);

  return (
    <div className="window" data-theme={theme}>
      <header className="topbar" data-tauri-drag-region>
        <span className="app-mark t-title" aria-hidden="true" data-tauri-drag-region>
          {APP.initial}
        </span>
        <span className="t-title text" data-tauri-drag-region>
          {APP.name}
        </span>
        <button className="btn btn-sm t-button-sm" type="button" title={indexPath}>
          Índice local · {counts.total} repositorios
        </button>
        <form
          className="search"
          onSubmit={(e) => {
            e.preventDefault();
            runSearch();
          }}
        >
          <div className="search-input t-body">
            <SearchIcon />
            <input id="repository-search" name="repository-search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Buscar commits y archivos en el índice…" aria-label="Buscar" />
          </div>
          <button className="search-submit t-button" type="submit">
            Buscar
          </button>
        </form>
        <UpdateCenter />
        <button
          className="icon-btn theme-toggle"
          type="button"
          title={`Cambiar a modo ${theme === "dark" ? "claro" : "oscuro"}`}
          aria-label={`Cambiar a modo ${theme === "dark" ? "claro" : "oscuro"}`}
          onClick={() => setTheme((current) => (current === "dark" ? "light" : "dark"))}
        >
          {theme === "dark" ? <SunIcon /> : <MoonIcon />}
        </button>
        <WindowControls />
      </header>
      <OrganizeProgress />

      <div className="body">
        <nav className={`repos${repoSidebarCollapsed ? " collapsed" : ""}`} aria-label="Repositorios">
          <div className="nav-head">
            <div className="nav-title-row">
              {!repoSidebarCollapsed && <span className="t-label muted section-label">REPOSITORIOS · {counts.total}</span>}
              <button
                className="icon-btn repo-sidebar-toggle"
                type="button"
                aria-label={repoSidebarCollapsed ? "Expandir panel de repositorios" : "Contraer panel de repositorios"}
                aria-expanded={!repoSidebarCollapsed}
                title={repoSidebarCollapsed ? "Expandir repositorios" : "Contraer repositorios"}
                onClick={() => setRepoSidebarCollapsed((collapsed) => !collapsed)}
              >
                {repoSidebarCollapsed ? <ChevronRightIcon size={16} /> : <ChevronLeftIcon size={16} />}
              </button>
            </div>
            {!repoSidebarCollapsed && (
              <span className="nav-actions">
                {!!repos?.length && (
                  <button className="btn btn-sm btn-ghost t-button-sm" type="button" onClick={() => rescan([])} disabled={scanning} title="Vuelve a leer todos los repositorios del índice">
                    Actualizar
                  </button>
                )}
                <button className="btn btn-sm btn-ghost t-button-sm common-index-button" type="button" onClick={indexDestination} disabled={scanning} title="Lee e indexa los repositorios de la ruta configurada como destino común">
                  Indexar destino
                </button>
                <button className="btn btn-sm t-button-sm" type="button" onClick={addFolder} disabled={scanning}>
                  {scanning ? "Leyendo…" : "Añadir carpeta"}
                </button>
              </span>
            )}
          </div>
          {!repoSidebarCollapsed && <>
          <div className="repo-view-tabs" role="tablist" aria-label="Vista de repositorios">
            <button
              type="button"
              role="tab"
              aria-selected={repoView === "repositories"}
              className={`repo-view-tab${repoView === "repositories" ? " active" : ""}`}
              onClick={() => setRepoView("repositories")}
            >
              Repositorios
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={repoView === "organizations"}
              className={`repo-view-tab${repoView === "organizations" ? " active" : ""}`}
              onClick={() => setRepoView("organizations")}
            >
              Organizaciones
            </button>
          </div>
          <div className="repo-group-actions" aria-label="Grupos de repositorios">
            <button type="button" className="btn btn-sm btn-ghost t-button-sm" onClick={() => collapseAllRepoGroups(false)} disabled={allRepoGroupKeys.length === 0}>
              Expandir todos
            </button>
            <button type="button" className="btn btn-sm btn-ghost t-button-sm" onClick={() => collapseAllRepoGroups(true)} disabled={allRepoGroupKeys.length === 0}>
              Colapsar todos
            </button>
          </div>
          {scanNote && <div className={`t-body-sm ${scanNote.error ? "err" : "muted"} empty`}>{scanNote.text}</div>}
          {scanning && (
            <div className="scan-progress" role="status" aria-live="polite">
              <div className="scan-progress-heading"><span className="scan-spinner" aria-hidden="true" />Escaneo en curso</div>
              <div className="scan-progress-task">{scanTask}</div>
              <div className="scan-progress-track" aria-hidden="true"><span /></div>
              <div className="scan-progress-hint">Buscando repositorios y leyendo historial y archivos. El indicador termina al finalizar el recorrido.</div>
            </div>
          )}
          {reposError && <div className="t-body-sm err">No se pudo leer el índice: {reposError}</div>}
          {repos && repos.length === 0 && !scanning && (
            <div className="t-body-sm muted empty">El índice está vacío. Pulsa «Añadir carpeta» y elige una carpeta con repositorios git; se leen sin modificarlos.</div>
          )}
          <div className="repo-list">
            {repoView === "repositories" && foldersError && <div className="t-body-sm err">No se pudo leer las carpetas de repositorios: {foldersError}</div>}
            {repoView === "repositories" && repos && repos.length > 0 && canonical.count === 0 && savedFolders && (
              <div className="t-body-sm muted empty">
                {canonFolder
                  ? `${canonFolder} todavía no está en el índice: añádelo con «Añadir carpeta» (o pídeselo a Lumi) y la lista se ordena por él, con cada carpeta de origen debajo de su repositorio.`
                  : "No hay ninguna carpeta de repositorios fijada: fíjala en Configuración, «Carpetas de repositorios», y la lista se ordena por ella, con cada carpeta de origen debajo de su repositorio."}
              </div>
            )}
            {repoView === "repositories" && canonical.count > 0 ? (
              <>
                {canonical.groups.map((group) => {
                  const groupKey = `canon:${group.org}`;
                  const collapsed = collapsedGroups[groupKey] ?? false;
                  return (
                    <section className="repo-group" key={groupKey}>
                      <button className="repo-group-toggle" type="button" aria-expanded={!collapsed} title={repoParent(group.repos[0].root)} onClick={() => setCollapsedGroups((state) => ({ ...state, [groupKey]: !collapsed }))}>
                        <span className={`repo-group-chevron${collapsed ? " collapsed" : ""}`} aria-hidden="true"><ChevronDownIcon size={14} /></span>
                        <span className="repo-group-name">{group.org}</span>
                        <span className="repo-group-count">{group.repos.length}</span>
                      </button>
                      {!collapsed && group.repos.map((r) => {
                        const [label, kind] = repoStatus(r);
                        const copies = canonical.copies.get(r.id) ?? [];
                        return (
                          <div key={r.id}>
                            <button type="button" className={`repo-row${r.id === repoId ? " selected" : ""}`} onClick={() => setRepoId(r.id)} title={r.root}>
                              <span className="repo-text">
                                <span className="t-button name">{repoName(r.root)}</span>
                                <span className="t-body-sm muted">
                                  {r.head ? `${branchName(r.head_ref)} · ${r.commits}${r.commits_truncated ? "+" : ""} commits` : "(sin commits)"}
                                  {copies.length > 0 ? ` · ${copies.length} ${copies.length === 1 ? "copia" : "copias"}` : ""}
                                </span>
                              </span>
                              <Badge kind={kind}>{label}</Badge>
                            </button>
                            {copiesOf(r, copies)}
                          </div>
                        );
                      })}
                    </section>
                  );
                })}
                {canonical.pending.length > 0 && (() => {
                  const collapsed = collapsedGroups["canon:pending"] ?? true;
                  return (
                    <section className="repo-group" key="canon:pending">
                      <button className="repo-group-toggle" type="button" aria-expanded={!collapsed} title={canonFolder ? `Carpetas de origen sin repositorio en ${canonFolder} todavía` : "No hay ninguna carpeta de repositorios fijada: fíjala en Configuración, «Carpetas de repositorios»"} onClick={() => setCollapsedGroups((state) => ({ ...state, "canon:pending": !collapsed }))}>
                        <span className={`repo-group-chevron${collapsed ? " collapsed" : ""}`} aria-hidden="true"><ChevronDownIcon size={14} /></span>
                        <span className="repo-group-name">{canonFolder ? `Pendiente: fuera de ${canonFolder}` : "Pendiente: sin carpeta de repositorios fijada (Configuración, «Carpetas de repositorios»)"}</span>
                        <span className="repo-group-count">{canonical.pending.length}</span>
                      </button>
                      {!collapsed && canonical.pending.map((r) => (
                        <div key={r.id}>
                          <button type="button" className={`repo-row${r.id === repoId ? " selected" : ""}`} onClick={() => setRepoId(r.id)} title={r.root}>
                            <span className="repo-text">
                              <span className="t-button name">{repoName(r.root)}</span>
                              <span className="t-body-sm muted">{r.root}</span>
                            </span>
                          </button>
                          {copiesOf(r, canonical.copies.get(r.id) ?? [])}
                        </div>
                      ))}
                    </section>
                  );
                })()}
              </>
            ) : repoView === "repositories" ? repoGroups.map((group) => {
              const collapsed = collapsedGroups[group.key] ?? false;
              return (
                <section className="repo-group" key={group.key}>
                  <button
                    className="repo-group-toggle"
                    type="button"
                    aria-expanded={!collapsed}
                    title={group.parent}
                    onClick={() => setCollapsedGroups((state) => ({ ...state, [group.key]: !collapsed }))}
                  >
                    <span className={`repo-group-chevron${collapsed ? " collapsed" : ""}`} aria-hidden="true"><ChevronDownIcon size={14} /></span>
                    <span className="repo-group-name">{repoName(group.parent)}</span>
                    <span className="repo-group-count">{group.repos.length}</span>
                  </button>
                  {!collapsed && group.repos.map((r) => {
                    const [label, kind] = repoStatus(r);
                    return (
                      <button key={r.id} type="button" className={`repo-row${r.id === repoId ? " selected" : ""}`} onClick={() => setRepoId(r.id)} title={`${r.root}\nÍndice Git local: historial y HEAD. Este estado no indica embeddings semánticos.`}>
                        <span className="repo-text">
                          <span className="t-button name">{repoName(r.root)}</span>
                          <span className="t-body-sm muted">
                            {r.head ? `${branchName(r.head_ref)} · ${r.commits}${r.commits_truncated ? "+" : ""} commits` : "(sin commits)"}
                          </span>
                        </span>
                        <Badge kind={kind}>{label}</Badge>
                      </button>
                    );
                  })}
                </section>
              );
            }) : (
              <>
                {githubRemotesLoading && <div className="org-state t-body-sm muted" role="status"><span className="scan-spinner" aria-hidden="true" />Leyendo remotos GitHub locales…</div>}
                {githubRemotesError && <div className="org-state t-body-sm err">No se pudieron leer los remotos: {githubRemotesError}</div>}
                {!githubRemotesLoading && !githubRemotesError && organizationGroups.organizations.map((group) => {
                  const groupKey = `github:${group.key}`;
                  const collapsed = collapsedGroups[groupKey] ?? false;
                  return (
                    <section className="repo-group org-group" key={group.key}>
                      <button
                        className="repo-group-toggle"
                        type="button"
                        aria-expanded={!collapsed}
                        title={`Repositorios de GitHub de ${group.owner}`}
                        onClick={() => setCollapsedGroups((state) => ({ ...state, [groupKey]: !collapsed }))}
                      >
                        <span className={`repo-group-chevron${collapsed ? " collapsed" : ""}`} aria-hidden="true"><ChevronDownIcon size={14} /></span>
                        <span className="repo-group-name">{group.owner}</span>
                        <span className="repo-group-count">{group.repos.length}</span>
                      </button>
                      {!collapsed && group.repos.map((r) => {
                        const [label, kind] = repoStatus(r);
                        const remoteName = githubRemoteByRepo.get(r.id)?.name ?? repoName(r.root);
                        return (
                          <div key={r.id}>
                            <button type="button" className={`repo-row${r.id === repoId ? " selected" : ""}`} onClick={() => setRepoId(r.id)} title={`${githubRemoteByRepo.get(r.id)?.owner}/${remoteName}\n${r.root}`}>
                              <span className="repo-text">
                                <span className="t-button name">{remoteName}</span>
                                <span className="t-body-sm muted">{r.root}</span>
                              </span>
                              <Badge kind={kind}>{label}</Badge>
                            </button>
                            {copiesOf(r, organizationGroups.copies.get(r.id) ?? [])}
                          </div>
                        );
                      })}
                    </section>
                  );
                })}
                {!githubRemotesLoading && !githubRemotesError && organizationGroups.withoutRemote.length > 0 && (() => {
                  const groupKey = "github:without-remote";
                  const collapsed = collapsedGroups[groupKey] ?? false;
                  return (
                    <section className="repo-group org-group" key={groupKey}>
                      <button className="repo-group-toggle" type="button" aria-expanded={!collapsed} onClick={() => setCollapsedGroups((state) => ({ ...state, [groupKey]: !collapsed }))}>
                        <span className={`repo-group-chevron${collapsed ? " collapsed" : ""}`} aria-hidden="true">⌄</span>
                        <span className="repo-group-name">Sin remoto GitHub</span>
                        <span className="repo-group-count">{organizationGroups.withoutRemote.length}</span>
                      </button>
                      {!collapsed && organizationGroups.withoutRemote.map((r) => {
                        const [label, kind] = repoStatus(r);
                        return (
                          <div key={r.id}>
                            <button type="button" className={`repo-row${r.id === repoId ? " selected" : ""}`} onClick={() => setRepoId(r.id)} title={r.root}>
                              <span className="repo-text"><span className="t-button name">{repoName(r.root)}</span><span className="t-body-sm muted">{r.root}</span></span>
                              <Badge kind={kind}>{label}</Badge>
                            </button>
                            {copiesOf(r, organizationGroups.copies.get(r.id) ?? [])}
                          </div>
                        );
                      })}
                    </section>
                  );
                })()}
                {!githubRemotesLoading && !githubRemotesError && repos?.length === 0 && <div className="t-body-sm muted empty">Aún no hay repositorios en el índice.</div>}
              </>
            )}
          </div>
          </>}
        </nav>

        <main className="workbench">
          {organizeOpen ? (
            <OrganizeView report={organizeReport} error={organizeError} onClose={() => setOrganizeOpen(false)} />
          ) : (
            <>
              {suggestion && (
                <div className="org-suggestion" role="status">
                  <span className="t-body grow">{suggestionText(suggestion.count, suggestion.folder)}</span>
                  <button className="btn btn-sm btn-accent t-button-sm" type="button" onClick={() => void openOrganize()}>
                    Organizar
                  </button>
                  <button className="btn btn-sm btn-ghost t-button-sm" type="button" onClick={() => setSuggestion(null)}>
                    Ahora no
                  </button>
                </div>
              )}
          {repo && (
            <div className="repo-header">
              <span className="t-title text">{repoName(repo.root)}</span>
              <Badge kind="neutral">{branchName(repo.head_ref)}</Badge>
              <span className="t-body-sm muted grow">
                {repo.commits} commits · {repo.files} archivos · HEAD {short(repo.head)} · leído {ago(repo.scanned_at)}
              </span>
              <button className="btn btn-sm btn-ghost t-button-sm" type="button" onClick={() => rescan([repo.id])} disabled={scanning}>
                Actualizar
              </button>
              <button className="btn btn-sm btn-ghost t-button-sm" type="button" onClick={() => removeRepo(repo.id, repo.root)} disabled={scanning} title="Quita el repositorio del índice; la carpeta no se modifica">
                Quitar del índice
              </button>
            </div>
          )}
          <div className="tabs" role="tablist">
            {TABS.map((t) => (
              <button key={t} role="tab" aria-selected={tab === t} className={`tab t-button${tab === t ? " active" : ""}`} onClick={() => setTab(t)} type="button">
                {t}
              </button>
            ))}
          </div>

          {results || searchError ? (
            <div className="results">
              <div className="results-head">
                <span className="t-title text">Resultados para «{query.trim()}»</span>
                <button className="btn btn-sm t-button-sm" type="button" onClick={closeSearch}>
                  Cerrar búsqueda
                </button>
              </div>
              {searchError && <div className="t-body-sm err pad">{searchError}</div>}
              {results && (
                <>
                  <div className="t-label muted section-label pad">
                    COMMITS · {results.commits.length}
                    {results.commits.length === 50 ? " (los 50 más recientes)" : ""}
                  </div>
                  {results.commits.map((h) => (
                    <button key={`${h.repo_id}-${h.oid}`} type="button" className="commit-row" onClick={() => openCommit(h.repo_id, h.oid)}>
                      <span className="t-body summary">{h.summary}</span>
                      <span className="meta">
                        <span className="t-code-badge muted">{short(h.oid)}</span>
                        <span className="t-body-sm muted">
                          {nameOf(h.repo_id)} · {h.author_name} · {ago(h.author_time)}
                        </span>
                      </span>
                    </button>
                  ))}
                  <div className="t-label muted section-label pad">
                    ARCHIVOS · {results.files.length}
                    {results.files.length === 50 ? " (los 50 primeros)" : ""}
                  </div>
                  {results.files.map((h) => (
                    <button key={`${h.repo_id}-${h.path}`} type="button" className="file-row" onClick={() => openFile(h.repo_id, h.path)}>
                      <span className="t-code path">{h.path}</span>
                      <span className="t-body-sm muted">{nameOf(h.repo_id)}</span>
                    </button>
                  ))}
                  {results.commits.length + results.files.length === 0 && <div className="t-body-sm muted pad">Nada en el índice coincide.</div>}
                </>
              )}
            </div>
          ) : tab === "Archivos" ? (
            <div className="results">
              <div className="results-head">
                <div className="search-input t-body filter">
                  <span aria-hidden="true">⌕</span>
                  <input value={fileFilter} onChange={(e) => setFileFilter(e.target.value)} placeholder="Filtrar por ruta…" aria-label="Filtrar archivos" />
                </div>
                <span className="t-body-sm muted">{files ? `${shownFiles.length} de ${files.length} archivos en HEAD` : ""}</span>
              </div>
              {filesError && <div className="t-body-sm err pad">{filesError}</div>}
              {!files && !filesError && <div className="t-body-sm muted pad">Leyendo el índice…</div>}
              {shownFiles.slice(0, FILES_SHOWN).map((f) => (
                <div key={f.path} className="file-row">
                  <span className="t-code path">{f.path}</span>
                  <span className="t-body-sm muted">{sizeFmt(f.size)}</span>
                </div>
              ))}
              {shownFiles.length > FILES_SHOWN && <div className="t-body-sm muted pad">Se muestran {FILES_SHOWN}; filtra para ver el resto.</div>}
            </div>
          ) : tab === "Cambios" ? (
            <section className="detail" aria-label="Cambios sin confirmar">
              <div className="commit-header">
                <span className="t-title text">Cambios sin confirmar</span>
                <span className="t-body-sm muted">
                  {worktree
                    ? `${worktree.files.length} archivos, +${worktree.files.reduce((a, f) => a + f.additions, 0)} −${worktree.files.reduce((a, f) => a + f.deletions, 0)} frente a HEAD ${short(worktree.head)} · preparados o no, y archivos nuevos · se leen sin modificar nada`
                    : "Leyendo la carpeta de trabajo…"}
                </span>
              </div>
              {worktreeError && <div className="t-body-sm err pad">No se pudieron leer los cambios: {worktreeError}</div>}
              {worktree && (
                <DiffView key={`${repoId}-${reloadKey}`} files={worktree.files} truncated={worktree.files_truncated} emptyText="No hay cambios sin confirmar: la carpeta de trabajo coincide con HEAD." />
              )}
            </section>
          ) : tab === "Métricas" && repoId !== null ? (
            <TabGuard key={`${tab}-${repoId}-${reloadKey}`}>
              <MetricsView repoId={repoId} reloadKey={reloadKey} sizeFmt={sizeFmt} />
            </TabGuard>
          ) : tab === "Conocimiento" && repoId !== null ? (
            <TabGuard key={`${tab}-${repoId}-${reloadKey}`}>
              <KnowledgeView key={repoId} repoId={repoId} theme={theme} onAskLumi={(prompt) => { setLumiPrompt(prompt); setLumiOpen(true); }} />
            </TabGuard>
          ) : tab === "Esfuerzo" && repoId !== null ? (
            <TabGuard key={`${tab}-${repoId}-${reloadKey}`}>
              <EffortView repoId={repoId} reloadKey={reloadKey} />
            </TabGuard>
          ) : tab === "Hallazgos" && repoId !== null ? (
            <TabGuard key={`${tab}-${repoId}-${reloadKey}`}>
              <FindingsView repoId={repoId} reloadKey={reloadKey} sizeFmt={sizeFmt} />
            </TabGuard>
          ) : (
            <div className="split">
              <div className={`commit-list${historyCollapsed ? " collapsed" : ""}`} ref={listRef} tabIndex={0} onKeyDown={onListKey} aria-label="Commits">
                <div className="commit-list-head">
                  {!historyCollapsed && <span className="t-label muted">HISTORIAL · {commits.length}</span>}
                  <button
                    className="icon-btn"
                    type="button"
                    title={historyCollapsed ? "Expandir historial" : "Colapsar historial"}
                    aria-label={historyCollapsed ? "Expandir historial" : "Colapsar historial"}
                    aria-expanded={!historyCollapsed}
                    onClick={() => setHistoryCollapsed((collapsed) => !collapsed)}
                  >
                    {historyCollapsed ? <ChevronRightIcon /> : <ChevronLeftIcon />}
                  </button>
                </div>
                {!historyCollapsed && (
                  <>
                    {commitsError && <div className="t-body-sm err pad">{commitsError}</div>}
                    {repo && !repo.head && <div className="t-body-sm muted pad">Este repositorio no tiene commits.</div>}
                    {commits.map((c) => (
                      <button key={c.id} data-id={c.id} type="button" tabIndex={-1} className={`commit-row${c.id === commitId ? " selected" : ""}`} onClick={() => setCommitId(c.id)}>
                        <span className="t-body summary">{c.summary}</span>
                        <span className="meta">
                          <span className="t-code-badge muted">{short(c.id)}</span>
                          <span className="t-body-sm muted">
                            {c.author_name} · {ago(c.author_time)}
                          </span>
                        </span>
                      </button>
                    ))}
                    {hasMore && (
                      <button type="button" className="btn btn-sm t-button-sm more" onClick={loadMore}>
                        Cargar {PAGE} más
                      </button>
                    )}
                  </>
                )}
              </div>

              <section className="detail" aria-label="Detalle del commit">
                {commit && (
                  <div className="commit-header">
                    <span className="t-title text">{commit.summary}</span>
                    <span className="t-code-badge muted">
                      {short(commit.id)} · {commit.author_name} · {dateFmt.format(new Date(commit.author_time * 1000))}
                      {diff && diff.parent ? ` · padre ${short(diff.parent)}` : diff ? " · commit raíz" : ""}
                      {diff && diff.parent_count > 1 ? ` (merge de ${diff.parent_count}; diff contra el primero)` : ""}
                      {diff
                        ? ` · ${diff.files.length} archivos, +${diff.files.reduce((a, f) => a + f.additions, 0)} −${diff.files.reduce((a, f) => a + f.deletions, 0)}`
                        : ""}
                    </span>
                  </div>
                )}
                {diffLoading && <div className="t-body-sm muted pad">Leyendo cambios…</div>}
                {diffError && <div className="t-body-sm err pad">No se pudo leer el diff: {diffError}</div>}
                {diff && !diffLoading && (
                  <>
                    <DiffView key={diff.commit} files={diff.files} truncated={diff.files_truncated} emptyText="Este commit no cambia archivos." />
                  </>
                )}
              </section>
            </div>
          )}
            </>
          )}
        </main>

        {lumiOpen && (
          <aside className="lumi" aria-label="Lumi">
            <div className="lumi-header">
              <span className="accent-fg">
                <AgentIcon />
              </span>
              <span className="lumi-titles">
                <span className="t-title text">Lumi</span>
                <span className="lumi-version" title={`Versión de Lumi Core ${LUMI_CORE_VERSION}`}>
                  <span aria-hidden="true">v{LUMI_CORE_VERSION}</span>
                  <span className="lumi-version__sr">Versión de Lumi Core {LUMI_CORE_VERSION}</span>
                </span>
                <span className="t-body-sm muted">Asistente de IA</span>
              </span>
              <span className="lumi-actions">
                <button className="btn btn-sm t-button-sm" type="button" onClick={newLumiConversation}>
                  Nueva conversación
                </button>
                <button className="btn btn-sm t-button-sm" type="button" title="Lo que salió hacia la plataforma de IA, sin su contenido" onClick={() => window.dispatchEvent(new Event("sounding:lumi-uploads"))}>
                  Envíos
                </button>
                <button className="icon-btn" type="button" aria-label="Recargar historial local de Lumi" title="Recargar historial local" onClick={() => window.dispatchEvent(new Event("sounding:lumi-history"))}>
                  <HistoryIcon />
                </button>
                <button className="icon-btn" type="button" aria-label="Contraer Lumi" onClick={() => setLumiOpen(false)}>
                  <CloseIcon />
                </button>
              </span>
            </div>
            <div className="lumi-context">
              <span className="badge badge-muted t-label">
                {repo ? `Repositorio: ${repoName(repo.root)}` : "Sin repositorio"}
                {commit ? ` · Commit: ${short(commit.id)}` : ""}
              </span>
              {gate && <span className="badge badge-muted t-label" data-gate-state={gate.state} title="Estado del PIN de Lumi; se gestiona en Configuración">{gate.text}</span>}
            </div>
            {(agentSteps.length > 0 || peers.length > 0 || grants.length > 0 || scopes.length > 0) && (
              <AgentSession
                steps={agentSteps}
                peers={peers}
                grants={grants}
                scopes={scopes}
                onRevokeScope={(id) => void invoke("scope_revoke", { id }).then(loadScopes)}
                onRevoke={(session) => void invoke("session_revoke", { session }).then(loadGrants)}
                follow={follow}
                onFollow={setFollow}
                onClear={() => setAgentSteps([])}
                onForget={(tokenSha256) =>
                  void invoke("agent_forget", { tokenSha256 }).then(() => {
                    loadPeers();
                    loadScopes();
                  })
                }
              />
            )}
            <LumiChat key={lumiConversation} agentSteps={agentSteps} agentHandlers={stepHandlers} onNewConversation={newLumiConversation} onSlashCommand={runLumiCommand} repoId={repoId} currentView={tab} onSelectRepository={setRepoId} onShowOrganization={showOrganizationFromLumi} prefillPrompt={lumiPrompt} onPromptPrefilled={() => setLumiPrompt(null)} />
          </aside>
        )}

        {/* Lumi/Edge tab (149:195), Busy=false: fixed over the right edge, centred on the window (R-13.5). While an
            agent talks to Lumi or Lumi works for it, the tab carries that agent's product mark, not verified, after
            the label (Busy=peer 165:2003; operator, 2026-10-28: "muévelo al final del texto"). */}
        {!lumiOpen && (
          <button
            type="button"
            className={`lumi-tab${busyAgent ? " busy" : ""}`}
            onClick={() => setLumiOpen(true)}
            aria-label={busyAgent ? `Abrir Lumi Agent: ${busyAgent.name || "un agente"} está con Lumi` : "Abrir Lumi Agent"}
            aria-expanded={false}
          >
            <AgentIcon />
            <span className="t-label">Lumi Agent</span>
            {busyAgent && (
              <span className="lumi-tab-peer">
                <AgentMark name={busyAgent.name} session={busyAgent.session} />
              </span>
            )}
          </button>
        )}
      </div>

      <footer className="statusbar t-body-sm muted">
        <span className="grow">
          {counts.total} repositorios · {counts.indexed} indexados · {counts.empty} vacíos · {counts.partial} parciales
        </span>
        {repos && (repos.length ? <Badge kind="success">Índice cargado</Badge> : <Badge kind="neutral">Índice vacío</Badge>)}
      </footer>
    </div>
  );
}
