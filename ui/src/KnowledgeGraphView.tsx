import { useEffect, useMemo, useRef } from "react";
import { detectLayers } from "@understand-anything/core/analyzer/layer-detector";
import { generateHeuristicTour } from "@understand-anything/core/analyzer/tour-generator";
import type { EdgeType, KnowledgeGraph as UnderstandAnythingGraph, NodeType } from "@understand-anything/core/types";
import { api, errorText, type KnowledgeGraph as SoundingGraph } from "./api";

const fileExtensions: Record<string, string> = {
  rs: "Rust", js: "JavaScript", mjs: "JavaScript", cjs: "JavaScript", jsx: "JavaScript",
  ts: "TypeScript", mts: "TypeScript", cts: "TypeScript", tsx: "TypeScript",
};

const MAX_DASHBOARD_NODES = 750;
const MAX_DASHBOARD_EDGES = 2_500;

function nodeType(kind: string): NodeType {
  if (kind === "file") return "file";
  if (["function_item", "function_declaration", "method_definition"].includes(kind)) return "function";
  if (["struct_item", "enum_item", "trait_item", "class_declaration", "interface_declaration"].includes(kind)) return "class";
  if (kind === "mod_item") return "module";
  if (["const_item", "static_item", "type_item", "type_alias_declaration", "enum_declaration"].includes(kind)) return "config";
  return "concept";
}

function adaptGraph(source: SoundingGraph): UnderstandAnythingGraph {
  const nodes = source.nodes.slice(0, MAX_DASHBOARD_NODES).map((node) => ({
    id: node.id,
    type: nodeType(node.kind),
    name: node.label,
    filePath: node.path,
    ...(node.line > 0 ? { lineRange: [node.line, node.line] as [number, number] } : {}),
    summary: node.kind === "file"
      ? `Source file from indexed HEAD: ${node.path}`
      : node.content?.trim() || `Tree-sitter ${node.kind.replaceAll("_", " ")} in ${node.path}:${node.line}`,
    tags: node.kind === "file" ? [] : [node.kind.replaceAll("_", " ")],
    complexity: "simple" as const,
  }));
  const nodeIds = new Set(nodes.map((node) => node.id));
  const edges = source.edges
    .filter((edge) => nodeIds.has(edge.source) && nodeIds.has(edge.target))
    .slice(0, MAX_DASHBOARD_EDGES)
    .map((edge) => {
      const type: EdgeType = edge.kind === "calls" ? "calls" : "contains";
      return {
        source: edge.source,
        target: edge.target,
        type,
        direction: "forward" as const,
        weight: edge.kind === "calls" ? 0.8 : 1,
      };
    });
  const languages = [...new Set(source.nodes.filter((node) => node.kind === "file").map((node) => {
    const extension = node.path.split(".").pop()?.toLowerCase() ?? "";
    return fileExtensions[extension];
  }).filter((language): language is string => Boolean(language)))].sort();

  const graph: UnderstandAnythingGraph = {
    version: "1.0.0",
    kind: "codebase",
    project: {
      name: source.repository_name || "Repositorio local",
      languages,
      frameworks: [],
      description: "Structure parsed locally from the indexed Git HEAD by Sounding with Tree-sitter.",
      analyzedAt: new Date().toISOString(),
      gitCommitHash: source.head,
    },
    nodes,
    edges,
    layers: [],
    tour: [],
  };
  graph.layers = detectLayers(graph);
  graph.tour = generateHeuristicTour(graph);
  return graph;
}

export function KnowledgeGraphView({
  graph,
  loading,
  error,
  theme,
  onAskLumi,
}: {
  graph: SoundingGraph | null;
  loading: boolean;
  error: string | null;
  theme: "light" | "dark";
  onAskLumi: (prompt: string) => void;
}) {
  const frame = useRef<HTMLIFrameElement>(null);
  const frameReady = useRef(false);
  const adapted = useMemo(() => graph ? adaptGraph(graph) : null, [graph]);
  const dashboardTruncated = Boolean(graph && (graph.truncated || graph.nodes.length > MAX_DASHBOARD_NODES || graph.edges.length > MAX_DASHBOARD_EDGES));
  useEffect(() => {
    const send = (message: unknown) => frame.current?.contentWindow?.postMessage(message, window.location.origin);
    const onFrameMessage = (event: MessageEvent) => {
      if (event.source !== frame.current?.contentWindow || event.origin !== window.location.origin) return;
      if ((event.data as { type?: unknown } | null)?.type === "ua:ready") {
        frameReady.current = true;
        send({ type: "sounding:theme", theme });
        if (adapted) send({ type: "sounding:knowledge-graph", graph: adapted });
        return;
      }
      const data = event.data as { type?: unknown; query?: unknown; requestId?: unknown; path?: unknown } | null;
      if (data?.type === "ua:read-file" && typeof data.requestId === "string" && typeof data.path === "string") {
        const requestId = data.requestId;
        void api.knowledgeSourceFile(graph?.repo_id ?? 0, data.path).then(
          (source) => frame.current?.contentWindow?.postMessage({ type: "sounding:file-content", requestId, source }, window.location.origin),
          (reason) => frame.current?.contentWindow?.postMessage({ type: "sounding:file-content", requestId, error: errorText(reason) }, window.location.origin),
        );
        return;
      }
      if (data?.type === "sounding:semantic-search" && typeof data.query === "string" && data.query.trim()) {
        onAskLumi(`Realiza una búsqueda semántica de «${data.query.trim()}» en el repositorio actual usando Lumi y la plataforma. Mantén el código local. Si todavía no hay embeddings, indica qué se necesita y espera mi confirmación explícita antes de enviar rutas o firmas a api.inovacc.dev.`);
      }
    };
    window.addEventListener("message", onFrameMessage);
    if (frameReady.current) {
      send({ type: "sounding:theme", theme });
      if (adapted) send({ type: "sounding:knowledge-graph", graph: adapted });
    }
    return () => window.removeEventListener("message", onFrameMessage);
  }, [adapted, graph?.repo_id, onAskLumi, theme]);

  return (
    <div className="knowledge-map-panel" data-theme={theme}>
      {(loading || error || dashboardTruncated) && <div className="knowledge-map-status" role={error ? "alert" : "status"}>
        {error
          ? `No se pudo cargar el mapa local: ${error}`
          : loading
            ? "Lumi está preparando el mapa local desde el HEAD indexado…"
            : "Mapa parcial: Sounding limita el análisis local y esta vista a 750 nodos y 2.500 relaciones para mantenerla fluida."}
      </div>}
      <iframe ref={frame} className="understand-anything-frame" title="Understand Anything · mapa de conocimiento" src="./understand-anything.html?sounding-embed=1" allow="clipboard-read; clipboard-write" />
    </div>
  );
}
