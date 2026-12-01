import { useState } from "react";
import type { LumiContentBlock } from "./contentContracts";

type MediaKind = "image" | "audio" | "video";
type MediaCopy = { localOnly: string; invalid: string; imageAlt: string; zoom: string; zoomOut: string };

const ALLOWED_MIME: Record<MediaKind, Set<string>> = {
  image: new Set(["image/png", "image/jpeg", "image/gif", "image/webp"]),
  audio: new Set(["audio/mpeg", "audio/mp4", "audio/wav", "audio/ogg", "audio/webm"]),
  video: new Set(["video/mp4", "video/webm", "video/ogg"]),
};
const MAX_ENCODED_MEDIA = 900_000;

function localSource(content: unknown, mime: string): string | null {
  if (typeof content !== "string" || content.length === 0 || content.length > MAX_ENCODED_MEDIA) return null;
  const dataUrl = /^data:([^;,]+);base64,([A-Za-z0-9+/]*={0,2})$/.exec(content);
  const payload = dataUrl ? dataUrl[2] as string : content;
  if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(payload)) return null;
  if (dataUrl && dataUrl[1]?.toLowerCase() !== mime) return null;
  return `data:${mime};base64,${payload}`;
}

/** Local-only media display; it never fetches remote content or starts playback automatically. */
export function MediaPreview({ block, copy }: { block: LumiContentBlock; copy: MediaCopy }) {
  const kind = block.type.toLowerCase() as MediaKind;
  const mime = block.mime_type.toLowerCase().split(";", 1)[0]?.trim() ?? "";
  const filename = block.metadata?.filename;
  const alt = filename || copy.imageAlt;
  const src = ALLOWED_MIME[kind] && ALLOWED_MIME[kind].has(mime) ? localSource(block.content, mime) : null;
  const [zoomed, setZoomed] = useState(false);

  if (!src) {
    const remote = typeof block.content === "string" && /^(https?:)?\/\//i.test(block.content.trim());
    return <p className="lumi-rich-omitted" role="note">{remote ? copy.localOnly : copy.invalid}</p>;
  }

  if (kind === "image") return (
    <figure className={`lumi-rich-media lumi-rich-media--image${zoomed ? " is-zoomed" : ""}`}>
      <button type="button" className="lumi-rich-media__zoom" aria-pressed={zoomed} aria-label={zoomed ? copy.zoomOut : copy.zoom} onClick={() => setZoomed((value) => !value)}>
        <img src={src} alt={alt} loading="lazy" />
      </button>
      <figcaption>{filename ? <span>{filename}</span> : null}<span>{mime}</span></figcaption>
    </figure>
  );
  if (kind === "audio") return <figure className="lumi-rich-media"><figcaption>{filename || mime}</figcaption><audio aria-label={filename || mime} controls preload="none" src={src} /></figure>;
  return <figure className="lumi-rich-media"><figcaption>{filename || mime}</figcaption><video aria-label={filename || mime} controls preload="none" src={src} /></figure>;
}
