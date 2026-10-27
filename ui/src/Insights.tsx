// The Métricas and Hallazgos tabs: figures and path findings computed from the index (commit
// metadata, HEAD paths and sizes). Nothing here reads a file's content.
import { useEffect, useState } from "react";
import { api, errorText, type Finding, type FindingKind, type Insights as Data } from "./api";
import { BarChart, ColumnChart } from "./Charts";

const KIND: Record<FindingKind, { title: string; why: string }> = {
  sensitive_name: {
    title: "Nombres que suelen guardar secretos",
    why: "Archivos como .env, claves privadas o almacenes de claves. Revisa que no contengan credenciales reales.",
  },
  large_file: { title: "Archivos grandes (5 MiB o más)", why: "Pesan en cada clon; quizás deberían ir en Git LFS o fuera del repositorio." },
  binary: { title: "Binarios y archivos comprimidos", why: "Programas, librerías o paquetes versionados; normalmente se generan o se descargan." },
  generated_folder: {
    title: "Carpetas de dependencias o de compilación",
    why: "Rutas dentro de node_modules, target/debug, bin/Release y similares, que suelen ir en .gitignore.",
  },
};
const ORDER: FindingKind[] = ["sensitive_name", "large_file", "binary", "generated_folder"];

function useInsights(repoId: number, reloadKey: number) {
  const [data, setData] = useState<Data | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setData(null);
    setError(null);
    api.insights(repoId).then(
      (d) => live && setData(d),
      (e) => live && setError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [repoId, reloadKey]);
  return { data, error };
}

export function MetricsView({ repoId, reloadKey, sizeFmt }: { repoId: number; reloadKey: number; sizeFmt: (n: number) => string }) {
  const { data, error } = useInsights(repoId, reloadKey);
  if (error) return <div className="t-body-sm err pad">No se pudieron calcular las métricas: {error}</div>;
  if (!data) return <div className="t-body-sm muted pad">Leyendo el índice…</div>;
  const m = data.metrics;
  const day = (t: number | null) => (t === null ? "—" : new Date(t * 1000).toLocaleDateString("es"));
  return (
    <div className="results insights" aria-label="Métricas">
      <div className="stat-row">
        <Stat label="Commits" value={m.commits.toLocaleString("es")} />
        <Stat label="Autores" value={m.authors.toLocaleString("es")} />
        <Stat label="Primer commit" value={day(m.first_commit)} />
        <Stat label="Último commit" value={day(m.last_commit)} />
        <Stat label="Archivos en HEAD" value={m.files.toLocaleString("es")} />
        <Stat label="Tamaño en HEAD" value={sizeFmt(m.total_bytes)} />
      </div>
      <div className="insight-grid">
        <section>
          <h3 className="t-label muted">Commits por mes (últimos 12 meses con actividad)</h3>
          {m.by_month.length > 0 && <ColumnChart caption="Commits por mes" data={m.by_month.map((c) => ({ label: c.label, value: c.count }))} />}
          {m.by_month.length === 0 && <p className="t-body-sm muted">Sin commits.</p>}
        </section>
        <section>
          <h3 className="t-label muted">Autores con más commits</h3>
          <BarChart caption="Autores con más commits" data={m.top_authors.map((c) => ({ label: c.label, value: c.count, detail: `${c.count} commits` }))} />
        </section>
        <section>
          <h3 className="t-label muted">Extensiones por tamaño</h3>
          <BarChart
            caption="Extensiones por tamaño"
            data={m.by_extension.map((e) => ({ label: e.extension, value: e.bytes, text: `${sizeFmt(e.bytes)} · ${e.files} arch.` }))}
          />
        </section>
      </div>
    </div>
  );
}

export function FindingsView({ repoId, reloadKey, sizeFmt }: { repoId: number; reloadKey: number; sizeFmt: (n: number) => string }) {
  const { data, error } = useInsights(repoId, reloadKey);
  if (error) return <div className="t-body-sm err pad">No se pudieron calcular los hallazgos: {error}</div>;
  if (!data) return <div className="t-body-sm muted pad">Leyendo el índice…</div>;
  const groups = ORDER.map((k) => [k, data.findings.filter((f) => f.kind === k)] as [FindingKind, Finding[]]).filter(([, l]) => l.length > 0);
  return (
    <div className="results insights" aria-label="Hallazgos">
      <p className="t-body-sm muted pad">
        Rutas de HEAD que merecen una revisión, según su nombre, su tamaño o su carpeta. Sounding no lee el contenido de los archivos: un hallazgo no
        afirma que haya un problema.
      </p>
      {groups.length === 0 && <p className="t-body muted pad">Ningún hallazgo: ninguna ruta de HEAD coincide con estos criterios.</p>}
      {groups.map(([k, list]) => (
        <section key={k} className="finding-group">
          <div className="results-head">
            <span className="t-title text">
              {KIND[k].title} · {list.length}
              {list.length >= data.per_kind ? "+" : ""}
            </span>
          </div>
          <p className="t-body-sm muted pad">{KIND[k].why}</p>
          {list.map((f) => (
            <div key={f.path} className="file-row">
              <span className="t-code path">{f.path}</span>
              <span className="t-body-sm muted">{sizeFmt(f.size)}</span>
            </div>
          ))}
        </section>
      ))}
    </div>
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
