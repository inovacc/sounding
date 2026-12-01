/**
 * Compact Markdown for a Lumi bubble (`spec/13` section 4, "Type and density", R-13.13): paragraphs, headings, lists,
 * code, bold, italic and tables, built as React elements so no text is ever interpreted as HTML. A link is drawn as its
 * text: an answer never navigates the panel.
 */
import { Fragment, type ReactNode } from "react";

function inline(text: string, key: string): ReactNode[] {
  const out: ReactNode[] = [];
  const re = /(`[^`]+`)|(\*\*[^*]+\*\*)|(\*[^*\s][^*]*\*)|(\[[^\]]+\]\([^)]*\))/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let i = 0;
  while ((m = re.exec(text))) {
    if (m.index > last) out.push(text.slice(last, m.index));
    const t = m[0];
    const k = `${key}-${i++}`;
    if (m[1]) out.push(<code key={k}>{t.slice(1, -1)}</code>);
    else if (m[2]) out.push(<strong key={k}>{t.slice(2, -2)}</strong>);
    else if (m[3]) out.push(<em key={k}>{t.slice(1, -1)}</em>);
    else out.push(<span key={k}>{t.slice(1, t.indexOf("]"))}</span>);
    last = m.index + t.length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

const isRow = (l: string) => /^\s*\|.*\|\s*$/.test(l);
const cells = (l: string) => l.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());

export function Markdown({ text }: { text: string }) {
  const lines = text.replace(/\r\n/g, "\n").split("\n");
  const blocks: ReactNode[] = [];
  let i = 0;
  let n = 0;
  while (i < lines.length) {
    const line = lines[i] as string;
    const key = `b${n++}`;
    if (!line.trim()) {
      i++;
    } else if (line.startsWith("```")) {
      const body: string[] = [];
      i++;
      while (i < lines.length && !(lines[i] as string).startsWith("```")) body.push(lines[i++] as string);
      i++;
      blocks.push(
        <pre key={key}>
          <code>{body.join("\n")}</code>
        </pre>,
      );
    } else if (/^#{1,6}\s/.test(line)) {
      blocks.push(<p key={key} className="lumi-md-heading">{inline(line.replace(/^#{1,6}\s+/, ""), key)}</p>);
      i++;
    } else if (isRow(line) && i + 1 < lines.length && /^\s*\|[\s:|-]+\|\s*$/.test(lines[i + 1] as string)) {
      const head = cells(line);
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && isRow(lines[i] as string)) rows.push(cells(lines[i++] as string));
      blocks.push(
        <div key={key} className="lumi-md-table">
          <table>
            <thead>
              <tr>{head.map((c, j) => <th key={j}>{inline(c, `${key}h${j}`)}</th>)}</tr>
            </thead>
            <tbody>
              {rows.map((r, j) => (
                <tr key={j}>{r.map((c, k) => <td key={k}>{inline(c, `${key}r${j}${k}`)}</td>)}</tr>
              ))}
            </tbody>
          </table>
        </div>,
      );
    } else if (/^\s*([-*]|\d+\.)\s+/.test(line)) {
      const ordered = /^\s*\d+\./.test(line);
      const items: string[] = [];
      while (i < lines.length && /^\s*([-*]|\d+\.)\s+/.test(lines[i] as string)) items.push((lines[i++] as string).replace(/^\s*([-*]|\d+\.)\s+/, ""));
      const li = items.map((t, j) => <li key={j}>{inline(t, `${key}l${j}`)}</li>);
      blocks.push(ordered ? <ol key={key}>{li}</ol> : <ul key={key}>{li}</ul>);
    } else {
      const para: string[] = [];
      while (i < lines.length && (lines[i] as string).trim() && !(lines[i] as string).startsWith("```") && !/^#{1,6}\s/.test(lines[i] as string) && !/^\s*([-*]|\d+\.)\s+/.test(lines[i] as string) && !isRow(lines[i] as string)) para.push(lines[i++] as string);
      if (!para.length) {
        para.push(line);
        i++;
      }
      blocks.push(
        <p key={key}>
          {para.map((p, j) => (
            <Fragment key={j}>
              {j > 0 && <br />}
              {inline(p, `${key}p${j}`)}
            </Fragment>
          ))}
        </p>,
      );
    }
  }
  return <div className="lumi-md">{blocks}</div>;
}
