import { useMemo } from "react";
import { Background, Controls, MiniMap, ReactFlow, type Edge, type Node } from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import type { KnowledgeGraph } from "./api";

type Method = "graphify" | "codegraph";

function modulePath(path: string): string {
  const parts = path.split("/").filter(Boolean);
  if (parts[0] === "apps" && parts[1] === "sounding" && parts.length > 2) return parts.slice(0, 4).join("/");
  if (parts[0] === "apps" && parts.length > 1) return parts.slice(0, 2).join("/");
  if (parts[0] === "crates" && parts.length > 1) return parts.slice(0, 2).join("/");
  return parts[0] ?? "(raíz)";
}

export function KnowledgeMethodView({ graph, loading, error, method, onAskLumi }: { graph: KnowledgeGraph | null; loading: boolean; error: string | null; method: Method; onAskLumi: (prompt: string) => void }) {

  const flow = useMemo(() => {
    if (!graph) return { nodes: [] as Node[], edges: [] as Edge[] };
    if (method === "graphify") {
      const degree = new Map<string, number>();
      for (const edge of graph.edges) {
        degree.set(edge.source, (degree.get(edge.source) ?? 0) + 1);
        degree.set(edge.target, (degree.get(edge.target) ?? 0) + 1);
      }
      const sourceNodes = [...graph.nodes].sort((a, b) => (degree.get(b.id) ?? 0) - (degree.get(a.id) ?? 0)).slice(0, 36);
      const ids = new Set(sourceNodes.map((node) => node.id));
      const nodes = sourceNodes.map((node, index): Node => {
        return {
          id: node.id,
          position: { x: (index % 6) * 250, y: Math.floor(index / 6) * 150 },
          data: { label: <div className="knowledge-method-node" title={`${node.path}${node.line > 1 ? `:${node.line}` : ""}`}><strong>{node.label}</strong><small>{node.path}{node.line > 1 ? `:${node.line}` : ""}</small></div>, name: node.label, path: node.path, line: node.line },
          style: { color: "var(--content-text)", background: "var(--surface-panel)", borderColor: node.kind === "file" ? "var(--status-info)" : "var(--app-accent)" },
        };
      });
      const edges = graph.edges.filter((edge) => ids.has(edge.source) && ids.has(edge.target)).slice(0, 120).map((edge, index): Edge => ({
        id: `graphify-${index}-${edge.source}-${edge.target}`,
        source: edge.source,
        target: edge.target,
        style: { stroke: "var(--border-border)" },
      }));
      return { nodes, edges };
    }

    const modules = new Map<string, { files: Set<string>; symbols: number }>();
    for (const node of graph.nodes) {
      const key = modulePath(node.path);
      const item = modules.get(key) ?? { files: new Set<string>(), symbols: 0 };
      item.files.add(node.path);
      if (node.kind !== "file") item.symbols += 1;
      modules.set(key, item);
    }
    const moduleNames = [...modules.keys()].slice(0, 32);
    const moduleSet = new Set(moduleNames);
    const links = new Map<string, number>();
    const byId = new Map(graph.nodes.map((node) => [node.id, node]));
    for (const edge of graph.edges) {
      const from = byId.get(edge.source);
      const to = byId.get(edge.target);
      if (!from || !to || from.path === to.path) continue;
      const source = modulePath(from.path);
      const target = modulePath(to.path);
      if (source === target || !moduleSet.has(source) || !moduleSet.has(target)) continue;
      const key = `${source}\u0000${target}`;
      links.set(key, (links.get(key) ?? 0) + 1);
    }
    const nodes = moduleNames.map((name, index): Node => {
      const item = modules.get(name)!;
      return {
        id: name,
        position: { x: (index % 5) * 260, y: Math.floor(index / 5) * 170 },
        data: { label: <div className="knowledge-method-node"><strong>{name}</strong><small>{item.files.size} archivos · {item.symbols} símbolos</small></div>, name, path: name },
        style: { color: "var(--content-text)", background: "var(--surface-panel)", borderColor: "var(--app-accent)" },
      };
    });
    const edges = [...links].map(([key, count], index): Edge => {
      const [source, target] = key.split("\u0000");
      return { id: `codegraph-${index}`, source, target, label: String(count), style: { stroke: "var(--status-info)" }, labelStyle: { fill: "var(--content-muted)" } };
    });
    return { nodes, edges };
  }, [graph, method]);

  if (error) return <div className="knowledge-method-state err" role="alert">{error}</div>;
  if (loading || !graph) return <div className="knowledge-method-state muted" role="status">Lumi está preparando el grafo local desde HEAD…</div>;
  if (flow.nodes.length === 0) return <div className="knowledge-method-state muted">El HEAD indexado no contiene nodos compatibles con este mapa.</div>;

  const title = method === "graphify" ? "Graphify · grafo de relaciones" : "CodeGraph · mapa de módulos";
  const subtitle = method === "graphify"
    ? "Relaciones locales entre los 36 símbolos más conectados; doble clic en un nodo para pedirle a Lumi que lo explique."
    : "Dependencias agrupadas por carpeta; doble clic en un módulo para preguntarle a Lumi. Máximo 32 grupos en pantalla.";
  return (
    <section className="knowledge-method" aria-label={title}>
      <header className="knowledge-method-header">
        <div><strong className="t-title">{title}</strong><p className="t-body-sm muted">{subtitle}</p></div>
        {(graph.truncated || method === "graphify" && graph.nodes.length > 36 || method === "codegraph" && flow.nodes.length > 32) && <span className="t-body-sm muted">Mapa parcial</span>}
      </header>
      <div className="knowledge-method-flow">
        <ReactFlow nodes={flow.nodes} edges={flow.edges} fitView minZoom={0.08} maxZoom={1.5} proOptions={{ hideAttribution: true }} onNodeDoubleClick={(_event, node) => onAskLumi(`En el repositorio actual, explica ${node.data.name} en ${node.data.path}${node.data.line ? `:${node.data.line}` : ""}. Usa el mapa local y cita las rutas relevantes.`)}>
          <Background color="var(--border-border)" />
          <Controls />
          <MiniMap nodeColor="var(--app-accent)" maskColor="color-mix(in srgb, var(--surface-bg) 80%, transparent)" style={{ backgroundColor: "var(--surface-panel)", border: "1px solid var(--border-border)" }} />
        </ReactFlow>
      </div>
    </section>
  );
}
