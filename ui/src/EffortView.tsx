// The Esfuerzo tab: the repository's complexity as `cargo complexity` measures it — an overall
// score from 0 to 100 with its T-shirt size, what each dimension contributed, and the hotspot
// functions. Measured on demand from the working tree; nothing is written to the repository.
import { useEffect, useState } from "react";
import { api, errorText, type ChangeEstimate, type Effort } from "./api";
import { BarChart, TshirtScale } from "./Charts";

const DIMENSION: Record<string, string> = {
  control_flow: "Flujo de control",
  cognitive: "Complejidad cognitiva",
  nesting: "Anidamiento",
  size: "Tamaño",
  state: "Estado",
  api_surface: "Superficie pública",
  coupling: "Acoplamiento",
  change_surface: "Superficie de cambio",
  dependencies: "Dependencias",
  testability_risk: "Riesgo de pruebas",
};

export function EffortView({ repoId, reloadKey }: { repoId: number; reloadKey: number }) {
  const [data, setData] = useState<Effort | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setData(null);
    setError(null);
    api.effort(repoId).then(
      (d) => live && setData(d),
      (e) => live && setError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [repoId, reloadKey]);

  if (error) return <div className="t-body-sm err pad">No se pudo medir la complejidad: {error}</div>;
  if (!data) return <div className="t-body-sm muted pad">Midiendo la complejidad del código (cargo complexity)…</div>;
  const pct = (n: number | null | undefined) => (n == null ? "—" : `${n.toFixed(1)} %`);
  return (
    <div className="results insights" aria-label="Esfuerzo">
      <div className="effort-head">
        <TshirtScale score={data.score} size={data.size} />
        <div className="effort-score">
          <span className="t-title text">
            Complejidad {data.score.toFixed(1)} / 100 · talla {data.size}
          </span>
          <span className="t-body-sm muted">
            Medido con cargo complexity ({data.methodology}) sobre {data.revision.branch ?? "HEAD"} {data.revision.commit.slice(0, 10)}
            {data.revision.dirty ? " con cambios sin confirmar" : ""}. La talla mide la complejidad del código, no horas: convertirla en tiempo requiere
            calibrarla con el historial del equipo.
          </span>
        </div>
      </div>
      <div className="stat-row">
        <Stat label="Funciones" value={data.functions.toLocaleString("es")} />
        <Stat label="Líneas de código" value={data.code_lines.toLocaleString("es")} />
        <Stat label="Elementos públicos" value={data.public_items.toLocaleString("es")} />
        <Stat label="Puntos críticos" value={`${data.hotspot_count} · ${pct(data.hotspot_code_share)} del código`} />
        <Stat label="Decisiones en el 10 % más complejo" value={pct(data.top_decile_decision_share)} />
        <Stat label="McCabe mediana / p90 / máx." value={`${data.mccabe.median} / ${data.mccabe.p90} / ${data.mccabe.max}`} />
      </div>
      <div className="insight-grid">
        <section>
          <h3 className="t-label muted">Qué aporta cada dimensión (puntuación · peso)</h3>
          <BarChart
            caption="Qué aporta cada dimensión"
            max={100}
            data={data.dimensions.map((d) => ({
              label: DIMENSION[d.dimension] ?? d.dimension,
              value: d.score,
              text: `${d.score.toFixed(0)} · ${d.weight} %`,
              detail: d.at ?? undefined,
            }))}
          />
        </section>
        <section>
          <h3 className="t-label muted">Lenguajes medidos</h3>
          {data.languages.map((l) => (
            <span key={l.language} className="t-body-sm text">
              {l.language.replace("_", "")}: {l.files} archivos
            </span>
          ))}
          <span className="t-body-sm muted">
            Confianza {data.confidence.value.toFixed(0)} % ({data.confidence.analyzed} de {data.confidence.source_files} archivos de código).{" "}
            {data.confidence.limitations.join(" ")}
          </span>
        </section>
      </div>
      <ChangeEstimator repoId={repoId} />
      <div className="results-head">
        <span className="t-title text">Funciones más complejas</span>
      </div>
      {data.hotspots.map((h) => (
        <div key={h.function} className="file-row">
          <span className="t-code path" title={h.function}>
            {h.function}
          </span>
          <span className="t-body-sm muted">
            {h.size} · {h.score.toFixed(1)} · McCabe {h.mccabe} · {h.code_lines} líneas
          </span>
        </div>
      ))}
    </div>
  );
}

const FACTOR: Record<string, string> = {
  scope: "Alcance",
  structure: "Estructura",
  blast_radius: "Radio de impacto",
  integration: "Integración",
  testing: "Pruebas",
  uncertainty: "Incertidumbre",
};

// The size of one change described in words: the files it is about and how big touching them is.
function ChangeEstimator({ repoId }: { repoId: number }) {
  const [change, setChange] = useState("");
  const [flags, setFlags] = useState({ externalIntegration: false, schemaChange: false, migration: false });
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<ChangeEstimate | null>(null);
  const [error, setError] = useState<string | null>(null);
  async function run() {
    setBusy(true);
    setError(null);
    try {
      setResult(await api.estimateChange(repoId, change, flags));
    } catch (e) {
      setResult(null);
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }
  const flag = (k: keyof typeof flags, label: string) => (
    <label className="t-body-sm text check">
      <input type="checkbox" checked={flags[k]} onChange={(e) => setFlags({ ...flags, [k]: e.target.checked })} /> {label}
    </label>
  );
  return (
    <section className="estimator" aria-label="Estimar un cambio">
      <span className="t-title text">Estimar un cambio</span>
      <span className="t-body-sm muted">
        Describe el cambio con las palabras del código (nombres de módulos, funciones, pantallas). cargo complexity busca los archivos de los que trata en
        el código, los comentarios y los commits, y mide cuánto cuesta tocarlos. Todo se calcula en este equipo.
      </span>
      <div className="estimator-row">
        <input
          className="search-input t-body"
          value={change}
          onChange={(e) => setChange(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && !busy && void run()}
          placeholder="Ej.: exportar el uso a CSV en la consola de facturación"
          aria-label="Cambio a estimar"
        />
        <button className="btn btn-sm btn-accent t-button-sm" type="button" disabled={busy || !change.trim()} onClick={() => void run()}>
          {busy ? "Estimando…" : "Estimar"}
        </button>
      </div>
      <div className="estimator-row">
        {flag("externalIntegration", "Habla con un sistema externo")}
        {flag("schemaChange", "Cambia un esquema de datos")}
        {flag("migration", "Necesita migración")}
      </div>
      {error && <div className="t-body-sm err">{error}</div>}
      {result && (
        <div className="estimate">
          <span className="t-title text">
            Tamaño relativo {result.size} · {result.score.toFixed(1)} / 100
          </span>
          <span className="t-body-sm muted">
            {result.affected.targets} archivos objetivo · {result.affected.direct_importers} los importan · {result.affected.reachable_files} alcanzables ·{" "}
            {result.affected.related_tests} pruebas relacionadas · {result.commits_matched} commits relacionados.{" "}
            {result.effort.status === "unavailable"
              ? "Sin horas: hacen falta datos de calibración del equipo (sección [calibration] de complexity.toml)."
              : ""}
          </span>
          <BarChart
            caption="Factores del cambio"
            max={100}
            data={result.factors.map((f) => ({
              label: FACTOR[f.name] ?? f.name,
              value: f.score,
              text: `${f.score.toFixed(0)} · ${f.weight} %`,
              detail: f.input,
            }))}
          />
          {result.targets.map((t) => (
            <div key={t.id} className="file-row">
              <span className="t-code path">{t.id}</span>
              <span className="t-body-sm muted">
                {t.size} · {t.score.toFixed(1)} · {t.code_lines} líneas
              </span>
            </div>
          ))}
          {result.targets.length === 0 && <span className="t-body-sm muted">No encontró archivos de los que trate el cambio: prueba con otras palabras.</span>}
        </div>
      )}
    </section>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="stat">
      <span className="t-label muted">{label}</span>
      <span className="t-title text">{value}</span>
    </div>
  );
}
