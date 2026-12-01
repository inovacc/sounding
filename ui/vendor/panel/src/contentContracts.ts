/** Versioned language binding for `spec/28-rich-chat-engine.md` R-28.3. The JSON shape remains canonical. */
export interface LumiContentBlock {
  id: string;
  schema_version: number;
  type: string;
  mime_type: string;
  language?: string;
  renderer_id?: string;
  content: unknown;
  content_ref?: string;
  metadata: {
    filename?: string;
    source?: string;
    agent_id?: string;
    execution_id?: string;
    artifact_id?: string;
    correlation_id?: string;
    checksum?: string;
  };
  capabilities: {
    copy: boolean;
    edit: boolean;
    export: boolean;
    preview: boolean;
    execute: boolean;
  };
}

export type BlockValidation = { ok: true; block: LumiContentBlock } | { ok: false; reason: string };

const MAX_BLOCK_BYTES = 1_000_000;
const MAX_ID = 128;
const MAX_HINT = 128;
const MAX_METADATA_VALUE = 4096;
const METADATA_KEYS = new Set([
  "filename", "source", "agent_id", "execution_id", "artifact_id", "correlation_id", "checksum",
]);

/** Bounded deterministic guard for untrusted IPC/model blocks; never evaluates HTML or executable source. */
export function validateContentBlock(value: unknown): BlockValidation {
  if (!value || typeof value !== "object" || Array.isArray(value)) return { ok: false, reason: "block_not_object" };
  const block = value as Partial<LumiContentBlock>;
  if (typeof block.id !== "string" || !block.id || block.id.length > MAX_ID) return { ok: false, reason: "invalid_id" };
  if (!Number.isSafeInteger(block.schema_version) || (block.schema_version ?? 0) < 1) return { ok: false, reason: "invalid_schema_version" };
  if (block.schema_version !== 1) return { ok: false, reason: "unsupported_schema_version" };
  if (typeof block.type !== "string" || !block.type || block.type.length > 128) return { ok: false, reason: "invalid_type" };
  if (typeof block.mime_type !== "string" || !block.mime_type || block.mime_type.length > 128) return { ok: false, reason: "invalid_mime_type" };
  if (block.language !== undefined && (typeof block.language !== "string" || block.language.length > MAX_HINT)) return { ok: false, reason: "invalid_language_hint" };
  if (block.renderer_id !== undefined && (typeof block.renderer_id !== "string" || block.renderer_id.length > MAX_HINT)) return { ok: false, reason: "invalid_renderer_hint" };
  if (!("content" in block)) return { ok: false, reason: "missing_content" };
  if (block.content_ref !== undefined && (typeof block.content_ref !== "string" || !block.content_ref || block.content_ref.length > MAX_ID)) return { ok: false, reason: "invalid_content_ref" };
  if (block.content_ref && block.content !== null && block.content !== "") return { ok: false, reason: "content_and_reference_conflict" };
  let bytes: number;
  try {
    const serialized = JSON.stringify(block);
    if (typeof serialized !== "string") return { ok: false, reason: "unserializable_content" };
    bytes = new TextEncoder().encode(serialized).byteLength;
  }
  catch { return { ok: false, reason: "unserializable_content" }; }
  if (bytes > MAX_BLOCK_BYTES) return { ok: false, reason: "content_too_large" };
  if (!block.capabilities || typeof block.capabilities !== "object") return { ok: false, reason: "missing_capabilities" };
  for (const key of ["copy", "edit", "export", "preview", "execute"] as const) {
    if (typeof block.capabilities[key] !== "boolean") return { ok: false, reason: `invalid_capability_${key}` };
  }
  if (block.metadata !== undefined) {
    if (!block.metadata || typeof block.metadata !== "object" || Array.isArray(block.metadata)) return { ok: false, reason: "invalid_metadata" };
    for (const [key, value] of Object.entries(block.metadata)) {
      if (!METADATA_KEYS.has(key)) return { ok: false, reason: "unknown_metadata_field" };
      if (typeof value !== "string" || value.length > MAX_METADATA_VALUE) return { ok: false, reason: "invalid_metadata_value" };
    }
  }
  return { ok: true, block: block as LumiContentBlock };
}
