// Organizar (docs/ORGANIZE.md): per project, the canonical copy and each other copy with its verdict and
// reasons; the repositories no project could take and the nested ones are listed apart. Below it, Almanac as a source and the plan with its Aplicar button (OrganizePlan.tsx).
import type { ReactNode } from "react";
import { AlmanacSource, PlanSection } from "./OrganizePlan";
import { verdictLabel, type DuplicatesReport, type OrganizeCopy, type OrganizeProject, type Verdict } from "./organize";

const KIND: Record<Verdict, "success" | "warning" | "neutral"> = { redundante: "success", aporta: "warning", desconocido: "neutral" };

function VerdictBadge({ v }: { v: Verdict }) {
  return <span className={`badge badge-${KIND[v]} t-label`}>{verdictLabel(v)}</span>;
}

function Row({ label, path, children }: { label: string; path: string; children?: ReactNode }) {
  return (
    <div className="org-row">
      <span className="t-label muted org-role">{label}</span>
      <span className="t-code org-path" title={path}>{path}</span>
      {children}
    </div>
  );
}

function CopyRow({ copy }: { copy: OrganizeCopy }) {
  return (
    <div className="org-copy">
      <Row label="COPIA" path={copy.root}>
        <VerdictBadge v={copy.verdict} />
      </Row>
      {copy.reasons.length > 0 ? (
        <ul className="t-body-sm muted org-reasons">
          {copy.reasons.map((r) => (
            <li key={r}>{r}</li>
          ))}
        </ul>
      ) : (
        <div className="t-body-sm muted org-reasons">Sin motivos que anotar.</div>
      )}
    </div>
  );
}

function ProjectBlock({ p }: { p: OrganizeProject }) {
  return (
    <section className="org-project" aria-label={p.key}>
      <div className="org-project-head">
        <span className="t-title text">{p.org ? `${p.org}/${p.repo}` : p.repo}</span>
        <span className="t-body-sm muted">{p.copies.length + 1} copias · {p.key}</span>
      </div>
      <Row label="CANÓNICA" path={p.canonical} />
      {p.copies.map((c) => (
        <CopyRow key={c.root} copy={c} />
      ))}
    </section>
  );
}

export function OrganizeView({ report, error, onClose, onIndexed }: { report: DuplicatesReport | null; error: string | null; onClose: () => void; onIndexed: () => void }) {
  return (
    <div className="results" aria-label="Organizar">
      <div className="results-head">
        <span className="t-title text">Organizar</span>
        <button className="btn btn-sm t-button-sm" type="button" onClick={onClose}>
          Cerrar
        </button>
      </div>
      <div className="t-body-sm muted org-note" role="note">
        El informe de copias es una lectura. Más abajo, Aplicar crea repositorios bajo el destino que elijas: no sobrescribe nada y nunca escribe, mueve ni borra tus carpetas de origen.
      </div>
      {error && <div className="t-body-sm err pad">No se pudo leer el informe: {error}</div>}
      {!report && !error && <div className="t-body-sm muted pad">Leyendo el índice…</div>}
      {report && (
        <>
          <div className="t-label muted section-label pad">PROYECTOS CON COPIAS REPETIDAS · {report.projects.length}</div>
          {report.projects.length === 0 && <div className="t-body-sm muted pad">Ningún proyecto del índice tiene más de una copia.</div>}
          {report.projects.map((p) => (
            <ProjectBlock key={p.key} p={p} />
          ))}
          <div className="t-label muted section-label pad">SIN CLASIFICAR · {report.unclassified.length}</div>
          {report.unclassified.length === 0 && <div className="t-body-sm muted pad">Todo repositorio indexado encontró su proyecto.</div>}
          {report.unclassified.map((u) => (
            <Row key={u.root} label="SIN CLASIFICAR" path={u.root}>
              <span className="t-body-sm muted">{u.reason}</span>
            </Row>
          ))}
          <div className="t-label muted section-label pad">ANIDADOS · {report.nested.length}</div>
          {report.nested.length === 0 && <div className="t-body-sm muted pad">Ningún repositorio vive dentro de otro.</div>}
          {report.nested.map((n) => (
            <Row key={n.root} label="ANIDADO" path={n.root}>
              <span className="t-body-sm muted">dentro de {n.parent}</span>
            </Row>
          ))}
        </>
      )}
      <AlmanacSource onIndexed={onIndexed} />
      <PlanSection />
    </div>
  );
}
