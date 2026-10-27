// Lumi's conversation and composer (the Lumi panel's body below its header). The questions go to the
// operator's AI platform with a summary of the chosen repository; the conversation lives in this panel
// only, and "Nueva conversación" (a new key from App) starts an empty one. An image (a screen
// capture, a dropped or a pasted file) rides with the next question only and is never kept.
import { useCallback, useEffect, useRef, useState, type ClipboardEvent } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api, errorText, type LumiImage, type LumiTurn } from "./api";
import { CameraIcon, MicIcon } from "./icons";
import { useVoice } from "./useVoice";

const MAX_CHARS = 4000;

// The model writes light Markdown: **bold**, *italic* and `code` are shown as such, as text
// elements (never as HTML); everything else stays as written.
function inline(text: string) {
  return text.split(/(\*\*[^*\n]+\*\*|`[^`\n]+`|\*[^*\n]+\*)/g).map((part, i) => {
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) return <strong key={i}>{part.slice(2, -2)}</strong>;
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) return <code key={i} className="t-code">{part.slice(1, -1)}</code>;
    if (part.startsWith("*") && part.endsWith("*") && part.length > 2) return <em key={i}>{part.slice(1, -1)}</em>;
    return part;
  });
}

export function LumiChat({ repoId }: { repoId: number | null }) {
  const [turns, setTurns] = useState<LumiTurn[]>([]);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [image, setImage] = useState<LumiImage | null>(null);
  const [capturing, setCapturing] = useState(false);
  const end = useRef<HTMLDivElement>(null);
  const voice = useVoice(useCallback((text: string) => setDraft((d) => (d.trim() ? `${d.trimEnd()} ${text}` : text).slice(0, MAX_CHARS)), []));

  // A file dropped anywhere on the window while Lumi is open rides with the next question.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let live = true;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type !== "drop" || e.payload.paths.length === 0) return;
        setError(null);
        api.lumiReadImage(e.payload.paths[0]).then(setImage, (err) => setError(errorText(err)));
      })
      .then((u) => (live ? (unlisten = u) : u()));
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

  async function capture() {
    setCapturing(true);
    setError(null);
    try {
      setImage(await api.lumiCaptureScreen());
    } catch (e) {
      setError(errorText(e));
    } finally {
      setCapturing(false);
    }
  }

  function paste(e: ClipboardEvent<HTMLTextAreaElement>) {
    const item = [...e.clipboardData.items].find((i) => i.type === "image/png" || i.type === "image/jpeg");
    const blob = item?.getAsFile();
    if (!item || !blob) return;
    e.preventDefault();
    const reader = new FileReader();
    reader.onload = () => {
      const url = String(reader.result);
      setImage({ mime_type: item.type as LumiImage["mime_type"], data: url.slice(url.indexOf(",") + 1) });
    };
    reader.readAsDataURL(blob);
  }

  useEffect(() => {
    api.lumiStatus().then(setConfigured, () => setConfigured(false));
  }, []);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [turns, busy]);

  const question = draft.trim();
  const canSend = configured === true && !busy && voice.status === "idle" && question.length > 0 && question.length <= MAX_CHARS;

  async function send() {
    if (!canSend) return;
    const sent = image;
    const next: LumiTurn[] = [...turns, { role: "user", content: question, attached: sent !== null }];
    setTurns(next);
    setDraft("");
    setImage(null);
    setError(null);
    setBusy(true);
    try {
      const a = await api.lumiAsk(repoId, next, sent);
      setTurns([...next, { role: "assistant", content: a.cut_short ? `${a.text}\n\n(Respuesta recortada por longitud.)` : a.text }]);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <div className="lumi-messages" aria-live="polite">
        {turns.length === 0 && configured === false && (
          <p className="t-body-sm muted">
            Lumi no tiene clave de IA en este equipo: guárdala en el Administrador de credenciales de Windows (servicio sounding, usuario ai.inovacc.dev).
          </p>
        )}
        {turns.map((t, i) => (
          <div key={i} className={`lumi-msg ${t.role} t-body`}>
            {t.role === "assistant" ? inline(t.content) : t.content}
            {t.attached && <span className="t-body-sm muted lumi-attached">Con una imagen (no se guarda)</span>}
          </div>
        ))}
        {busy && <div className="lumi-msg assistant t-body muted">Lumi está pensando…</div>}
        {error && <div className="t-body-sm err">{error}</div>}
        <div ref={end} />
      </div>
      <div className="lumi-composer">
        {voice.status !== "idle" && (
          <div className="lumi-voice t-body-sm" role="status">
            <span className={`lumi-rec-dot${voice.status === "recording" ? " on" : ""}`} aria-hidden />
            <span className="text">
              {voice.status === "recording"
                ? `Grabando ${Math.floor(voice.seconds / 60)}:${String(voice.seconds % 60).padStart(2, "0")} de ${voice.maxSeconds / 60}:00 · pulsa el micrófono para terminar`
                : "Transcribiendo…"}
            </span>
            <button className="btn btn-sm t-button-sm" type="button" onClick={voice.cancel}>
              Descartar
            </button>
          </div>
        )}
        {voice.note && <div className="t-body-sm muted">{voice.note}</div>}
        {image && (
          <div className="lumi-attachment">
            <img src={`data:${image.mime_type};base64,${image.data}`} alt="Imagen que se enviará con la próxima pregunta" />
            <span className="t-body-sm muted">Va con la próxima pregunta y no se guarda.</span>
            <button className="btn btn-sm t-button-sm" type="button" onClick={() => setImage(null)}>
              Quitar
            </button>
          </div>
        )}
        <textarea
          className="t-body"
          placeholder="Pregunta o pide un análisis…"
          aria-label="Mensaje para Lumi"
          value={draft}
          maxLength={MAX_CHARS}
          disabled={configured !== true}
          onChange={(e) => setDraft(e.target.value)}
          onPaste={paste}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <div className="lumi-footer">
          <span className="t-body-sm muted">
            {draft.length} / {MAX_CHARS} · Enter envía, Shift+Enter nueva línea
          </span>
          <span className="lumi-buttons">
            <button
              className="icon-btn"
              type="button"
              aria-label="Capturar la pantalla"
              title="Capturar la pantalla (sin la ventana de Sounding). También puedes soltar o pegar una imagen."
              disabled={configured !== true || busy || capturing}
              onClick={() => void capture()}
            >
              <CameraIcon />
            </button>
            <button
              className={`icon-btn${voice.status === "recording" ? " recording" : ""}`}
              type="button"
              aria-label={voice.status === "recording" ? "Terminar de grabar" : "Dictar con el micrófono"}
              aria-pressed={voice.status === "recording"}
              title={voice.status === "recording" ? "Terminar y transcribir" : "Dictar con el micrófono (hasta un minuto)"}
              disabled={configured !== true || busy || voice.status === "transcribing"}
              onClick={() => (voice.status === "recording" ? voice.stop() : void voice.start())}
            >
              <MicIcon />
            </button>
            <button className="btn btn-sm btn-accent t-button-sm" type="button" disabled={!canSend} onClick={() => void send()}>
              Enviar
            </button>
          </span>
        </div>
      </div>
    </>
  );
}
