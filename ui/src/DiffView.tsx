// Changed files and the diff of the chosen one: the "Changed file" and "Diff line"
// components of the D-coder components page (272:38, 272:59). Shared by a commit's
// detail and the working tree's uncommitted changes.
import { useState } from "react";
import type { FileDiff } from "./api";

export function DiffView({ files, truncated, emptyText }: { files: FileDiff[]; truncated: boolean; emptyText: string }) {
  const [idx, setIdx] = useState(0);
  const file = files[idx] ?? null;
  return (
    <>
      <div className="files">
        {files.map((f, i) => (
          <button key={f.path + i} type="button" className={`file-row${i === idx ? " selected" : ""}`} onClick={() => setIdx(i)} title={f.old_path ? `${f.old_path} → ${f.path}` : f.path}>
            <span className="t-code path">{f.old_path ? `${f.old_path} → ${f.path}` : f.path}</span>
            {f.binary ? (
              <span className="t-body-sm muted">binario</span>
            ) : (
              <>
                <span className="t-body-sm ok">+{f.additions}</span>
                <span className="t-body-sm err">−{f.deletions}</span>
              </>
            )}
          </button>
        ))}
        {files.length === 0 && <div className="t-body-sm muted pad">{emptyText}</div>}
        {truncated && <div className="t-body-sm muted pad">Hay más archivos de los que se muestran.</div>}
      </div>
      <div className="diff" aria-label="Diff">
        {file?.binary && <div className="t-body-sm muted pad">Archivo binario: no se muestra su contenido.</div>}
        {file?.hunks.map((h, hi) => (
          <div key={hi}>
            <div className="dl hunk t-code">
              <span className="no" />
              <span className="no" />
              <span className="sign" />
              <span className="code">{h.header}</span>
            </div>
            {h.lines.map((l, li) => (
              <div key={li} className={`dl ${l.kind} t-code`}>
                <span className="no">{l.old_no ?? ""}</span>
                <span className="no">{l.new_no ?? ""}</span>
                <span className="sign">{l.kind === "added" ? "+" : l.kind === "removed" ? "−" : ""}</span>
                <span className="code">{l.text}</span>
              </div>
            ))}
          </div>
        ))}
        {file?.truncated && <div className="t-body-sm muted pad">Diff recortado: el archivo tiene más líneas de las que se muestran.</div>}
      </div>
    </>
  );
}
