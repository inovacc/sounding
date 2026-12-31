// Organizar, plan and apply (docs/ORGANIZE.md slices 2 and 3). The decisions are Rust's
// (`organize::plan`, `organize::apply`); this file asks for them, shows what came back and
// listens to the progress events. Applying creates repositories only under the destination and never writes a source,
// so it asks for no PIN and no confirmation.
import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, errorText, folderSaveState, PLAN_CHANGED, REPOSITORY_FOLDERS_SAVED, REPOSITORY_FOLDERS_SAVING, type RepositoryFolders, type ShownPlan } from "./api";
import {
  PLAN_ACTIONS,
  itemName,
  writesItem,
  type ApplyOutcome,
  type ApplyStatus,
  type PlanItem,
} from "./organize";

const STATUS_KIND: Record<ApplyStatus, "success" | "neutral" | "danger" | "warning"> = {
  done: "success",
  skipped: "neutral",
  failed: "danger",
  cancelled: "warning",
};
const STATUS_WORD: Record<ApplyStatus, string> = { done: "hecho", skipped: "omitido", failed: "falló", cancelled: "cancelado" };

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

/** The destination plan and the button that writes it. The destination starts as the folder of every repository saved
 *  in Configuración. */
export function PlanSection() {
  const [dest, setDest] = useState("");
  // The destination as of now, for answers that arrive later: a plan or an outcome is shown only for the destination
  // it was asked for, and the first read of the saved folder only when no save came first (Codex review of PR #34).
  const destNow = useRef("");
  destNow.current = dest;
  const saves = useRef(0);
  const applyingTo = useRef<string | null>(null);
  useEffect(() => {
    const before = saves.current;
    void api.repositoryFolders().then((f) => {
      if (saves.current === before) setDest((d) => d || f.repositories || "");
    }).catch(() => {});
    // A folder saved in Configuración while Organizar is open replaces the destination here too, so Aplicar never
    // sends the previous one.
    const onSaved = (event: Event) => {
      // `null`: something was saved whose folders could not be read back; the destination stays, the plan goes.
      const saved = (event as CustomEvent<RepositoryFolders | null>).detail;
      saves.current += 1;
      if (saved) {
        destNow.current = saved.repositories ?? "";
        setDest(saved.repositories ?? "");
      } else if (!destNow.current) {
        // No destination yet (its first read may just have been discarded): read the saved one again, unless another
        // save comes first (Codex review of PR #34, pass 44).
        const after = saves.current;
        void api.repositoryFolders().then((f) => {
          if (saves.current !== after || destNow.current) return;
          destNow.current = f.repositories ?? "";
          setDest(f.repositories ?? "");
        }).catch(() => {});
      }
      setPlan(null);
      // A running apply keeps its progress, and shows its outcome when it ends.
      if (applyingTo.current === null) {
        setOutcome(null);
        setProgress(null);
        setError(null);
      }
    };
    window.addEventListener(REPOSITORY_FOLDERS_SAVED, onSaved);
    return () => window.removeEventListener(REPOSITORY_FOLDERS_SAVED, onSaved);
  }, []);
  const [plan, setPlan] = useState<ShownPlan | null>(null);
  // The destination the shown plan was computed for: Aplicar needs the plan of the destination it writes to.
  const [planDest, setPlanDest] = useState<string | null>(null);
  // Configuración is saving folders or an area: no plan is computed or applied until it ends (Codex review of PR #34,
  // pass 38).
  const [folderSave, setFolderSave] = useState(() => folderSaveState.active);
  useEffect(() => {
    const onSaving = (event: Event) => setFolderSave(Boolean((event as CustomEvent<boolean>).detail));
    window.addEventListener(REPOSITORY_FOLDERS_SAVING, onSaving);
    return () => window.removeEventListener(REPOSITORY_FOLDERS_SAVING, onSaving);
  }, []);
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
    // A plan asked before a save (folders or an organization's area) is not shown after it.
    const gen = saves.current;
    setPlanning(true);
    // The plan on screen is the one being replaced: until the new one comes back, nothing can be applied (Codex review
    // of PR #34, pass 35).
    setPlan(null);
    setPlanDest(null);
    setError(null);
    try {
      const answer = await api.organizePlan(dest);
      if (destNow.current === dest && saves.current === gen) {
        setPlan(answer);
        setPlanDest(dest);
      }
    } catch (e) {
      if (destNow.current === dest && saves.current === gen) setError(errorText(e));
    } finally {
      setPlanning(false);
    }
  }, [dest]);

  const apply = useCallback(async () => {
    // Aplicar is off without a plan; its fingerprint is read before the plan leaves the screen.
    if (!plan) return;
    const shown = plan.fingerprint;
    const gen = saves.current;
    applyingTo.current = dest;
    setApplying(true);
    // The plan shown describes the disk before this apply: it goes, and only a refresh that succeeds brings one back.
    setPlan(null);
    setPlanDest(null);
    setError(null);
    setOutcome(null);
    setProgress(null);
    try {
      let outcome: ApplyOutcome;
      try {
        outcome = await api.organizeApply(dest, shown);
      } catch (e) {
        const message = errorText(e);
        setError(destNow.current === dest ? message : `Aplicar en ${dest}: ${message}`);
        // The plan changed and nothing was written: the new one is computed and shown under the message, unless the
        // destination changed or something was saved in between. Nothing is being applied while it is computed.
        if (message.startsWith(PLAN_CHANGED) && destNow.current === dest && saves.current === gen) {
          applyingTo.current = null;
          setApplying(false);
          setPlanning(true);
          try {
            const answer = await api.organizePlan(dest);
            if (destNow.current === dest && saves.current === gen) {
              setPlan(answer);
              setPlanDest(dest);
            }
          } catch (again) {
            if (destNow.current === dest && saves.current === gen) setError(`${message} El plan nuevo no se pudo calcular: ${errorText(again)}`);
          } finally {
            setPlanning(false);
          }
        }
        return;
      }
      // What an apply wrote is always shown, with its destination, even after a save (Codex review of PR #34, pass 17).
      setOutcome(outcome);
      // The plan after it is only a refresh: shown, or its failure, only while nothing was saved since.
      try {
        const answer = await api.organizePlan(dest);
        if (destNow.current === dest && saves.current === gen) {
          setPlan(answer);
          setPlanDest(dest);
        }
      } catch (e) {
        if (destNow.current === dest && saves.current === gen) setError(`El plan después de aplicar no se pudo calcular: ${errorText(e)}`);
      }
    } finally {
      applyingTo.current = null;
      setApplying(false);
      setProgress(null);
    }
  }, [dest, plan]);

  const writes = plan ? plan.items.filter(writesItem) : [];
  const conflicts = plan ? plan.items.filter((i) => i.action === "conflicto") : [];
  const count = (status: ApplyStatus) => (outcome ? outcome.projects.filter((p) => p.status === status).length : 0);
  const sum = (f: (p: ApplyOutcome["projects"][number]) => number) => (outcome ? outcome.projects.reduce((a, p) => a + f(p), 0) : 0);
  const problems = outcome ? outcome.projects.filter((p) => p.error || p.conflicts.length > 0) : [];
  const idle = !planning && !applying && !folderSave;
  // An apply to an older destination keeps the buttons off (one apply at a time) but is not shown as this one's.
  const applyingHere = applying;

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
        <button className="btn btn-sm t-button-sm" type="button" onClick={apply} disabled={!idle || dest.trim() === "" || !plan || planDest !== dest || !!plan.refused}>
          {applyingHere ? "Aplicando…" : "Aplicar"}
        </button>
        <span className="t-body-sm muted">Aplicar se habilita con el plan de este destino calculado y lo calcula de nuevo al escribir: si cambió, no escribe y muestra el nuevo. No sobrescribe nada y nunca escribe en las copias de origen.</span>
      </div>
      {error && <div className="t-body-sm err pad">{error}</div>}
      {applyingHere && (
        <div className="t-body-sm muted pad" role="status">
          {applyingTo.current && applyingTo.current !== dest ? `Aplicando en ${applyingTo.current} (el plan de antes del cambio) · ` : ""}{progress ? `Proyecto ${progress.n} de ${progress.total}: ${progress.key}${progress.step ? ` · ${progress.step}` : ""}` : "Empezando…"}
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
