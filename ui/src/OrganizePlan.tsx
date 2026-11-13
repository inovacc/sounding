// Organizar, plan and apply (docs/ORGANIZE.md slices 2 and 3), and Almanac as a source. The decisions are Rust's
// (`organize::plan`, `organize::apply`, `cli::almanac_repos`); this file asks for them, shows what came back and
// listens to the progress events. Applying creates repositories only under the destination and never writes a source,
// so it asks for no PIN and no confirmation.
import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, errorText } from "./api";
import {
  PLAN_ACTIONS,
  itemName,
  writesItem,
  type AlmanacAnswer,
  type ApplyOutcome,
  type ApplyStatus,
  type OrganizePlan,
  type PlanItem,
} from "./organize";

const DEFAULT_DEST = "D:\\repos";
const STATUS_KIND: Record<ApplyStatus, "success" | "neutral" | "danger" | "warning"> = {
  done: "success",
  skipped: "neutral",
  failed: "danger",
  cancelled: "warning",
};
const STATUS_WORD: Record<ApplyStatus, string> = { done: "hecho", skipped: "omitido", failed: "falló", cancelled: "cancelado" };

function plural(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

function actionKind(a: string): "danger" | "info" | "neutral" {
  if (a === "conflicto") return "danger";
  return a === "crear" || a === "añadir ramas" || a === "recuperable" ? "info" : "neutral";
}

function PlanItemRow({ item }: { item: PlanItem }) {
  return (
    <div className="org-copy">
      <div className="org-row">
        <span className="t-label muted org-role">{item.action.toUpperCase()}</span>
        <span className="t-code org-path" title={item.target ?? item.source}>
          {item.target ?? item.source}
        </span>
        <span className="t-body-sm muted">{itemName(item)}</span>
      </div>
      {item.branches.length > 0 && (
        <ul className="t-body-sm muted org-reasons">
          {item.branches.map((b) => (
            <li key={b.name}>{b.name}</li>
          ))}
        </ul>
      )}
      {item.notes.length > 0 && (
        <ul className="t-body-sm muted org-reasons">
          {item.notes.map((n) => (
            <li key={n}>{n}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** Adds to the index the repositories Almanac knows on a drive. */
export function AlmanacSource({ onIndexed }: { onIndexed: () => void }) {
  const [drive, setDrive] = useState("F");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [answer, setAnswer] = useState<AlmanacAnswer | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    let unlisten: (() => void) | undefined;
    listen<{ done: number; total: number }>("organize-almanac", (e) => setProgress(e.payload)).then((u) => (live ? (unlisten = u) : u()));
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

  const run = useCallback(async () => {
    setBusy(true);
    setError(null);
    setAnswer(null);
    setProgress(null);
    try {
      const a = await api.almanacAdd(drive);
      if (a.error) setError(a.error);
      else {
        setAnswer(a);
        onIndexed();
      }
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }, [drive, onIndexed]);

  return (
    <>
      <div className="t-label muted section-label pad">FUENTE · ALMANAC</div>
      <div className="org-form">
        <input
          className="lumi-setup-input org-field t-body-sm"
          aria-label="Unidad de Almanac"
          value={drive}
          onChange={(e) => setDrive(e.target.value)}
          placeholder="Unidad, por ejemplo F"
          disabled={busy}
        />
        <button className="btn btn-sm t-button-sm" type="button" onClick={run} disabled={busy || drive.trim() === ""}>
          {busy ? "Añadiendo…" : "Añadir desde Almanac"}
        </button>
        <span className="t-body-sm muted">Indexa los repositorios que Almanac conoce en esa unidad; los que ya están en el índice se saltan.</span>
      </div>
      {busy && progress && (
        <div className="t-body-sm muted pad">
          {progress.done} de {progress.total} repositorios…
        </div>
      )}
      {error && <div className="t-body-sm err pad">{error}</div>}
      {answer && (
        <div className="t-body-sm muted pad">
          {plural(answer.found ?? 0, "repositorio encontrado", "repositorios encontrados")} · {answer.indexed ?? 0} indexados ·{" "}
          {answer.unreadable_recorded ?? 0} sin poder leer (registrados) · {answer.failed ?? 0} fallidos · {answer.already_in_index ?? 0} ya estaban.
        </div>
      )}
    </>
  );
}

/** The destination plan and the button that writes it. */
export function PlanSection() {
  const [dest, setDest] = useState(DEFAULT_DEST);
  const [plan, setPlan] = useState<OrganizePlan | null>(null);
  const [planning, setPlanning] = useState(false);
  const [applying, setApplying] = useState(false);
  const [progress, setProgress] = useState<{ n: number; total: number; key: string; step: string | null } | null>(null);
  const [outcome, setOutcome] = useState<ApplyOutcome | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    let unlisten: (() => void) | undefined;
    listen<{ kind: string; key: string; n?: number; total?: number; step?: string }>("organize-apply", (e) => {
      const p = e.payload;
      setProgress((prev) =>
        p.kind === "project"
          ? { n: p.n ?? 0, total: p.total ?? 0, key: p.key, step: null }
          : { n: prev?.n ?? 0, total: prev?.total ?? 0, key: p.key, step: p.step ?? null },
      );
    }).then((u) => (live ? (unlisten = u) : u()));
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

  const compute = useCallback(async () => {
    setPlanning(true);
    setError(null);
    try {
      setPlan(await api.organizePlan(dest));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setPlanning(false);
    }
  }, [dest]);

  const apply = useCallback(async () => {
    setApplying(true);
    setError(null);
    setOutcome(null);
    setProgress(null);
    try {
      setOutcome(await api.organizeApply(dest));
      setPlan(await api.organizePlan(dest));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setApplying(false);
      setProgress(null);
    }
  }, [dest]);

  const writes = plan ? plan.items.filter(writesItem) : [];
  const conflicts = plan ? plan.items.filter((i) => i.action === "conflicto") : [];
  const count = (status: ApplyStatus) => (outcome ? outcome.projects.filter((p) => p.status === status).length : 0);
  const sum = (f: (p: ApplyOutcome["projects"][number]) => number) => (outcome ? outcome.projects.reduce((a, p) => a + f(p), 0) : 0);
  const problems = outcome ? outcome.projects.filter((p) => p.error || p.conflicts.length > 0) : [];
  const idle = !planning && !applying;

  return (
    <>
      <div className="t-label muted section-label pad">PLAN</div>
      <div className="org-form">
        <input
          className="lumi-setup-input org-field t-body-sm"
          aria-label="Carpeta destino"
          value={dest}
          onChange={(e) => setDest(e.target.value)}
          placeholder="Carpeta destino"
          disabled={!idle}
        />
        <button className="btn btn-sm t-button-sm" type="button" onClick={compute} disabled={!idle || dest.trim() === ""}>
          {planning ? "Calculando…" : "Calcular plan"}
        </button>
        <button className="btn btn-sm t-button-sm" type="button" onClick={apply} disabled={!idle || dest.trim() === ""}>
          {applying ? "Aplicando…" : "Aplicar"}
        </button>
        <span className="t-body-sm muted">Aplicar solo crea bajo el destino: no sobrescribe nada y nunca escribe en las copias de origen.</span>
      </div>
      {error && <div className="t-body-sm err pad">{error}</div>}
      {applying && (
        <div className="t-body-sm muted pad" role="status">
          {progress ? `Proyecto ${progress.n} de ${progress.total}: ${progress.key}${progress.step ? ` · ${progress.step}` : ""}` : "Empezando…"}
        </div>
      )}
      {outcome && (
        <section className="org-project" aria-label="Resultado de aplicar">
          <div className="org-project-head">
            <span className="t-title text">Resultado</span>
            <span className="t-body-sm muted">{outcome.cancelled ? "se detuvo antes de terminar" : outcome.dest}</span>
          </div>
          <div className="org-counts">
            {(["done", "skipped", "failed"] as ApplyStatus[]).map((s) => (
              <span key={s} className={`badge badge-${STATUS_KIND[s]} t-label`}>
                {STATUS_WORD[s]} · {count(s)}
              </span>
            ))}
            <span className="t-body-sm muted">
              refs: {sum((p) => p.refs_written)} creadas · {sum((p) => p.refs_present)} ya estaban · {sum((p) => p.refs_verified)} verificadas
            </span>
          </div>
          {problems.map((p) => (
            <div key={p.key} className="t-body-sm err">
              {p.key}: {p.error ?? p.conflicts.join("; ")}
            </div>
          ))}
        </section>
      )}
      {plan?.refused && <div className="t-body-sm err pad">Destino rechazado: {plan.refused}</div>}
      {plan && !plan.refused && (
        <>
          <div className="org-counts org-counts-pad">
            {PLAN_ACTIONS.map((a) => (
              <span key={a} className={`badge badge-${actionKind(a)} t-label`}>
                {a} · {plan.by_action[a] ?? 0}
              </span>
            ))}
          </div>
          <div className="t-label muted section-label pad">SE ESCRIBIRÍA · {writes.length}</div>
          {writes.length === 0 && <div className="t-body-sm muted pad">Nada que escribir: el destino ya tiene todo lo que el plan puede traer.</div>}
          {writes.map((i) => (
            <PlanItemRow key={i.key} item={i} />
          ))}
          <div className="t-label muted section-label pad">CONFLICTOS · {conflicts.length}</div>
          {conflicts.length === 0 && <div className="t-body-sm muted pad">Ningún conflicto.</div>}
          {conflicts.map((i) => (
            <div key={i.key} className="org-copy">
              <div className="org-row">
                <span className="t-label muted org-role">CONFLICTO</span>
                <span className="t-code org-path" title={i.source}>
                  {i.target ?? i.source}
                </span>
              </div>
              <div className="t-body-sm err org-reasons">{i.reason}</div>
            </div>
          ))}
        </>
      )}
    </>
  );
}
