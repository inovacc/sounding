export function isLocalMarkdownImageSource(source: string | undefined): source is string {
  if (!source || source.length > 2_000_000) return false;
  return source.startsWith("./") || (source.startsWith("/") && !source.startsWith("//")) || /^data:image\/(png|jpeg|gif|webp);base64,/i.test(source);
}
