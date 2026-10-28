import { useEffect, useMemo, useRef, useState } from "react";
import { detectLayers } from "@understand-anything/core/analyzer/layer-detector";
import { generateHeuristicTour } from "@understand-anything/core/analyzer/tour-generator";
import type { EdgeType, KnowledgeGraph as UnderstandAnythingGraph, NodeType } from "@understand-anything/core/types";
import { api, errorText, type CommitDiff, type KnowledgeGraph as SoundingGraph } from "./api";

/** Display names for the languages the extractor reports on file nodes. */
const languageNames: Record<string, string> = {
  typescript: "TypeScript", tsx: "TypeScript", javascript: "JavaScript", jsx: "JavaScript", java: "Java",
  python: "Python", go: "Go", c: "C", cpp: "C++", rust: "Rust", csharp: "C#", ruby: "Ruby", php: "PHP",
  swift: "Swift", kotlin: "Kotlin", r: "R", lua: "Lua", luau: "Luau", scala: "Scala", dart: "Dart",
};

/** CodeGraph's node kinds, drawn with the viewer's node types. */
function nodeType(kind: string): NodeType {
  if (kind === "file") return "file";
  if (["function", "method"].includes(kind)) return "function";
  if (["class", "struct", "interface", "trait", "protocol", "enum", "union", "component"].includes(kind)) return "class";
  if (["module", "namespace"].includes(kind)) return "module";
  if (["constant", "type_alias", "enum_member", "route"].includes(kind)) return "config";
  return "concept";
}

/** CodeGraph's edge kinds, drawn with the viewer's edge types. */
function edgeType(kind: string): EdgeType {
  if (kind === "calls" || kind === "instantiates") return "calls";
  if (kind === "extends") return "inherits";
  if (kind === "implements") return "implements";
  if (kind === "imports") return "imports";
  if (kind === "references" || kind === "type_of" || kind === "returns") return "depends_on";
  return "contains";
}

/**
 * File-to-file edges, which the viewer's file view draws and groups by: one `depends_on` edge per pair of files with at
 * least one call, extension, implementation or reference from a symbol of the first to a symbol of the second. Upstream
 * gets these from its own file analysis; here they are derived from the extracted symbol edges, and each says how many
 * it stands for.
 */
function fileDependencies(source: SoundingGraph, nodeIds: Set<string>): UnderstandAnythingGraph["edges"] {
  const fileOfPath = new Map<string, string>();
  for (const node of source.nodes) if (node.kind === "file") fileOfPath.set(node.path, node.id);
  const fileOfNode = new Map<string, string>();
  for (const node of source.nodes) {
    const file = fileOfPath.get(node.path);
    if (file) fileOfNode.set(node.id, file);
  }
  const counts = new Map<string, number>();
  for (const edge of source.edges) {
    if (edgeType(edge.kind) === "contains") continue;
    const from = fileOfNode.get(edge.source);
    const to = fileOfNode.get(edge.target);
    if (!from || !to || from === to || !nodeIds.has(from) || !nodeIds.has(to)) continue;
    const key = `${from}\u0000${to}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return [...counts].map(([key, count]) => {
    const [from, to] = key.split("\u0000");
    return {
      source: from,
      target: to,
      type: "depends_on" as const,
      direction: "forward" as const,
      description: `${count} ${count === 1 ? "reference" : "references"} between the two files' symbols`,
      weight: Math.min(1, 0.3 + count / 20),
    };
  });
}

/**
 * Understand Anything's diff overlay for the HEAD commit against its first parent: changed are the files the commit
 * touched and the declarations whose line falls inside one of its hunks (new side); affected are the nodes with an edge
 * into a changed one. Upstream builds it from a working-tree diff (`/understand-diff`); Sounding reads commits only.
 */
function diffOverlay(graph: UnderstandAnythingGraph, diff: CommitDiff) {
  const touched = new Map<string, Array<[number, number]>>();
  for (const file of diff.files) {
    if (file.change === "deleted") continue;
    const ranges = file.hunks.map((hunk) => {
      const lines = hunk.lines.map((line) => line.new_no).filter((n): n is number => n !== null);
      return [Math.min(...lines), Math.max(...lines)] as [number, number];
    }).filter(([from, to]) => Number.isFinite(from) && Number.isFinite(to));
    touched.set(file.path, ranges);
  }
  const changed = new Set<string>();
  for (const node of graph.nodes) {
    const ranges = node.filePath ? touched.get(node.filePath) : undefined;
    if (!ranges) continue;
    const line = node.lineRange?.[0];
    if (node.type === "file" || (line !== undefined && ranges.some(([from, to]) => line >= from && line <= to))) {
      changed.add(node.id);
    }
  }
  const affected = new Set<string>();
  for (const edge of graph.edges) {
    if (edge.type === "contains") continue;
    if (changed.has(edge.target) && !changed.has(edge.source)) affected.add(edge.source);
  }
  return { changedNodeIds: [...changed], affectedNodeIds: [...affected] };
}

function adaptGraph(source: SoundingGraph): UnderstandAnythingGraph {
  // The whole graph goes to the viewer: its overview groups it by layer and opens one layer at a time, which is how
  // upstream keeps large repositories readable.
  const nodes = source.nodes.map((node) => ({
    id: node.id,
    type: nodeType(node.kind),
    name: node.label,
    filePath: node.path,
    ...(node.line > 0 ? { lineRange: [node.line, node.line] as [number, number] } : {}),
    summary: node.kind === "file"
      ? `Source file from indexed HEAD: ${node.path}`
      : node.content?.trim() || `${node.kind.replaceAll("_", " ")} in ${node.path}:${node.line}`,
    tags: node.kind === "file" ? [] : [node.kind.replaceAll("_", " ")],
    complexity: "simple" as const,
  }));
  const nodeIds = new Set(nodes.map((node) => node.id));
  const edges: UnderstandAnythingGraph["edges"] = source.edges
    .filter((edge) => nodeIds.has(edge.source) && nodeIds.has(edge.target))
    .map((edge) => {
      const type = edgeType(edge.kind);
      return {
        source: edge.source,
        target: edge.target,
        type,
        direction: "forward" as const,
        weight: type === "contains" ? 1 : 0.8,
      };
    });
  edges.push(...fileDependencies(source, nodeIds));
  const languages = [...new Set(source.nodes.filter((node) => node.kind === "file").map((node) =>
    node.language ? languageNames[node.language] ?? node.language : undefined,
  ).filter((language): language is string => Boolean(language)))].sort();

  const graph: UnderstandAnythingGraph = {
    version: "1.0.0",
    kind: "codebase",
    project: {
      name: source.repository_name || "Repositorio local",
      languages,
      frameworks: [],
      description: "Structure extracted locally from the indexed Git HEAD by Sounding with CodeGraph's kernel (Rust port).",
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
  const [overlay, setOverlay] = useState<ReturnType<typeof diffOverlay> | null>(null);
  const overlayRef = useRef<ReturnType<typeof diffOverlay> | null>(null);
  useEffect(() => {
    setOverlay(null);
    if (!graph || !adapted) return;
    let live = true;
    api.commitDiff(graph.repo_id, graph.head).then(
      (diff) => live && setOverlay(diffOverlay(adapted, diff)),
      () => live && setOverlay({ changedNodeIds: [], affectedNodeIds: [] }),
    );
    return () => { live = false; };
  }, [adapted, graph]);
  const dashboardTruncated = Boolean(graph?.truncated);
  useEffect(() => {
    const send = (message: unknown) => frame.current?.contentWindow?.postMessage(message, window.location.origin);
    const onFrameMessage = (event: MessageEvent) => {
      if (event.source !== frame.current?.contentWindow || event.origin !== window.location.origin) return;
      if ((event.data as { type?: unknown } | null)?.type === "ua:ready") {
        frameReady.current = true;
        send({ type: "sounding:theme", theme });
        if (adapted) send({ type: "sounding:knowledge-graph", graph: adapted });
        send({ type: "sounding:diff-overlay", ...(overlayRef.current ?? { changedNodeIds: [], affectedNodeIds: [] }) });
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
        onAskLumi(`Realiza una búsqueda semántica de «${data.query.trim()}» en el repositorio actual usando Lumi y la plataforma. Mantén el código local. Si todavía no hay embeddings, indica qué se necesita y espera mi confirmación explícita antes de enviar rutas o firmas a ai.inovacc.dev.`);
      }
    };
    window.addEventListener("message", onFrameMessage);
    if (frameReady.current) {
      send({ type: "sounding:theme", theme });
      if (adapted) send({ type: "sounding:knowledge-graph", graph: adapted });
    }
    return () => window.removeEventListener("message", onFrameMessage);
  }, [adapted, graph?.repo_id, onAskLumi, theme]);
  useEffect(() => {
    overlayRef.current = overlay;
    if (frameReady.current) {
      frame.current?.contentWindow?.postMessage(
        { type: "sounding:diff-overlay", ...(overlay ?? { changedNodeIds: [], affectedNodeIds: [] }) },
        window.location.origin,
      );
    }
  }, [overlay]);

  return (
    <div className="knowledge-map-panel" data-theme={theme}>
      {(loading || error || dashboardTruncated) && <div className="knowledge-map-status" role={error ? "alert" : "status"}>
        {error
          ? `No se pudo cargar el mapa local: ${error}`
          : loading
            ? "Lumi está preparando el mapa local desde el HEAD indexado…"
            : "Mapa parcial: el análisis local se detuvo en su límite (10.000 archivos, 128 MiB de código, 250.000 elementos); falta el resto del repositorio."}
      </div>}
      <iframe ref={frame} className="understand-anything-frame" title="Understand Anything · mapa de conocimiento" src="./understand-anything.html?sounding-embed=1" allow="clipboard-read; clipboard-write" />
    </div>
  );
}
