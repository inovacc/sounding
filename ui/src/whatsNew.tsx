// What's new after an update: the notes of every version installed since the last one this
// person saw, shown once in the main window (operator, 2026-12-03: "como prumo hace un modal con
// los cambios cuando actualiza en vez de colocarlo en el splash screen"). The notes are the
// repository's release-notes/vX.Y.Z.md, bundled into the UI at build time.

const FILES = import.meta.glob("../../release-notes/v*.md", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const KEY = "sounding.whatsNew.lastSeenVersion";

export type ReleaseNote = { version: string; text: string };

function parts(version: string): number[] {
  return version.split(".").map((part) => Number.parseInt(part, 10) || 0);
}

export function compareVersions(a: string, b: string): number {
  const left = parts(a);
  const right = parts(b);
  for (let i = 0; i < Math.max(left.length, right.length); i += 1) {
    const diff = (left[i] ?? 0) - (right[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

export function bundledNotes(): ReleaseNote[] {
  return Object.entries(FILES)
    .map(([path, text]) => ({ version: path.replace(/^.*\/v/, "").replace(/\.md$/, ""), text }))
    .sort((a, b) => compareVersions(b.version, a.version));
}

/** Newest first: every bundled version above `after` (none: no lower bound) and up to `upTo`. */
export function notesBetween(notes: ReleaseNote[], after: string | null, upTo: string): ReleaseNote[] {
  return notes.filter((note) =>
    compareVersions(note.version, upTo) <= 0 && (after === null || compareVersions(note.version, after) > 0));
}

export function readLastSeen(): string | null {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}

export function writeLastSeen(version: string): void {
  try {
    localStorage.setItem(KEY, version);
  } catch {
    // The next launch asks again; nothing else depends on it.
  }
}

function inline(text: string): React.ReactNode[] {
  return text.split(/(`[^`]+`)/).map((piece, index) =>
    piece.startsWith("`") && piece.endsWith("`") && piece.length > 1
      ? <code key={index}>{piece.slice(1, -1)}</code>
      : piece);
}

/** The release notes' small Markdown: headings, bullet lists, paragraphs and `code`. */
export function NotesText({ text }: { text: string }) {
  const out: React.ReactNode[] = [];
  let items: string[] = [];
  const flush = () => {
    if (items.length) out.push(<ul key={`ul${out.length}`}>{items.map((item, i) => <li key={i}>{inline(item)}</li>)}</ul>);
    items = [];
  };
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (/^[-*] /.test(line)) {
      items.push(line.slice(2));
      continue;
    }
    flush();
    if (!line) continue;
    if (line.startsWith("## ")) out.push(<h4 key={out.length} className="t-label">{inline(line.slice(3))}</h4>);
    else if (line.startsWith("# ")) out.push(<h3 key={out.length} className="t-title">{inline(line.slice(2))}</h3>);
    else out.push(<p key={out.length}>{inline(line)}</p>);
  }
  flush();
  return <>{out}</>;
}
