// The Organizar progress bar under the top bar, on every screen. It shows any apply running on this index, whoever
// started it (this window, Lumi or the command line), from the rows the apply itself records in the index. Operator,
// 2026-11-13: the window opened with no sign at all that anything was being done.
import { useEffect, useState } from "react";
import { api, type Activity, type OrganizeProgress as Progress, type OrganizeRun } from "./api";

const POLL_MS = 2000;

const STEP: Record<string, string> = {
  init: "creando",
  objects: "copiando objetos",
  refs: "escribiendo ramas",
  head: "fijando HEAD",
  snapshot: "leyendo archivos",
  checkout: "escribiendo archivos",
  mirror: "copiando ramas",
  complete: "verificando",
};

function stepText(step: string | null): string {
  if (!step) return "empezando proyecto";
  return STEP[step] ?? step;
}

function since(at: string): string {
  const secs = Math.max(0, Math.round((Date.now() - Date.parse(at)) / 1000));
  return secs < 60 ? `hace ${secs} s` : `hace ${Math.round(secs / 60)} min`;
}

function RunLine({ run }: { run: OrganizeRun }) {
  const pct = run.total > 0 ? Math.floor((run.done * 100) / run.total) : 100;
  return (
    <li className={`organize-run organize-run-${run.state}`}>
      <span className="organize-run-part">Parte {run.part}</span>
      <span className="organize-run-count">
        {run.done}/{run.total} · {pct} %{run.failed > 0 ? ` · ${run.failed} fallidos` : ""}
      </span>
      <span className="organize-run-where" title={run.project ?? ""}>
        {run.state === "running" && <>{stepText(run.step)}: {run.project ?? "…"}</>}
        {run.state === "stopped" && <>detenida, sin señal desde {since(run.updated_at)}</>}
        {run.state === "finished" && <>terminada</>}
      </span>
    </li>
  );
}

function elapsed(started: number): string {
  const secs = Math.max(0, Math.round(Date.now() / 1000 - started));
  return secs < 60 ? `${secs} s` : `${Math.floor(secs / 60)} min`;
}

/** Operator, 2026-11-13: every task the window runs (an index walk, a Lumi turn for a session, an Organizar plan) is
 * listed while it works, and when nothing runs the line says so. */
function ActivityLines({ items }: { items: Activity[] }) {
  if (items.length === 0) {
    return <div className="activity-line activity-idle t-body-sm muted" role="status">Nada en ejecución</div>;
  }
  return (
    <div className="activity-lines t-body-sm" role="status" aria-live="polite">
      {items.map((a) => {
        const pct = a.total > 0 ? Math.floor((a.done * 100) / a.total) : null;
        return (
          <div key={a.id} className={`activity-line${a.failed ? " activity-failed" : " is-running"}`} title={a.current ?? ""}>
            {!a.failed && <span className="organize-progress-pulse" aria-hidden="true" />}
            <span className="activity-label">{a.label}</span>
            {!a.failed && (
              <span className="activity-count muted">
                {a.total > 0 ? `${a.done} de ${a.total} · ${pct} %` : "trabajando"} · {elapsed(a.started)}
              </span>
            )}
            {a.current && !a.failed && <span className="activity-current muted">{a.current}</span>}
            {!a.failed && a.total > 0 && (
              <span className="activity-bar" aria-hidden="true"><span className="organize-progress-fill" style={{ width: `${Math.max(1, pct ?? 0)}%` }} /></span>
            )}
          </div>
        );
      })}
    </div>
  );
}

export function OrganizeProgress() {
  const [activity, setActivity] = useState<Activity[]>([]);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let alive = true;
    const read = () => {
      api.activity().then((a) => alive && setActivity(a), () => undefined);
      return api
        .organizeProgress()
        .then((p) => {
          if (!alive) return;
          setProgress(p);
          setError(null);
        })
        .catch((e) => alive && setError(String(e)));
    };
    void read();
    const timer = window.setInterval(read, POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

  const lines = <ActivityLines items={activity} />;
  if (error) return <>{lines}<div className="organize-progress organize-progress-error t-body-sm">Organizar: no se pudo leer el avance ({error})</div></>;
  if (!progress || progress.runs.length === 0) return lines;

  const running = progress.running > 0;
  const stopped = progress.runs.filter((r) => r.state === "stopped").length;
  const shown = progress.runs.filter((r) => running ? r.state !== "finished" : true);
  const dest = progress.runs[0]?.dest ?? "";
  const headline = running
    ? `Organizar en ${dest}: ${progress.percent} % · ${progress.done} de ${progress.total} proyectos · ${progress.running} parte(s) trabajando${progress.failed > 0 ? ` · ${progress.failed} fallidos` : ""}`
    : stopped > 0
      ? `Organizar en ${dest}: ${stopped} parte(s) detenidas sin terminar`
      : `Organizar en ${dest}: terminado`;

  return (
    <>
    {activity.length > 0 && lines}
    <div className={`organize-progress t-body-sm${running ? " is-running" : ""}`} role="status" aria-live="polite">
      <button className="organize-progress-head" type="button" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
        {running && <span className="organize-progress-pulse" aria-hidden="true" />}
        <span className="organize-progress-text">{headline}</span>
        <span className="organize-progress-toggle">{open ? "ocultar partes" : "ver partes"}</span>
      </button>
      {running && (
        <div className="organize-progress-bar" aria-hidden="true">
          <div className="organize-progress-fill" style={{ width: `${Math.max(1, progress.percent)}%` }} />
        </div>
      )}
      {open && (
        <ul className="organize-runs">
          {shown.map((r) => (
            <RunLine key={`${r.part}-${r.started_at}`} run={r} />
          ))}
        </ul>
      )}
    </div>
    </>
  );
}
