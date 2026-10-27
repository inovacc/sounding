// The Conocimiento tab: documents Lumi writes about the repository — what it is and does, its
// version history and the C4 model's context, container and component levels — rendered from
// Markdown, with their Mermaid diagrams drawn. Each one is written on request and kept in the index.
import { useEffect, useId, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { api, errorText, type KnowledgeEntry } from "./api";

let mermaidReady: Promise<typeof import("mermaid").default> | null = null;
function mermaid() {
  mermaidReady ??= import("mermaid").then((m) => {
    const dark = matchMedia("(prefers-color-scheme: dark)").matches;
    m.default.initialize({ startOnLoad: false, theme: dark ? "dark" : "default", securityLevel: "strict" });
    return m.default;
  });
  return mermaidReady;
}

function Diagram({ code }: { code: string }) {
  const id = `m${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const box = useRef<HTMLDivElement>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    mermaid()
      .then((m) => m.render(id, code))
      .then(
        ({ svg }) => {
          if (live && box.current) box.current.innerHTML = svg;
        },
        (e) => live && setFailed(errorText(e)),
      );
    return () => {
      live = false;
    };
  }, [code, id]);
  if (failed)
    return (
      <div>
        <p className="t-body-sm err">El diagrama no se pudo dibujar ({failed}); su texto:</p>
        <pre className="t-code">{code}</pre>
      </div>
    );
  return <div className="kb-diagram" ref={box} />;
}

export function KnowledgeView({ repoId }: { repoId: number }) {
  const [entries, setEntries] = useState<KnowledgeEntry[] | null>(null);
  const [current, setCurrent] = useState("overview");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    setEntries(null);
    api.knowledge(repoId).then(
      (e) => live && setEntries(e),
      (e) => live && setError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, [repoId]);

  async function generate(id: string) {
    setBusy(id);
    setError(null);
    try {
      const doc = await api.knowledgeGenerate(repoId, id);
      setEntries((list) => list?.map((e) => (e.id === id ? { ...e, doc } : e)) ?? null);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(null);
    }
  }

  if (!entries) return <div className="t-body-sm muted pad">{error ?? "Leyendo el índice…"}</div>;
  const entry = entries.find((e) => e.id === current) ?? entries[0];
  return (
    <div className="split kb">
      <nav className="kb-nav" aria-label="Documentos">
        {entries.map((e) => (
          <button key={e.id} type="button" className={`commit-row${e.id === entry.id ? " selected" : ""}`} onClick={() => setCurrent(e.id)}>
            <span className="t-body summary">{e.title}</span>
            <span className="t-body-sm muted">{e.doc ? `Escrito ${new Date(e.doc.generated_at * 1000).toLocaleDateString("es")}` : "Sin escribir"}</span>
          </button>
        ))}
        <p className="t-body-sm muted pad">
          Lumi escribe estos documentos con la documentación, los manifiestos, las carpetas, los tags y los commits del repositorio, que se envían a
          ai.inovacc.dev; nunca el código fuente. Lo que deduce sin que el material lo diga va marcado como (inferido).
        </p>
      </nav>
      <section className="detail kb-doc" aria-label={entry.title}>
        <div className="commit-header">
          <span className="t-title text">{entry.title}</span>
          <span className="t-body-sm muted">
            {entry.doc ? `Escrito por Lumi (${entry.doc.model}) sobre HEAD ${entry.doc.head?.slice(0, 10) ?? "—"}` : "Todavía no escrito"}
          </span>
          <button className="btn btn-sm btn-accent t-button-sm" type="button" disabled={busy !== null} onClick={() => void generate(entry.id)}>
            {busy === entry.id ? "Escribiendo…" : entry.doc ? "Reescribir" : "Escribir con Lumi"}
          </button>
        </div>
        {error && <div className="t-body-sm err pad">{error}</div>}
        {busy === entry.id && <div className="t-body-sm muted pad">Lumi está leyendo el material y escribiendo; suele tardar entre 20 y 60 segundos.</div>}
        {entry.doc ? (
          <article className="kb-body t-body">
            <Markdown
              remarkPlugins={[remarkGfm]}
              components={{
                code({ className, children }) {
                  const text = String(children).replace(/\n$/, "");
                  if (className === "language-mermaid") return <Diagram code={text} />;
                  return <code className={`t-code ${className ?? ""}`}>{children}</code>;
                },
              }}
            >
              {entry.doc.markdown}
            </Markdown>
          </article>
        ) : (
          !busy && <p className="t-body muted pad">Pulsa «Escribir con Lumi» para generar este documento.</p>
        )}
      </section>
    </div>
  );
}
