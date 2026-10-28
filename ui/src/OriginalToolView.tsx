// The original CodeGraph and Graphify interfaces, unchanged, inside the Conocimiento tab, for the selected repository
// only. The backend (crates/app/src/original_views.rs) runs each tool from its vendored source over a copy of that
// repository's HEAD and serves it through one loopback gateway that answers for the selected repository alone; this
// view asks for it, waits while it is prepared, and frames it.
import { useEffect, useState } from "react";
import { api, errorText, type OriginalViewStatus } from "./api";

const TITLES = { codegraph: "CodeGraph", graphify: "Graphify" } as const;
const POLL_MS = 2_000;

export function OriginalToolView({ repoId, tool }: { repoId: number; tool: keyof typeof TITLES }) {
  const title = TITLES[tool];
  const [status, setStatus] = useState<OriginalViewStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    // A new repository or tool never shows the previous frame, not even for a moment.
    setStatus(null);
    setError(null);
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ask = (retry: boolean) => {
      api.originalView(repoId, tool, retry).then(
        (next) => {
          if (!live) return;
          setStatus(next);
          if (next.state === "preparing") timer = setTimeout(() => ask(false), POLL_MS);
        },
        (reason) => live && setError(errorText(reason)),
      );
    };
    ask(attempt > 0);
    return () => {
      live = false;
      if (timer) clearTimeout(timer);
    };
  }, [repoId, tool, attempt]);

  const failed = error ?? (status?.state === "failed" ? status.step : null);
  return (
    <div className="original-tool">
      <div className="original-tool-bar t-body-sm muted">
        <span>
          {title} original{status?.url ? ` · ${status.url}` : ""}
        </span>
        {status?.state === "ready" && (
          <button type="button" className="t-button" onClick={() => setAttempt((n) => n + 1)}>
            Recargar
          </button>
        )}
      </div>
      {status?.state === "ready" && status.url ? (
        <iframe key={`${repoId}-${tool}-${attempt}`} title={title} src={status.url} className="original-tool-frame" />
      ) : failed ? (
        <div className="original-tool-message" role="alert">
          <p className="t-body">{title} no pudo preparar este repositorio.</p>
          <p className="t-body-sm muted">{failed}</p>
          <button type="button" className="btn" onClick={() => setAttempt((n) => n + 1)}>
            Reintentar
          </button>
        </div>
      ) : (
        <div className="original-tool-message" role="status">
          <p className="t-body">{status?.step || `Preparando ${title} para este repositorio…`}</p>
          <p className="t-body-sm muted">
            La primera vez {title} analiza una copia del HEAD indexado; en un repositorio grande tarda unos minutos. Después
            se abre al momento.
          </p>
        </div>
      )}
    </div>
  );
}
