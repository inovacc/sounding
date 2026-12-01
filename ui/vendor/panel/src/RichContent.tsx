/// <reference path="./prism-modules.d.ts" />
import { useEffect, useId, useMemo, useRef, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import rehypeRaw from "rehype-raw";
import rehypeSanitize, { defaultSchema } from "rehype-sanitize";
import { Highlight, themes } from "prism-react-renderer";
import Prism from "prismjs";
import { validateContentBlock, type LumiContentBlock } from "./contentContracts";
import { resolveRenderer, validateRendererRegistry, type RendererRegistryManifest } from "./rendererRegistry";
import { JsonTree } from "./JsonTree";
import { isStructuredLanguage, parseStructuredData } from "./structuredData";
import { parseDelimitedData } from "./tabularData";
import { MediaPreview } from "./MediaPreview";
import "./rich-content.css";
import "katex/dist/katex.min.css";

const MAX_BLOCKS_PER_MESSAGE = 128;
const MAX_MARKDOWN_CHARS = 200_000;
const MAX_MERMAID_CHARS = 30_000;
const safeMarkdownSchema = {
  ...defaultSchema,
  attributes: {
    ...defaultSchema.attributes,
    code: [["className", /^language-./, "math-inline", "math-display"]],
  },
};

type MermaidEngine = typeof import("mermaid").default;
let mermaidEngine: Promise<MermaidEngine> | null = null;

function loadMermaid(): Promise<MermaidEngine> {
  if (!mermaidEngine) {
    mermaidEngine = import("mermaid").then(({ default: engine }) => engine).catch((error: unknown) => {
      mermaidEngine = null;
      throw error;
    });
  }
  return mermaidEngine;
}

function sanitizeMermaidSvg(source: string): string | null {
  if (!source || source.length > 1_000_000) return null;
  try {
    const parsed = new DOMParser().parseFromString(source, "image/svg+xml");
    const svg = parsed.documentElement;
    if (svg.localName !== "svg" || svg.namespaceURI !== "http://www.w3.org/2000/svg" || parsed.querySelector("parsererror")) return null;
    for (const node of Array.from(svg.querySelectorAll("script, foreignObject, iframe, object, embed, animate, animateMotion, animateTransform, set"))) node.remove();
    for (const element of Array.from(svg.querySelectorAll("*"))) {
      for (const attribute of Array.from(element.attributes)) {
        const name = attribute.name.toLowerCase();
        const value = attribute.value.trim();
        if (name.startsWith("on")) element.removeAttribute(attribute.name);
        else if ((name === "href" || name.endsWith(":href")) && !value.startsWith("#") && !/^data:image\/(png|jpeg|gif|webp);base64,/i.test(value)) element.removeAttribute(attribute.name);
      }
    }
    return new XMLSerializer().serializeToString(svg);
  } catch {
    return null;
  }
}

function mermaidDocument(svg: string, background: string): string {
  return `<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:;"><meta name="viewport" content="width=device-width,initial-scale=1"><style>html,body{margin:0;min-height:100%;background:${background}}svg{display:block;max-width:100%;height:auto;margin:auto}</style></head><body>${svg}</body></html>`;
}

const aliases: Record<string, string> = {
  bash: "bash", sh: "bash", shell: "bash", zsh: "bash", ps1: "powershell", pwsh: "powershell",
  js: "javascript", node: "javascript", py: "python", python3: "python", ts: "typescript",
  yml: "yaml", md: "markdown", html: "markup", svg: "markup", htm: "markup",
  cxx: "cpp", cc: "cpp", hpp: "cpp", cs: "csharp", dotnet: "csharp", hcl: "hcl", tf: "hcl",
  proto: "protobuf", golang: "go", rs: "rust", rb: "ruby", ps: "powershell", make: "makefile",
  patch: "diff", plaintext: "plain", text: "plain", txt: "plain",
};

export type RichContentLocale = "en" | "es" | "pt-BR";
const words: Record<RichContentLocale, {
  adjust: string; collapse: string; expand: string; fullscreen: string; exitFullscreen: string;
  copy: string; copied: string; copyFailed: string; export: string; search: string;
  matches: (count: number) => string; lines: (count: number, status: string) => string;
  externalImage: (alt?: string) => string; invalidBlocks: (count: number) => string;
  contentTruncated: string; referenceUnavailable: (label?: string) => string;
  referenceLoading: (label?: string) => string; referenceFailed: (label?: string) => string;
  referenceInvalid: (label?: string) => string;
  saveArtifact: string; savingArtifact: string; artifactSaved: (name: string) => string;
  artifactSaveFailed: string;
  editArtifact: string; saveArtifactChanges: string; cancelArtifactEdit: string;
  compareArtifact: string; restoreArtifact: string; validateArtifact: string;
  exportArtifact: string; artifactValid: (revision: number) => string;
  artifactInvalid: (reason?: string) => string; artifactCompareTitle: (left: number, right: number) => string;
  invalidRendererDefinitions: (count: number) => string;
  diagramLoading: string; diagramTooLarge: string; diagramFailed: string; diagramTitle: string; diagramSource: string;
  jsonSource: string; jsonTree: string; jsonCopyPath: (path: string) => string; jsonCopiedPath: (path: string) => string;
  jsonCopyFailed: string; jsonLimit: string; jsonNoMatches: string; jsonTreeLabel: string;
  jsonArrayKind: (count: number) => string; jsonObjectKind: (count: number) => string;
  structuredLoading: (format: string) => string; structuredInvalid: (format: string, error: string) => string;
  structuredTreeLabel: (format: string) => string;
  tableFilter: string; tableExport: (format: string) => string; tableLabel: (format: string) => string; tableSortBy: (column: string) => string;
  tableEmpty: (format: string) => string; tableNoMatches: string; tableInvalid: (format: string) => string;
  mediaLocalOnly: string; mediaInvalid: string; mediaImageAlt: string; mediaZoom: string; mediaZoomOut: string;
}> = {
  en: {
    adjust: "Wrap", collapse: "Collapse", expand: "Expand", fullscreen: "Full screen", exitFullscreen: "Exit full screen",
    copy: "Copy", copied: "Copied", copyFailed: "Could not copy", export: "Export", search: "Search code",
    matches: (n) => String(n) + " matching lines", lines: (n, s) => String(n) + " lines" + (s ? ". " + s : ""),
    externalImage: (alt) => "External image omitted to prevent an unapproved network request" + (alt ? ": " + alt : "."),
    invalidBlocks: (n) => String(n) + " invalid content block(s) were omitted for safety.",
    contentTruncated: "Content exceeds the display limit and was truncated.",
    referenceUnavailable: (label) => label ? `This message references “${label}”, but this panel cannot load artifact references yet.` : "This message references content that this panel cannot load yet.",
    referenceLoading: (label) => `Loading ${label || "artifact"}…`, referenceFailed: (label) => `Could not load ${label || "artifact"}.`, referenceInvalid: (label) => `${label || "Artifact"} is invalid or exceeds the preview limit.`,
    saveArtifact: "Save artifact", savingArtifact: "Saving…", artifactSaved: (name) => `Saved artifact: ${name}`, artifactSaveFailed: "Could not save artifact.",
    editArtifact: "Edit artifact", saveArtifactChanges: "Save changes", cancelArtifactEdit: "Cancel", compareArtifact: "Compare previous", restoreArtifact: "Restore previous", validateArtifact: "Validate", exportArtifact: "Export artifact", artifactValid: (revision) => `Revision ${revision} is valid.`, artifactInvalid: (reason) => reason || "Artifact validation failed.", artifactCompareTitle: (left, right) => `Revision ${left} compared with ${right}`,
    invalidRendererDefinitions: (n) => `Ignored ${n} invalid renderer definition(s); packaged safe renderers remain available.`,
    diagramLoading: "Preparing diagram…", diagramTooLarge: "Diagram exceeds the preview size limit.", diagramFailed: "Diagram preview is unavailable; inspect the source below.", diagramTitle: "Mermaid diagram preview", diagramSource: "View source",
    jsonSource: "Source", jsonTree: "Tree view", jsonCopyPath: (path) => `Copy path ${path}`, jsonCopiedPath: (path) => `Path copied: ${path}`,
    jsonCopyFailed: "Could not copy path", jsonLimit: "Tree display limit reached.", jsonNoMatches: "No matching JSON values.", jsonTreeLabel: "JSON tree",
    jsonArrayKind: (count) => `Array (${count})`, jsonObjectKind: (count) => `Object (${count})`,
    structuredLoading: (format) => `Validating ${format}…`, structuredInvalid: (format, error) => `Invalid ${format}: ${error}`,
    structuredTreeLabel: (format) => `${format} tree`,
    tableFilter: "Filter rows", tableExport: (format) => `Export ${format}`, tableLabel: (format) => `${format} data`, tableSortBy: (column) => `Sort by ${column}`,
    tableEmpty: (format) => `No ${format} data to display.`, tableNoMatches: "No matching rows.", tableInvalid: (format) => `Could not read ${format} data. Check its delimiters, quotes, and size limits.`,
    mediaLocalOnly: "Only local media is allowed in a message.", mediaInvalid: "This media format or content cannot be previewed safely.", mediaImageAlt: "Image preview", mediaZoom: "Zoom image", mediaZoomOut: "Restore image size",
  },
  es: {
    adjust: "Ajuste de línea", collapse: "Contraer", expand: "Expandir", fullscreen: "Pantalla completa", exitFullscreen: "Salir de pantalla completa",
    copy: "Copiar", copied: "Copiado", copyFailed: "No se pudo copiar", export: "Exportar", search: "Buscar en el código",
    matches: (n) => String(n) + " líneas coinciden", lines: (n, s) => String(n) + " líneas" + (s ? ". " + s : ""),
    externalImage: (alt) => "Imagen externa omitida para evitar solicitudes de red no autorizadas" + (alt ? ": " + alt : "."),
    invalidBlocks: (n) => "Se omitieron " + String(n) + " bloque(s) no válido(s) por seguridad.",
    contentTruncated: "El contenido excede el límite de presentación y se muestra truncado.",
    referenceUnavailable: (label) => label ? `Este mensaje incluye «${label}», pero el panel todavía no puede cargar referencias de artefactos.` : "Este mensaje apunta a contenido que el panel todavía no puede cargar.",
    referenceLoading: (label) => `Cargando ${label || "artefacto"}…`, referenceFailed: (label) => `No se pudo cargar ${label || "el artefacto"}.`, referenceInvalid: (label) => `${label || "El artefacto"} no es válido o supera el límite de vista previa.`,
    saveArtifact: "Guardar artefacto", savingArtifact: "Guardando…", artifactSaved: (name) => `Artefacto guardado: ${name}`, artifactSaveFailed: "No se pudo guardar el artefacto.",
    editArtifact: "Editar artefacto", saveArtifactChanges: "Guardar cambios", cancelArtifactEdit: "Cancelar", compareArtifact: "Comparar con anterior", restoreArtifact: "Restaurar anterior", validateArtifact: "Validar", exportArtifact: "Exportar artefacto", artifactValid: (revision) => `La revisión ${revision} es válida.`, artifactInvalid: (reason) => reason || "La validación del artefacto falló.", artifactCompareTitle: (left, right) => `Revisión ${left} comparada con ${right}`,
    invalidRendererDefinitions: (n) => `Se ignoraron ${n} definición(es) de renderer no válida(s); siguen disponibles los renderers seguros incluidos.`,
    diagramLoading: "Preparando el diagrama…", diagramTooLarge: "El diagrama supera el límite de tamaño para la vista previa.", diagramFailed: "La vista previa del diagrama no está disponible; puedes consultar el código fuente.", diagramTitle: "Vista previa del diagrama Mermaid", diagramSource: "Ver código",
    jsonSource: "Código fuente", jsonTree: "Vista de árbol", jsonCopyPath: (path) => `Copiar ruta ${path}`, jsonCopiedPath: (path) => `Ruta copiada: ${path}`,
    jsonCopyFailed: "No se pudo copiar la ruta", jsonLimit: "Se alcanzó el límite de la vista de árbol.", jsonNoMatches: "No hay valores JSON coincidentes.", jsonTreeLabel: "Árbol JSON",
    jsonArrayKind: (count) => `Lista (${count})`, jsonObjectKind: (count) => `Objeto (${count})`,
    structuredLoading: (format) => `Validando ${format}…`, structuredInvalid: (format, error) => `${format} no válido: ${error}`,
    structuredTreeLabel: (format) => `Árbol ${format}`,
    tableFilter: "Filtrar filas", tableExport: (format) => `Exportar ${format}`, tableLabel: (format) => `Datos ${format}`, tableSortBy: (column) => `Ordenar por ${column}`,
    tableEmpty: (format) => `No hay datos ${format} para mostrar.`, tableNoMatches: "No hay filas coincidentes.", tableInvalid: (format) => `No se pudieron leer los datos ${format}. Revisa los delimitadores, las comillas y los límites de tamaño.`,
    mediaLocalOnly: "Solo se permiten medios locales en un mensaje.", mediaInvalid: "Este formato o contenido multimedia no se puede previsualizar de forma segura.", mediaImageAlt: "Vista previa de imagen", mediaZoom: "Ampliar imagen", mediaZoomOut: "Restaurar tamaño de imagen",
  },
  "pt-BR": {
    adjust: "Quebrar linha", collapse: "Recolher", expand: "Expandir", fullscreen: "Tela cheia", exitFullscreen: "Sair da tela cheia",
    copy: "Copiar", copied: "Copiado", copyFailed: "Não foi possível copiar", export: "Exportar", search: "Buscar no código",
    matches: (n) => String(n) + " linhas correspondem", lines: (n, s) => String(n) + " linhas" + (s ? ". " + s : ""),
    externalImage: (alt) => "Imagem externa omitida para evitar uma solicitação de rede não autorizada" + (alt ? ": " + alt : "."),
    invalidBlocks: (n) => String(n) + " bloco(s) inválido(s) foram omitidos por segurança.",
    contentTruncated: "O conteúdo excede o limite de exibição e foi truncado.",
    referenceUnavailable: (label) => label ? `Esta mensagem inclui “${label}”, mas o painel ainda não pode carregar referências de artefatos.` : "Esta mensagem aponta para conteúdo que o painel ainda não pode carregar.",
    referenceLoading: (label) => `Carregando ${label || "artefato"}…`, referenceFailed: (label) => `Não foi possível carregar ${label || "o artefato"}.`, referenceInvalid: (label) => `${label || "O artefato"} é inválido ou excede o limite de prévia.`,
    saveArtifact: "Salvar artefato", savingArtifact: "Salvando…", artifactSaved: (name) => `Artefato salvo: ${name}`, artifactSaveFailed: "Não foi possível salvar o artefato.",
    editArtifact: "Editar artefato", saveArtifactChanges: "Salvar alterações", cancelArtifactEdit: "Cancelar", compareArtifact: "Comparar com anterior", restoreArtifact: "Restaurar anterior", validateArtifact: "Validar", exportArtifact: "Exportar artefato", artifactValid: (revision) => `A revisão ${revision} é válida.`, artifactInvalid: (reason) => reason || "Falha na validação do artefato.", artifactCompareTitle: (left, right) => `Revisão ${left} comparada com ${right}`,
    invalidRendererDefinitions: (n) => `${n} definição(ões) de renderer inválida(s) foram ignoradas; os renderers seguros incluídos continuam disponíveis.`,
    diagramLoading: "Preparando o diagrama…", diagramTooLarge: "O diagrama excede o limite de tamanho da prévia.", diagramFailed: "A prévia do diagrama não está disponível; consulte o código-fonte.", diagramTitle: "Prévia do diagrama Mermaid", diagramSource: "Ver código",
    jsonSource: "Código-fonte", jsonTree: "Visualização em árvore", jsonCopyPath: (path) => `Copiar caminho ${path}`, jsonCopiedPath: (path) => `Caminho copiado: ${path}`,
    jsonCopyFailed: "Não foi possível copiar o caminho", jsonLimit: "O limite da árvore foi atingido.", jsonNoMatches: "Nenhum valor JSON correspondente.", jsonTreeLabel: "Árvore JSON",
    jsonArrayKind: (count) => `Array (${count})`, jsonObjectKind: (count) => `Objeto (${count})`,
    structuredLoading: (format) => `Validando ${format}…`, structuredInvalid: (format, error) => `${format} inválido: ${error}`,
    structuredTreeLabel: (format) => `${format} em árvore`,
    tableFilter: "Filtrar linhas", tableExport: (format) => `Exportar ${format}`, tableLabel: (format) => `Dados ${format}`, tableSortBy: (column) => `Ordenar por ${column}`,
    tableEmpty: (format) => `Não há dados ${format} para exibir.`, tableNoMatches: "Nenhuma linha correspondente.", tableInvalid: (format) => `Não foi possível ler os dados ${format}. Confira os delimitadores, as aspas e os limites de tamanho.`,
    mediaLocalOnly: "Somente mídias locais são permitidas em uma mensagem.", mediaInvalid: "Este formato ou conteúdo de mídia não pode ser pré-visualizado com segurança.", mediaImageAlt: "Prévia da imagem", mediaZoom: "Ampliar imagem", mediaZoomOut: "Restaurar tamanho da imagem",
  },
};

const grammarLoaders: Record<string, () => Promise<unknown>> = {
  bash: () => import("prismjs/components/prism-bash.js"),
  c: () => import("prismjs/components/prism-c.js"),
  cpp: () => import("prismjs/components/prism-cpp.js"),
  csharp: () => import("prismjs/components/prism-csharp.js"),
  css: () => import("prismjs/components/prism-css.js"),
  diff: () => import("prismjs/components/prism-diff.js"),
  docker: () => import("prismjs/components/prism-docker.js"),
  go: () => import("prismjs/components/prism-go.js"),
  graphql: () => import("prismjs/components/prism-graphql.js"),
  hcl: () => import("prismjs/components/prism-hcl.js"),
  ini: () => import("prismjs/components/prism-ini.js"),
  java: () => import("prismjs/components/prism-java.js"),
  javascript: () => import("prismjs/components/prism-javascript.js"),
  json: () => import("prismjs/components/prism-json.js"),
  json5: () => import("prismjs/components/prism-json5.js"),
  jsonc: async () => {
    await import("prismjs/components/prism-json.js");
    Prism.languages.jsonc = Prism.languages.json;
  },
  jsx: () => import("prismjs/components/prism-jsx.js"),
  kotlin: () => import("prismjs/components/prism-kotlin.js"),
  latex: () => import("prismjs/components/prism-latex.js"),
  lua: () => import("prismjs/components/prism-lua.js"),
  makefile: () => import("prismjs/components/prism-makefile.js"),
  markdown: () => import("prismjs/components/prism-markdown.js"),
  markup: () => import("prismjs/components/prism-markup.js"),
  xml: async () => {
    await import("prismjs/components/prism-markup.js");
    Prism.languages.xml = Prism.languages.markup;
  },
  php: () => import("prismjs/components/prism-php.js"),
  powershell: () => import("prismjs/components/prism-powershell.js"),
  protobuf: () => import("prismjs/components/prism-protobuf.js"),
  python: () => import("prismjs/components/prism-python.js"),
  regex: () => import("prismjs/components/prism-regex.js"),
  ruby: () => import("prismjs/components/prism-ruby.js"),
  rust: () => import("prismjs/components/prism-rust.js"),
  scala: () => import("prismjs/components/prism-scala.js"),
  scss: () => import("prismjs/components/prism-scss.js"),
  sql: () => import("prismjs/components/prism-sql.js"),
  swift: () => import("prismjs/components/prism-swift.js"),
  toml: () => import("prismjs/components/prism-toml.js"),
  tsx: () => import("prismjs/components/prism-tsx.js"),
  typescript: () => import("prismjs/components/prism-typescript.js"),
  yaml: () => import("prismjs/components/prism-yaml.js"),
};

function normalizedLanguage(value: string): string {
  const key = value.trim().toLowerCase().replace(/^language-/, "");
  return aliases[key] ?? key;
}

function structuredFormatName(language: string): string {
  return ({ json: "JSON", jsonc: "JSONC", json5: "JSON5", yaml: "YAML", toml: "TOML", xml: "XML" } as Record<string, string>)[language] ?? language.toUpperCase();
}

function searchParts(value: string, query: string): { text: string; match: boolean }[] {
  if (!query) return [{ text: value, match: false }];
  const lower = value.toLocaleLowerCase();
  const needle = query.toLocaleLowerCase();
  const parts: { text: string; match: boolean }[] = [];
  let cursor = 0;
  while (cursor < value.length) {
    const found = lower.indexOf(needle, cursor);
    if (found < 0) break;
    if (found > cursor) parts.push({ text: value.slice(cursor, found), match: false });
    parts.push({ text: value.slice(found, found + query.length), match: true });
    cursor = found + query.length;
  }
  if (cursor < value.length || parts.length === 0) parts.push({ text: value.slice(cursor), match: false });
  return parts;
}

function textContent(value: unknown): string {
  if (typeof value === "string") return value;
  if (value === null || value === undefined) return "";
  try { return JSON.stringify(value, null, 2); } catch { return "[Contenido no disponible]"; }
}

function MermaidDiagram({ source, locale }: { source: string; locale: RichContentLocale }) {
  const t = words[locale];
  const id = `lumi-mermaid-${useId().replace(/[^a-zA-Z0-9_-]/g, "")}`;
  const [svg, setSvg] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const tooLarge = source.length > MAX_MERMAID_CHARS;
  const host = document.querySelector(".window") ?? document.documentElement;
  const appTheme = host.getAttribute("data-theme") ?? document.documentElement.dataset.theme;
  const theme = appTheme === "light" ? "default" : "dark";
  const configuredBackground = getComputedStyle(host).getPropertyValue("--surface-panel").trim();
  const background = /^(#[\da-f]{3,8}|rgba?\([\d.% ,]+\))$/i.test(configuredBackground)
    ? configuredBackground
    : theme === "default" ? "#ffffff" : "#18171d";

  useEffect(() => {
    let current = true;
    setSvg(null);
    setFailed(false);
    if (tooLarge) return () => { current = false; };
    void (async () => {
      try {
        const engine = await loadMermaid();
        engine.initialize({ startOnLoad: false, securityLevel: "strict", htmlLabels: false, theme, maxTextSize: MAX_MERMAID_CHARS, maxEdges: 500 });
        const result = await engine.render(id, source);
        const safe = sanitizeMermaidSvg(result.svg);
        if (!safe) throw new Error("Mermaid output is not safe SVG");
        if (current) setSvg(safe);
      } catch {
        if (current) setFailed(true);
      }
    })();
    return () => { current = false; };
  }, [id, source, theme, tooLarge]);

  return (
    <section className="lumi-mermaid" aria-label="Mermaid">
      {svg && <iframe className="lumi-mermaid__preview" title={t.diagramTitle} sandbox="" referrerPolicy="no-referrer" style={{ backgroundColor: background }} srcDoc={mermaidDocument(svg, background)} />}
      {!svg && !failed && !tooLarge && <p role="status" className="lumi-rich-omitted">{t.diagramLoading}</p>}
      {(failed || tooLarge) && <p role="alert" className="lumi-rich-omitted">{tooLarge ? t.diagramTooLarge : t.diagramFailed}</p>}
      <details className="lumi-mermaid__source">
        <summary>{t.diagramSource}</summary>
        <pre>{source}</pre>
      </details>
    </section>
  );
}

function safeImage(src: string | undefined): boolean {
  if (!src || src.length > 2_000_000) return false;
  if (/^data:image\/(png|jpeg|gif|webp);base64,/i.test(src)) return true;
  if (src.includes("\\") || /(^|\/)\.\.(\/|$)/.test(src)) return false;
  return src.startsWith("./") || (src.startsWith("/") && !src.startsWith("//"));
}

function TabularTable({ source, format, locale }: { source: string; format: "CSV" | "TSV"; locale: RichContentLocale }) {
  const t = words[locale];
  const delimiter = format === "CSV" ? "," : "\t";
  const data = useMemo(() => {
    try { return { value: parseDelimitedData(source, delimiter), error: null }; }
    catch (error) { return { value: null, error: error instanceof Error ? error.message : "Invalid table" }; }
  }, [source, delimiter]);
  const [filter, setFilter] = useState("");
  const [sort, setSort] = useState<{ column: number; direction: 1 | -1 } | null>(null);
  const visibleRows = useMemo(() => {
    if (!data.value) return [];
    const query = filter.trim().toLocaleLowerCase();
    const rows = data.value.rows.map((cells, index) => ({ cells, index })).filter(({ cells }) => !query || cells.some((cell) => cell.toLocaleLowerCase().includes(query)));
    if (sort) rows.sort((a, b) => a.cells[sort.column].localeCompare(b.cells[sort.column], undefined, { numeric: true, sensitivity: "base" }) * sort.direction || a.index - b.index);
    return rows;
  }, [data, filter, sort]);

  function exportSource() {
    const blob = new Blob([source], { type: format === "CSV" ? "text/csv;charset=utf-8" : "text/tab-separated-values;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `data.${format.toLowerCase()}`;
    anchor.click();
    URL.revokeObjectURL(url);
  }

  if (data.error) return <p className="lumi-rich-omitted" role="alert">{t.tableInvalid(format)}</p>;
  if (!data.value || data.value.headers.length === 0) return <p className="lumi-rich-omitted" role="note">{t.tableEmpty(format)}</p>;

  return (
    <section className="lumi-rich-table">
      <div className="lumi-rich-table__toolbar">
        <label>{t.tableFilter} <input type="search" maxLength={128} aria-label={t.tableFilter} value={filter} onChange={(event) => setFilter(event.target.value)} /></label>
        <button type="button" onClick={exportSource}>{t.tableExport(format)}</button>
      </div>
      <div className="lumi-rich-table__scroll">
        <table aria-label={t.tableLabel(format)}>
          <thead><tr>{data.value.headers.map((header, column) => <th key={column} scope="col">
            <button type="button" aria-label={t.tableSortBy(header)} aria-pressed={sort?.column === column} onClick={() => setSort((current) => current?.column === column ? { column, direction: current.direction === 1 ? -1 : 1 } : { column, direction: 1 })}>{header}</button>
          </th>)}</tr></thead>
          <tbody>{visibleRows.map(({ cells, index }) => <tr key={index}>{cells.map((cell, column) => <td key={column}>{cell}</td>)}</tr>)}</tbody>
        </table>
        {visibleRows.length === 0 && <p role="status">{t.tableNoMatches}</p>}
      </div>
    </section>
  );
}

export interface ArtifactSaveRequest {
  content: string;
  language: string;
  mime_type: string;
  filename?: string;
}

export interface ArtifactSaveResult {
  id: string;
  filename?: string | null;
  current_revision: number;
}

export type ArtifactSaver = (request: ArtifactSaveRequest) => Promise<ArtifactSaveResult>;

function CodeBlock({ source, language, mimeType = "text/plain", filename, locale, onSaveArtifact }: {
  source: string;
  language: string;
  mimeType?: string;
  filename?: string;
  locale: RichContentLocale;
  onSaveArtifact?: ArtifactSaver;
}) {
  const t = words[locale];
  const resolved = normalizedLanguage(language || "plain");
  const labelId = useId();
  const sectionRef = useRef<HTMLElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const [ready, setReady] = useState(Boolean(Prism.languages[resolved]));
  const [collapsed, setCollapsed] = useState(false);
  const [wrapped, setWrapped] = useState(false);
  const [search, setSearch] = useState("");
  const [copyState, setCopyState] = useState<"idle" | "copied" | "failed">("idle");
  const [fullScreen, setFullScreen] = useState(false);
  const [structuredTree, setStructuredTree] = useState(false);
  const [artifactSaving, setArtifactSaving] = useState(false);
  const [artifactSaved, setArtifactSaved] = useState<ArtifactSaveResult | null>(null);
  const [artifactSaveError, setArtifactSaveError] = useState(false);
  const [structuredParse, setStructuredParse] = useState<
    { language: string; source: string; state: "loading" }
    | { language: string; source: string; state: "valid"; value: unknown }
    | { language: string; source: string; state: "invalid"; error: string }
    | null
  >(null);

  useEffect(() => {
    if (!isStructuredLanguage(resolved)) { setStructuredParse(null); return; }
    let live = true;
    setStructuredParse({ language: resolved, source, state: "loading" });
    void parseStructuredData(source, resolved).then(
      (value) => { if (live) setStructuredParse({ language: resolved, source, state: "valid", value }); },
      (error: unknown) => { if (live) setStructuredParse({ language: resolved, source, state: "invalid", error: (error instanceof Error ? error.message : "Parse failed").slice(0, 512) }); },
    );
    return () => { live = false; };
  }, [resolved, source]);

  useEffect(() => {
    let live = true;
    if (Prism.languages[resolved]) { setReady(true); return () => { live = false; }; }
    const load = grammarLoaders[resolved];
    if (!load) { setReady(false); return () => { live = false; }; }
    void load().then(() => { if (live) setReady(Boolean(Prism.languages[resolved])); }, () => { if (live) setReady(false); });
    return () => { live = false; };
  }, [resolved]);

  useEffect(() => {
    if (!fullScreen) return;
    previousFocus.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    sectionRef.current?.focus();
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      setFullScreen(false);
    };
    window.addEventListener("keydown", escape, true);
    return () => {
      window.removeEventListener("keydown", escape, true);
      previousFocus.current?.focus();
    };
  }, [fullScreen]);

  const displayCode = useMemo(() => {
    if (resolved !== "json" && resolved !== "json5" && resolved !== "jsonc") return source;
    try { return JSON.stringify(JSON.parse(source), null, 2); } catch { return source; }
  }, [resolved, source]);
  const currentParse = structuredParse?.language === resolved && structuredParse.source === source ? structuredParse : null;
  const structuredValue = currentParse?.state === "valid" ? currentParse.value : undefined;
  const structuredError = currentParse?.state === "invalid" ? currentParse.error : null;

  async function copy() {
    try { await navigator.clipboard.writeText(source); setCopyState("copied"); }
    catch { setCopyState("failed"); }
  }

  async function exportSource() {
    const blob = new Blob([source], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = filename?.replace(/[\\/:*?"<>|]/g, "_") || `code.${resolved || "txt"}`;
    anchor.click();
    URL.revokeObjectURL(url);
  }

  async function saveArtifact() {
    if (!onSaveArtifact || artifactSaving) return;
    setArtifactSaving(true);
    setArtifactSaveError(false);
    try {
      setArtifactSaved(await onSaveArtifact({ content: source, language: resolved, mime_type: mimeType, filename }));
    } catch {
      setArtifactSaveError(true);
    } finally {
      setArtifactSaving(false);
    }
  }

  const appTheme = document.querySelector(".window")?.getAttribute("data-theme") ?? document.documentElement.dataset.theme;
  const theme = appTheme === "light" ? themes.oneLight : themes.oneDark;
  const lineCount = displayCode.split("\n").length;
  const matches = search ? displayCode.split("\n").filter((line) => line.toLowerCase().includes(search.toLowerCase())).length : 0;

  return (
    <section ref={sectionRef} className={`lumi-rich-code${fullScreen ? " is-fullscreen" : ""}`} aria-labelledby={labelId} aria-modal={fullScreen || undefined} role={fullScreen ? "dialog" : undefined} tabIndex={fullScreen ? -1 : undefined}>
      <header className="lumi-rich-code__toolbar">
        <span id={labelId} className="lumi-rich-code__label">{filename || (resolved === "plain" ? "Código · texto" : resolved)}</span>
        <div className="lumi-rich-code__actions">
          <button type="button" onClick={() => setWrapped((value) => !value)} aria-pressed={wrapped} title={t.adjust}>{t.adjust}</button>
          <button type="button" onClick={() => setCollapsed((value) => !value)} aria-expanded={!collapsed}>{collapsed ? t.expand : t.collapse}</button>
          <button type="button" onClick={() => setFullScreen((value) => !value)} aria-pressed={fullScreen}>{fullScreen ? t.exitFullscreen : t.fullscreen}</button>
          <button type="button" onClick={() => void copy()}>{copyState === "copied" ? t.copied : copyState === "failed" ? t.copyFailed : t.copy}</button>
          <button type="button" onClick={() => void exportSource()}>{t.export}</button>
          {onSaveArtifact && <button type="button" onClick={() => void saveArtifact()} disabled={artifactSaving}>
            {artifactSaving ? t.savingArtifact : artifactSaved ? t.artifactSaved(artifactSaved.filename || artifactSaved.id) : t.saveArtifact}
          </button>}
          {structuredValue !== undefined && <button type="button" aria-pressed={structuredTree} onClick={() => setStructuredTree((value) => !value)}>{structuredTree ? t.jsonSource : t.jsonTree}</button>}
        </div>
      </header>
      {!collapsed && <>
        <div className="lumi-rich-code__search">
          <label>{t.search} <input type="search" maxLength={128} aria-label={t.search} value={search} onChange={(event) => setSearch(event.target.value)} /></label>
          {search && <span aria-live="polite">{t.matches(matches)}</span>}
          {currentParse?.state === "loading" && <span role="status">{t.structuredLoading(structuredFormatName(resolved))}</span>}
          {structuredError && <span className="lumi-rich-code__validation" role="status">{t.structuredInvalid(structuredFormatName(resolved), structuredError)}</span>}
        </div>
        {structuredTree && structuredValue !== undefined
          ? <JsonTree value={structuredValue} search={search} strings={{
            copyPath: t.jsonCopyPath, copiedPath: t.jsonCopiedPath, copyFailed: t.jsonCopyFailed,
            limit: t.jsonLimit, noMatches: t.jsonNoMatches, treeLabel: t.structuredTreeLabel(structuredFormatName(resolved)),
            arrayKind: t.jsonArrayKind, objectKind: t.jsonObjectKind,
            expand: (label) => `${t.expand} ${label}`, collapse: (label) => `${t.collapse} ${label}`,
          }} />
          : <Highlight prism={Prism} theme={theme} code={displayCode} language={ready ? resolved : "plain"}>
          {({ className, style, tokens, getLineProps, getTokenProps }) => (
            <pre className={`lumi-rich-code__source ${wrapped ? "is-wrapped" : ""} ${className}`} style={{ ...style, backgroundColor: "var(--lumi-surface-card-hi, var(--surface-panel-hi, #28272d))" }}>
              {tokens.map((line, index) => {
                const props = getLineProps({ line });
                return <span key={index} {...props} className={`${props.className} lumi-rich-code__line`}>
                  <span className="lumi-rich-code__line-number" aria-hidden="true">{index + 1}</span>
                  <span className="lumi-rich-code__line-text">{line.map((token, tokenIndex) => {
                    const tokenProps = getTokenProps({ token });
                    const parts = searchParts(String(tokenProps.children ?? ""), search);
                    return <span key={tokenIndex} {...tokenProps}>{parts.map((part, partIndex) =>
                      part.match
                        ? <mark key={partIndex} className="lumi-rich-code__match">{part.text}</mark>
                        : <span key={partIndex}>{part.text}</span>,
                    )}</span>;
                  })}</span>
                </span>;
              })}
            </pre>
          )}
          </Highlight>}
        <span className="lumi-rich-sr" aria-live="polite">{t.lines(lineCount, copyState === "copied" ? t.copied : copyState === "failed" ? t.copyFailed : "")}</span>
        {artifactSaveError && <span className="lumi-rich-code__validation" role="alert">{t.artifactSaveFailed}</span>}
      </>}
    </section>
  );
}

function MarkdownMessage({ text, locale, onSaveArtifact }: { text: string; locale: RichContentLocale; onSaveArtifact?: ArtifactSaver }) {
  return (
    <div className="lumi-rich-markdown" data-lumi-renderer="markdown">
      <Markdown
        remarkPlugins={[remarkGfm, remarkMath]}
        rehypePlugins={[rehypeRaw, [rehypeSanitize, safeMarkdownSchema], [rehypeKatex, { trust: false, throwOnError: false, maxExpand: 1000, maxSize: 20 }] ]}
        components={{
          pre({ children }) { return <>{children}</>; },
          img({ src, alt }) {
            return safeImage(src)
              ? <img src={src} alt={alt ?? ""} loading="lazy" />
              : <span className="lumi-rich-omitted" role="note">{words[locale].externalImage(alt)}</span>;
          },
          a({ href, children }) { return <a href={href} target="_blank" rel="noopener noreferrer">{children}</a>; },
          code({ className, children }) {
            const source = String(children);
            const match = /language-([\w.+-]+)/.exec(className ?? "");
            const block = Boolean(match) || source.includes("\n");
            if (block && normalizedLanguage(match?.[1] ?? "") === "mermaid") return <MermaidDiagram source={source.replace(/\n$/, "")} locale={locale} />;
            return block
              ? <CodeBlock source={source.replace(/\n$/, "")} language={match?.[1] ?? "plain"} locale={locale} onSaveArtifact={onSaveArtifact} />
              : <code className="lumi-rich-inline-code">{children}</code>;
          },
        }}
      >
        {text}
      </Markdown>
    </div>
  );
}

export interface ResolvedArtifactContent {
  id: string;
  content: string;
  mime_type: string;
  filename?: string | null;
  current_revision: number;
  checksum: string;
}

export type ArtifactContentResolver = (contentRef: string) => Promise<ResolvedArtifactContent>;
export type ArtifactUpdater = (id: string, expectedRevision: number, content: string) => Promise<ResolvedArtifactContent>;
export interface ArtifactRevisionView {
  revision: number;
  content: string;
  checksum: string;
  author: string;
  created_at: number;
}
export type ArtifactComparer = (id: string, leftRevision: number, rightRevision: number) => Promise<[ArtifactRevisionView, ArtifactRevisionView]>;
export type ArtifactRestorer = (id: string, expectedRevision: number, restoreRevision: number) => Promise<ResolvedArtifactContent>;
export type ArtifactValidator = (id: string) => Promise<{ revision: number; valid: boolean; reason: string | null }>;
export type ArtifactExporter = (id: string) => Promise<string | null>;

function ArtifactReference({ block, locale, registry, resolveContentRef, onUpdateArtifact, onCompareArtifact, onRestoreArtifact, onValidateArtifact, onExportArtifact }: {
  block: LumiContentBlock;
  locale: RichContentLocale;
  registry: RendererRegistryManifest;
  resolveContentRef: ArtifactContentResolver;
  onUpdateArtifact?: ArtifactUpdater;
  onCompareArtifact?: ArtifactComparer;
  onRestoreArtifact?: ArtifactRestorer;
  onValidateArtifact?: ArtifactValidator;
  onExportArtifact?: ArtifactExporter;
}) {
  const ref = block.content_ref ?? "";
  const label = block.metadata?.filename ?? block.metadata?.artifact_id;
  const [resolved, setResolved] = useState<ResolvedArtifactContent | null>(null);
  const [state, setState] = useState<"loading" | "ready" | "failed" | "invalid">("loading");
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [comparison, setComparison] = useState<[ArtifactRevisionView, ArtifactRevisionView] | null>(null);
  useEffect(() => {
    let live = true;
    setResolved(null);
    setState("loading");
    void resolveContentRef(ref).then((artifact) => {
      if (!live) return;
      if (typeof artifact.content !== "string"
          || artifact.mime_type !== block.mime_type
          || new TextEncoder().encode(artifact.content).byteLength > 1_000_000) {
        setState("invalid");
        return;
      }
      const candidate = validateContentBlock({
        ...block,
        content: artifact.content,
        content_ref: undefined,
        metadata: { ...block.metadata, ...(artifact.filename ? { filename: artifact.filename } : {}) },
      });
      if (!candidate.ok) {
        setState("invalid");
        return;
      }
      setResolved({ ...artifact, filename: artifact.filename ?? label });
      setDraft(artifact.content);
      setState("ready");
    }).catch(() => {
      if (live) setState("failed");
    });
    return () => { live = false; };
  }, [block, label, ref, resolveContentRef]);

  if (state === "loading") return <p className="lumi-rich-omitted" role="status">{words[locale].referenceLoading(label)}</p>;
  if (state === "failed") return <p className="lumi-rich-omitted" role="note">{words[locale].referenceFailed(label)}</p>;
  if (state !== "ready" || !resolved) return <p className="lumi-rich-omitted" role="note">{words[locale].referenceInvalid(label)}</p>;
  const candidate = validateContentBlock({
    ...block,
    content: resolved.content,
    content_ref: undefined,
    metadata: { ...block.metadata, ...(resolved.filename ? { filename: resolved.filename } : {}) },
  });
  if (!candidate.ok) return <p className="lumi-rich-omitted" role="note">{words[locale].referenceInvalid(label)}</p>;

  async function edit() {
    if (!resolved || !onUpdateArtifact) return;
    setBusy(true);
    setStatus("");
    try {
      const updated = await onUpdateArtifact(resolved.id, resolved.current_revision, draft);
      setResolved(updated);
      setDraft(updated.content);
      setEditing(false);
      setComparison(null);
      setStatus(words[locale].artifactValid(updated.current_revision));
    } catch {
      setStatus(words[locale].artifactSaveFailed);
    } finally {
      setBusy(false);
    }
  }

  async function comparePrevious() {
    if (!resolved || !onCompareArtifact || resolved.current_revision < 2) return;
    setBusy(true);
    setStatus("");
    try {
      setComparison(await onCompareArtifact(resolved.id, resolved.current_revision - 1, resolved.current_revision));
    } catch {
      setStatus(words[locale].artifactInvalid());
    } finally {
      setBusy(false);
    }
  }

  async function restorePrevious() {
    if (!resolved || !onRestoreArtifact || resolved.current_revision < 2) return;
    setBusy(true);
    setStatus("");
    try {
      const updated = await onRestoreArtifact(resolved.id, resolved.current_revision, resolved.current_revision - 1);
      setResolved(updated);
      setDraft(updated.content);
      setComparison(null);
      setStatus(words[locale].artifactValid(updated.current_revision));
    } catch {
      setStatus(words[locale].artifactInvalid());
    } finally {
      setBusy(false);
    }
  }

  async function validate() {
    if (!resolved || !onValidateArtifact) return;
    setBusy(true);
    setStatus("");
    try {
      const result = await onValidateArtifact(resolved.id);
      setStatus(result.valid ? words[locale].artifactValid(result.revision) : words[locale].artifactInvalid(result.reason ?? undefined));
    } catch {
      setStatus(words[locale].artifactInvalid());
    } finally {
      setBusy(false);
    }
  }

  async function exportArtifact() {
    if (!resolved || !onExportArtifact) return;
    setBusy(true);
    setStatus("");
    try {
      const path = await onExportArtifact(resolved.id);
      if (path) setStatus(`${words[locale].exportArtifact}: ${path}`);
    } catch {
      setStatus(words[locale].artifactInvalid());
    } finally {
      setBusy(false);
    }
  }

  return <section className="lumi-artifact" aria-label={resolved.filename || label || "Artifact"}>
    {renderBlock(candidate.block, locale, registry)}
    <div className="lumi-artifact__controls">
      {!editing && onUpdateArtifact && <button type="button" disabled={busy} onClick={() => { setDraft(resolved.content); setEditing(true); }}>{words[locale].editArtifact}</button>}
      {onCompareArtifact && resolved.current_revision > 1 && <button type="button" disabled={busy} onClick={() => void comparePrevious()}>{words[locale].compareArtifact}</button>}
      {onRestoreArtifact && resolved.current_revision > 1 && <button type="button" disabled={busy} onClick={() => void restorePrevious()}>{words[locale].restoreArtifact}</button>}
      {onValidateArtifact && <button type="button" disabled={busy} onClick={() => void validate()}>{words[locale].validateArtifact}</button>}
      {onExportArtifact && <button type="button" disabled={busy} onClick={() => void exportArtifact()}>{words[locale].exportArtifact}</button>}
    </div>
    {editing && <div className="lumi-artifact__edit">
      <label>{words[locale].editArtifact}<textarea value={draft} onChange={(event) => setDraft(event.target.value)} maxLength={1_000_000} /></label>
      <button type="button" disabled={busy} onClick={() => void edit()}>{busy ? words[locale].savingArtifact : words[locale].saveArtifactChanges}</button>
      <button type="button" disabled={busy} onClick={() => { setDraft(resolved.content); setEditing(false); }}>{words[locale].cancelArtifactEdit}</button>
    </div>}
    {comparison && <details className="lumi-artifact__comparison" open>
      <summary>{words[locale].artifactCompareTitle(comparison[0].revision, comparison[1].revision)}</summary>
      <div className="lumi-artifact__comparison-columns">
        {comparison.map((revision) => <section key={revision.revision}>
          <h4>#{revision.revision} · {revision.author}</h4>
          <pre>{revision.content}</pre>
        </section>)}
      </div>
    </details>}
    {status && <p className="lumi-artifact__status" role="status">{status}</p>}
  </section>;
}

function renderBlock(block: LumiContentBlock, locale: RichContentLocale, registry: RendererRegistryManifest, resolveContentRef?: ArtifactContentResolver, onSaveArtifact?: ArtifactSaver, artifactActions: {
  update?: ArtifactUpdater;
  compare?: ArtifactComparer;
  restore?: ArtifactRestorer;
  validate?: ArtifactValidator;
  export?: ArtifactExporter;
} = {}) {
  if (block.content_ref) {
    const label = block.metadata?.filename ?? block.metadata?.artifact_id;
    return resolveContentRef
      ? <ArtifactReference key={block.id} block={block} locale={locale} registry={registry} resolveContentRef={resolveContentRef} onUpdateArtifact={artifactActions.update} onCompareArtifact={artifactActions.compare} onRestoreArtifact={artifactActions.restore} onValidateArtifact={artifactActions.validate} onExportArtifact={artifactActions.export} />
      : <p key={block.id} className="lumi-rich-omitted" role="note">{words[locale].referenceUnavailable(label)}</p>;
  }
  const content = textContent(block.content);
  const renderer = resolveRenderer(block, registry);
  switch (renderer.implementation) {
    case "markdown": return <MarkdownMessage key={block.id} text={content} locale={locale} onSaveArtifact={onSaveArtifact} />;
    case "diagram": return <MermaidDiagram key={block.id} source={content} locale={locale} />;
    case "code": return <CodeBlock key={block.id} source={content} language={block.language ?? "plain"} mimeType={block.mime_type} filename={block.metadata?.filename} locale={locale} onSaveArtifact={onSaveArtifact} />;
    case "json": return <CodeBlock key={block.id} source={content} language={block.language ?? "json"} mimeType={block.mime_type} filename={block.metadata?.filename} locale={locale} onSaveArtifact={onSaveArtifact} />;
    case "structured": return <CodeBlock key={block.id} source={content} language={block.language ?? block.type} mimeType={block.mime_type} filename={block.metadata?.filename} locale={locale} onSaveArtifact={onSaveArtifact} />;
    case "table": return <TabularTable key={block.id} source={content} format={block.type.toLowerCase() === "tsv" || block.mime_type.includes("tab-separated") ? "TSV" : "CSV"} locale={locale} />;
    case "media": return <MediaPreview key={block.id} block={block} copy={{ localOnly: words[locale].mediaLocalOnly, invalid: words[locale].mediaInvalid, imageAlt: words[locale].mediaImageAlt, zoom: words[locale].mediaZoom, zoomOut: words[locale].mediaZoomOut }} />;
    case "text": return <pre key={block.id} className="lumi-rich-fallback">{content}</pre>;
  }
}

/** Shared Lumi renderer. Legacy text remains visible beside any validated structured blocks. */
export function RichContent({ text = "", blocks = [], locale = "en", rendererRegistry, resolveContentRef, onSaveArtifact, onUpdateArtifact, onCompareArtifact, onRestoreArtifact, onValidateArtifact, onExportArtifact }: {
  text?: string;
  blocks?: unknown;
  locale?: RichContentLocale;
  rendererRegistry?: unknown;
  resolveContentRef?: ArtifactContentResolver;
  onSaveArtifact?: ArtifactSaver;
  onUpdateArtifact?: ArtifactUpdater;
  onCompareArtifact?: ArtifactComparer;
  onRestoreArtifact?: ArtifactRestorer;
  onValidateArtifact?: ArtifactValidator;
  onExportArtifact?: ArtifactExporter;
}) {
  const rendererConfig = validateRendererRegistry(rendererRegistry);
  const registry = rendererConfig.registry;
  const candidates = Array.isArray(blocks) ? blocks : [];
  const validated = candidates.slice(0, MAX_BLOCKS_PER_MESSAGE).map(validateContentBlock);
  const seen = new Set<string>();
  const safeBlocks = validated.flatMap((entry) => {
    if (!entry.ok || seen.has(entry.block.id)) return [];
    seen.add(entry.block.id);
    return [entry.block];
  });
  const invalidCount = candidates.length - safeBlocks.length + (Array.isArray(blocks) ? 0 : 1);
  const rawText = typeof text === "string" ? text : textContent(text);
  const safeText = rawText.slice(0, MAX_MARKDOWN_CHARS);
  const textTruncated = rawText.length > MAX_MARKDOWN_CHARS;
  return (
    <div className="lumi-rich-content">
      {safeText && <MarkdownMessage text={safeText} locale={locale} onSaveArtifact={onSaveArtifact} />}
      {textTruncated && <p className="lumi-rich-omitted" role="note">{words[locale].contentTruncated}</p>}
      {safeBlocks.map((block) => renderBlock(block, locale, registry, resolveContentRef, onSaveArtifact, {
        update: onUpdateArtifact,
        compare: onCompareArtifact,
        restore: onRestoreArtifact,
        validate: onValidateArtifact,
        export: onExportArtifact,
      }))}
      {invalidCount > 0 && <p className="lumi-rich-omitted" role="note">{words[locale].invalidBlocks(invalidCount)}</p>}
      {rendererConfig.invalid_count > 0 && <p className="lumi-rich-omitted" role="note">{words[locale].invalidRendererDefinitions(rendererConfig.invalid_count)}</p>}
    </div>
  );
}
