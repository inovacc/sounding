export type JsonCodeBlock = { code: string; source: string };

/** Pretty-print a JSON object/array for display while retaining the exact source for copying. */
export function formatJsonBlock(source: string): JsonCodeBlock | null {
  const trimmed = source.trim();
  if (!trimmed.startsWith("{") && !trimmed.startsWith("[")) return null;
  try {
    return { code: JSON.stringify(JSON.parse(trimmed), null, 2), source };
  } catch {
    return null;
  }
}
