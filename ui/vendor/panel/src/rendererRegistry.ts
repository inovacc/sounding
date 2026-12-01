import type { LumiContentBlock } from "./contentContracts";

/** A declarative entry can select a packaged renderer; it can never load or execute code. */
export type RendererKind = "markdown" | "code" | "json" | "structured" | "table" | "media" | "diagram" | "text";
export interface RendererDefinition {
  id: string;
  schema_version: 1;
  enabled: boolean;
  priority: number;
  implementation: RendererKind;
  match: { types: string[]; mime_types: string[]; languages: string[] };
  capabilities: { copy: boolean; edit: boolean; export: boolean; preview: boolean; execute: false };
}
export interface RendererRegistryManifest {
  schema_version: 1;
  renderers: RendererDefinition[];
}
export interface RegistryValidation {
  registry: RendererRegistryManifest;
  invalid_count: number;
}

export const DEFAULT_RENDERER_REGISTRY: RendererRegistryManifest = {
  schema_version: 1,
  renderers: [
    { id: "lumi.markdown", schema_version: 1, enabled: true, priority: 100, implementation: "markdown", match: { types: ["markdown"], mime_types: ["text/markdown"], languages: ["markdown", "md"] }, capabilities: { copy: false, edit: false, export: false, preview: true, execute: false } },
    { id: "lumi.mermaid", schema_version: 1, enabled: true, priority: 95, implementation: "diagram", match: { types: ["diagram"], mime_types: ["text/x-mermaid"], languages: ["mermaid"] }, capabilities: { copy: false, edit: false, export: false, preview: true, execute: false } },
    { id: "lumi.json", schema_version: 1, enabled: true, priority: 90, implementation: "structured", match: { types: ["json"], mime_types: ["application/json"], languages: ["json", "jsonc", "json5"] }, capabilities: { copy: true, edit: false, export: true, preview: true, execute: false } },
    { id: "lumi.yaml", schema_version: 1, enabled: true, priority: 90, implementation: "structured", match: { types: ["yaml"], mime_types: ["application/yaml", "text/yaml"], languages: ["yaml", "yml"] }, capabilities: { copy: true, edit: false, export: true, preview: true, execute: false } },
    { id: "lumi.toml", schema_version: 1, enabled: true, priority: 90, implementation: "structured", match: { types: ["toml"], mime_types: ["application/toml", "text/toml"], languages: ["toml"] }, capabilities: { copy: true, edit: false, export: true, preview: true, execute: false } },
    { id: "lumi.xml", schema_version: 1, enabled: true, priority: 90, implementation: "structured", match: { types: ["xml"], mime_types: ["application/xml", "text/xml"], languages: ["xml"] }, capabilities: { copy: true, edit: false, export: true, preview: true, execute: false } },
    { id: "lumi.csv", schema_version: 1, enabled: true, priority: 90, implementation: "table", match: { types: ["csv"], mime_types: ["text/csv", "application/csv"], languages: ["csv"] }, capabilities: { copy: true, edit: false, export: true, preview: true, execute: false } },
    { id: "lumi.tsv", schema_version: 1, enabled: true, priority: 90, implementation: "table", match: { types: ["tsv"], mime_types: ["text/tab-separated-values", "text/tsv"], languages: ["tsv"] }, capabilities: { copy: true, edit: false, export: true, preview: true, execute: false } },
    { id: "lumi.media", schema_version: 1, enabled: true, priority: 90, implementation: "media", match: { types: ["image", "audio", "video"], mime_types: ["image/*", "audio/*", "video/*"], languages: [] }, capabilities: { copy: false, edit: false, export: true, preview: true, execute: false } },
    { id: "lumi.code", schema_version: 1, enabled: true, priority: 50, implementation: "code", match: { types: ["code"], mime_types: ["text/*"], languages: ["*"] }, capabilities: { copy: true, edit: false, export: true, preview: false, execute: false } },
    { id: "lumi.safe-text", schema_version: 1, enabled: true, priority: -100, implementation: "text", match: { types: ["*"], mime_types: ["*"], languages: ["*"] }, capabilities: { copy: false, edit: false, export: false, preview: false, execute: false } },
  ],
};

const KINDS = new Set<RendererKind>(["markdown", "code", "json", "structured", "table", "media", "diagram", "text"]);
const MATCH_KEYS = new Set(["types", "mime_types", "languages"]);
const ENTRY_KEYS = new Set(["id", "schema_version", "enabled", "priority", "implementation", "match", "capabilities"]);
const CAPABILITY_KEYS = new Set(["copy", "edit", "export", "preview", "execute"]);

function record(value: unknown): value is Record<string, unknown> {
  return Boolean(value && typeof value === "object" && !Array.isArray(value));
}

function stringList(value: unknown): value is string[] {
  return Array.isArray(value) && value.length <= 32 && value.every((item) => typeof item === "string" && item.length > 0 && item.length <= 128);
}

function parseEntry(value: unknown): RendererDefinition | null {
  if (!record(value) || Object.keys(value).some((key) => !ENTRY_KEYS.has(key))) return null;
  if (typeof value.id !== "string" || !/^lumi\.[a-z0-9][a-z0-9.-]{0,121}$/.test(value.id)) return null;
  if (value.schema_version !== 1 || typeof value.enabled !== "boolean") return null;
  if (typeof value.priority !== "number" || !Number.isFinite(value.priority) || value.priority < -1000 || value.priority > 1000) return null;
  if (typeof value.implementation !== "string" || !KINDS.has(value.implementation as RendererKind)) return null;
  if (!record(value.match) || Object.keys(value.match).some((key) => !MATCH_KEYS.has(key))) return null;
  if (!stringList(value.match.types) || !stringList(value.match.mime_types) || !stringList(value.match.languages)) return null;
  if (!record(value.capabilities) || Object.keys(value.capabilities).some((key) => !CAPABILITY_KEYS.has(key))) return null;
  for (const key of CAPABILITY_KEYS) {
    if (typeof value.capabilities[key] !== "boolean") return null;
  }
  // Presentation metadata can never grant execution, regardless of what a host config declares.
  if (value.capabilities.execute !== false) return null;
  return value as unknown as RendererDefinition;
}

/** Invalid entries are disabled deterministically; an always-safe text fallback is retained. */
export function validateRendererRegistry(value: unknown): RegistryValidation {
  if (value === undefined) return { registry: DEFAULT_RENDERER_REGISTRY, invalid_count: 0 };
  if (!record(value) || Object.keys(value).some((key) => key !== "schema_version" && key !== "renderers") || value.schema_version !== 1 || !Array.isArray(value.renderers) || value.renderers.length > 64) {
    return { registry: DEFAULT_RENDERER_REGISTRY, invalid_count: 1 };
  }
  const seen = new Set<string>();
  const accepted: RendererDefinition[] = [];
  let invalid_count = 0;
  for (const raw of value.renderers) {
    const entry = parseEntry(raw);
    if (!entry || seen.has(entry.id)) {
      invalid_count += 1;
      continue;
    }
    seen.add(entry.id);
    accepted.push(entry);
  }
  const fallback = DEFAULT_RENDERER_REGISTRY.renderers.find((entry) => entry.id === "lumi.safe-text")!;
  if (!accepted.some((entry) => entry.id === fallback.id)) accepted.push(fallback);
  return { registry: { schema_version: 1, renderers: accepted }, invalid_count };
}

function matches(values: string[], actual: string): boolean {
  const normalized = actual.trim().toLowerCase();
  return values.some((value) => {
    const expected = value.toLowerCase();
    return expected === "*" || (expected.endsWith("/*") && normalized.startsWith(expected.slice(0, -1))) || expected === normalized;
  });
}

function compatible(entry: RendererDefinition, block: LumiContentBlock): boolean {
  const typeMatch = matches(entry.match.types, block.type);
  const mimeMatch = matches(entry.match.mime_types, block.mime_type);
  const languageMatch = Boolean(block.language && matches(entry.match.languages, block.language))
    && (entry.implementation !== "code" || block.type === "code" || block.mime_type.toLowerCase().startsWith("text/"));
  return typeMatch || mimeMatch || languageMatch;
}

/** Hints select only enabled, compatible built-in implementations; tie-breaking is stable. */
export function resolveRenderer(block: LumiContentBlock, registry: RendererRegistryManifest): RendererDefinition {
  const enabled = registry.renderers.filter((entry) => entry.enabled && compatible(entry, block));
  const ordered = enabled.sort((a, b) => b.priority - a.priority || a.id.localeCompare(b.id));
  const highest = ordered[0]?.priority;
  const hinted = block.renderer_id ? ordered.find((entry) => entry.id === block.renderer_id && entry.priority === highest) : undefined;
  return hinted ?? ordered[0] ?? DEFAULT_RENDERER_REGISTRY.renderers.find((entry) => entry.id === "lumi.safe-text")!;
}
