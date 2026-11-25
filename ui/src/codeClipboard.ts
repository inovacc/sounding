export type TextClipboard = Pick<Clipboard, "writeText">;

/** Write the source text verbatim; code presentation must never leak into copied content. */
export function copyCodeSource(source: string, clipboard: TextClipboard = navigator.clipboard): Promise<void> {
  return clipboard.writeText(source);
}
