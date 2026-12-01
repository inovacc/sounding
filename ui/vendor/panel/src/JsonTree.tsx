import { useMemo, useState, type ReactNode } from "react";

const MAX_TREE_NODES = 5_000;
const MAX_TREE_DEPTH = 64;

export interface JsonTreeStrings {
  copyPath: (path: string) => string;
  copiedPath: (path: string) => string;
  expand: (label: string) => string;
  collapse: (label: string) => string;
  copyFailed: string;
  limit: string;
  noMatches: string;
  treeLabel: string;
  arrayKind: (count: number) => string;
  objectKind: (count: number) => string;
}

function isContainer(value: unknown): value is unknown[] | Record<string, unknown> {
  return Boolean(value && typeof value === "object" && !(value instanceof Date));
}

function entries(value: unknown[] | Record<string, unknown>): [string, unknown][] {
  return Array.isArray(value)
    ? value.slice(0, MAX_TREE_NODES).map((item, index) => [String(index), item])
    : Object.entries(value).slice(0, MAX_TREE_NODES);
}

function childPath(parent: string, key: string, array: boolean): string {
  if (array) return `${parent}[${key}]`;
  return /^[A-Za-z_$][\w$]*$/.test(key) ? `${parent}.${key}` : `${parent}[${JSON.stringify(key)}]`;
}

function displayValue(value: unknown): string {
  if (value instanceof Date) return value.toISOString();
  if (typeof value === "string") return JSON.stringify(value);
  return String(value);
}

export function JsonTree({ value, search, strings }: { value: unknown; search: string; strings: JsonTreeStrings }) {
  const [expandedPaths, setExpandedPaths] = useState<Set<string>>(() => new Set(["$"]));
  const [collapsedSearchPaths, setCollapsedSearchPaths] = useState<Set<string>>(() => new Set());
  const [copyState, setCopyState] = useState("");
  const searchResult = useMemo(() => {
    const needle = search.trim().toLocaleLowerCase();
    if (!needle) return null;
    const matched = new Set<string>();
    const expanded = new Set<string>();
    let visited = 0;
    const visit = (current: unknown, path: string, depth: number): boolean => {
      if (++visited > MAX_TREE_NODES || depth > MAX_TREE_DEPTH) return false;
      const ownMatch = path.toLocaleLowerCase().includes(needle)
        || (!isContainer(current) && displayValue(current).toLocaleLowerCase().includes(needle));
      let childMatch = false;
      if (isContainer(current) && depth < MAX_TREE_DEPTH) {
        for (const [key, child] of entries(current)) {
          const matchedChild = visit(child, childPath(path, key, Array.isArray(current)), depth + 1);
          if (matchedChild) childMatch = true;
          if (visited > MAX_TREE_NODES) break;
        }
      }
      if (childMatch) expanded.add(path);
      if (ownMatch || childMatch) matched.add(path);
      return ownMatch || childMatch;
    };
    visit(value, "$", 0);
    return { matched, expanded };
  }, [search, value]);

  async function copyPath(path: string) {
    try {
      await navigator.clipboard.writeText(path);
      setCopyState(strings.copiedPath(path));
    } catch {
      setCopyState(strings.copyFailed);
    }
  }

  function toggle(path: string) {
    if (searchResult?.expanded.has(path)) {
      setCollapsedSearchPaths((current) => {
        const next = new Set(current);
        if (next.has(path)) next.delete(path);
        else next.add(path);
        return next;
      });
      return;
    }
    setExpandedPaths((current) => {
      const next = new Set(current);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  const budget = { rendered: 0 };
  function renderNode(current: unknown, path: string, label: string, depth: number): ReactNode {
    if (budget.rendered >= MAX_TREE_NODES) return null;
    budget.rendered++;
    const container = isContainer(current);
    const childRows = container && depth < MAX_TREE_DEPTH
      ? entries(current).map(([key, child]) => ({ key, child, path: childPath(path, key, Array.isArray(current)) }))
        .filter((row) => !searchResult || searchResult.matched.has(row.path))
      : [];
    const forcedBySearch = Boolean(searchResult?.expanded.has(path));
    const expanded = forcedBySearch ? !collapsedSearchPaths.has(path) : expandedPaths.has(path);
    const kind = Array.isArray(current) ? strings.arrayKind(current.length) : container ? strings.objectKind(Object.keys(current).length) : typeof current;
    const visibleChildren: ReactNode[] = [];
    let limited = false;
    if (container && expanded) {
      for (const row of childRows) {
        if (budget.rendered >= MAX_TREE_NODES) { limited = true; break; }
        visibleChildren.push(renderNode(row.child, row.path, row.key, depth + 1));
      }
    }
    return (
      <li key={path} role="treeitem" aria-expanded={container ? expanded : undefined} className="lumi-json-tree__item">
        <div className="lumi-json-tree__row" style={{ "--lumi-json-depth": depth } as React.CSSProperties}>
          {container
            ? <button type="button" className="lumi-json-tree__toggle" aria-label={`${expanded ? strings.collapse(label) : strings.expand(label)}`} aria-expanded={expanded} onClick={() => toggle(path)}>{expanded ? "−" : "+"}</button>
            : <span className="lumi-json-tree__toggle-placeholder" aria-hidden="true" />}
          <span className="lumi-json-tree__key">{label}</span>
          <span className="lumi-json-tree__kind">{kind}</span>
          {!container && <code className="lumi-json-tree__value">{displayValue(current)}</code>}
          <button type="button" className="lumi-json-tree__path" aria-label={strings.copyPath(path)} onClick={() => void copyPath(path)}>{strings.copyPath(path)}</button>
        </div>
        {container && expanded && childRows.length > 0 && <ul role="group">{visibleChildren}{limited && <li role="none" className="lumi-json-tree__limit">{strings.limit}</li>}</ul>}
        {container && expanded && childRows.length === 0 && search && <span className="lumi-rich-sr">{strings.noMatches}</span>}
        {depth >= MAX_TREE_DEPTH && container && <p role="note" className="lumi-json-tree__limit">{strings.limit}</p>}
      </li>
    );
  }

  return (
    <div className="lumi-json-tree__wrap">
      <ul role="tree" aria-label={strings.treeLabel} className="lumi-json-tree">{renderNode(value, "$", "$", 0)}</ul>
      {copyState && <span role="status" aria-live="polite" className="lumi-json-tree__status">{copyState}</span>}
      {searchResult?.matched.size === 0 && <p role="status" className="lumi-rich-omitted">{strings.noMatches}</p>}
    </div>
  );
}
