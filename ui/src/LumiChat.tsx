// Lumi's conversation and composer (the Lumi panel's body below its header). The questions go to the
// operator's AI platform with a summary of the chosen repository; the conversation lives in this panel
// only, and "Nueva conversación" (a new key from App) starts an empty one. An image (a screen
// capture, a dropped or a pasted file) rides with the next question only and is never kept.
import { Fragment, useCallback, useEffect, useRef, useState, type ClipboardEvent, type FormEvent } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { api, errorText, type LumiImage, type LumiTurn, type UploadRow } from "./api";
import { MessageActions } from "panel";
import { AgentStepView, stepContext, type AgentStep, type StepHandlers } from "./AgentSession";
import { AgentIcon } from "./icons";
import { LumiMarkdown } from "./LumiMarkdown";
import { addAgentSteps, addPersonNote, ensureMessageIds, forPlatformAsk, sessionWorking, type Item } from "./agentConversation";
import { CameraIcon, MicIcon } from "./icons";
import { useVoice } from "./useVoice";
import { helpRows, listFor, parseCommand, unknownCommandWords, type Command, type NoteRow } from "./lumiCommands";

const MAX_CHARS = 4000;
type SetupState = "idle" | "verifying" | "stored" | "stored_for_session" | "rejected" | "no_connection" | "audit_failed" | "unreachable" | "malformed";

async function copyMessage(turn: LumiTurn): Promise<void> {
  const sections: string[] = [];
  if (turn.content) sections.push(turn.content);
  for (const block of turn.content_blocks ?? []) {
    if (block.content_ref) {
      const artifact = await api.lumiArtifactRead(block.content_ref);
      sections.push(artifact.content);
    } else if (typeof block.content === "string") {
      sections.push(block.content);
    } else if (block.content !== null && block.content !== undefined) {
      sections.push(JSON.stringify(block.content));
    }
  }
  await navigator.clipboard.writeText(sections.join("\n\n"));
}

/** A command's text shown whole, scrolling in its own box, with a button that copies it (the /doctor diagnosis).
 *  Proven in the live WebView on 2026-12-04 before it was written: a `pre` appended to a `.lumi-note` read
 *  256 px high with its own scroll, and `navigator.clipboard.writeText` copied the 346 characters. */
function NoteBlock({ text }: { text: string }) {
  const [copied, setCopied] = useState<"" | "ok" | "failed">("");
  return (
    <>
      <pre className="lumi-note-block t-code">{text}</pre>
      <button
        type="button"
        className="btn btn-sm t-button-sm"
        onClick={() => navigator.clipboard.writeText(text).then(() => setCopied("ok"), () => setCopied("failed"))}
      >
        {copied === "ok" ? "Diagnóstico copiado" : copied === "failed" ? "No se pudo copiar" : "Copiar diagnóstico"}
      </button>
    </>
  );
}

/** Conversations saved before 2026-11-13 carry "contexto actualizado" lines; they are dropped when read back. */
function withoutContextNotes(items: Item[]): Item[] {
  return items.filter((t) => !(t.role === "activity" && "content" in t && typeof t.content === "string" && t.content.includes("contexto actualizado")));
}

export function LumiChat({ agentSteps, agentHandlers, repoId, currentView, onSelectRepository, onShowOrganization, prefillPrompt, onPromptPrefilled, onNewConversation, onSlashCommand }: { agentSteps?: AgentStep[]; agentHandlers?: StepHandlers; onNewConversation?: () => void; onSlashCommand?: (name: string, args: string) => Promise<string>; repoId: number | null; currentView: string; onSelectRepository?: (repoId: number) => void; onShowOrganization?: (owner: string) => void; prefillPrompt?: string | null; onPromptPrefilled?: () => void }) {
  type ChatItem = Item;
  const [conversationId, setConversationId] = useState(() => sessionStorage.getItem("sounding.lumi.conversation-id") ?? "0");
  const conversationKey = `sounding.lumi.conversation.${conversationId}`;
  const [turns, setTurns] = useState<ChatItem[]>(() => {
    try { return ensureMessageIds(withoutContextNotes(JSON.parse(localStorage.getItem(conversationKey) ?? "[]") as ChatItem[]), conversationId); } catch { return []; }
  });
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [setupState, setSetupState] = useState<SetupState>("idle");
  const [sessionOnly, setSessionOnly] = useState(false);
  const keyInput = useRef<HTMLInputElement>(null);
  const [image, setImage] = useState<LumiImage | null>(null);
  const [capturing, setCapturing] = useState(false);
  const [historyItems, setHistoryItems] = useState<{ id: string; preview: string; count: number }[] | null>(null);
  const [uploads, setUploads] = useState<UploadRow[] | string | null>(null);
  const end = useRef<HTMLDivElement>(null);
  // H-081: what an action command answered (R-13.34), never stored with the conversation; the list typed "/" opens
  // (R-13.33) and its highlighted row; "/setup" showing the key form while a key is already stored.
  const [notes, setNotes] = useState<NoteRow[][]>([]);
  const [cmdIndex, setCmdIndex] = useState(0);
  const [listClosed, setListClosed] = useState(false);
  const [showSetup, setShowSetup] = useState(false);
  // An agent session is a conversation in this same list (Lumi spec 13 section 4): its steps enter as they arrive.
  const seenSteps = useRef(new Set<AgentStep>());
  const steps = agentSteps ?? [];
  useEffect(() => {
    setTurns((items) => addAgentSteps(items, steps, seenSteps.current));
  }, [steps]);
  const working = sessionWorking(steps);
  const context = stepContext(steps);
  useEffect(() => {
    if (!prefillPrompt) return;
    setDraft(prefillPrompt.slice(0, MAX_CHARS));
    setError(null);
    onPromptPrefilled?.();
  }, [prefillPrompt, onPromptPrefilled]);
  // Operator, 2026-11-13: moving between tabs or repositories is not news for the conversation; the header above the
  // chat already names the repository and the commit Lumi reads, so no "contexto actualizado" line is added.
  useEffect(() => { localStorage.setItem(conversationKey, JSON.stringify(turns.filter((t) => t.role !== "agent_step").slice(-200))); }, [conversationKey, turns]);
  useEffect(() => {
    const startNew = () => { setTurns([]); };
    const restoreHistory = () => {
      const keys = Object.keys(localStorage).filter((key) => key.startsWith("sounding.lumi.conversation."));
      const items = keys.map((key) => {
        try {
          const saved = JSON.parse(localStorage.getItem(key) ?? "[]") as ChatItem[];
          const lastUser = [...saved].reverse().find((turn) => turn.role === "user");
          return { id: key.slice("sounding.lumi.conversation.".length), preview: lastUser && "content" in lastUser ? lastUser.content : "Conversación vacía", count: saved.filter((turn) => turn.role !== "activity").length };
        } catch { return null; }
      }).filter((item): item is { id: string; preview: string; count: number } => item !== null).sort((a, b) => b.id.localeCompare(a.id));
      setHistoryItems(items);
    };
    const showUploads = () => { api.uploadRows(50).then(setUploads, (e) => setUploads(errorText(e))); };
    window.addEventListener("sounding:lumi-new", startNew);
    window.addEventListener("sounding:lumi-history", restoreHistory);
    window.addEventListener("sounding:lumi-uploads", showUploads);
    return () => {
      window.removeEventListener("sounding:lumi-new", startNew);
      window.removeEventListener("sounding:lumi-history", restoreHistory);
      window.removeEventListener("sounding:lumi-uploads", showUploads);
    };
  }, [conversationKey]);
  const voice = useVoice(useCallback((text: string) => setDraft((d) => (d.trim() ? `${d.trimEnd()} ${text}` : text).slice(0, MAX_CHARS)), []));
  // the app announces every change of the key in use (taken for the session, stored, dropped after a 401)
  useEffect(() => {
    let live = true;
    let unlisten: (() => void) | undefined;
    const read = () => {
      api.lumiStatus().then((present) => live && setConfigured(present), () => undefined);
      api.lumiKeySessionOnly().then((only) => live && setSessionOnly(only), () => undefined);
    };
    listen("lumi-key-state", read).then((u) => (live ? (unlisten = u) : u()));
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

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
    api.lumiKeySessionOnly().then(setSessionOnly, () => setSessionOnly(false));
  }, []);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [turns, busy]);

  const question = draft.trim();
  const commandDraft = question.length > 0 && parseCommand(question).kind !== "send";
  const canSend = (configured === true || working !== null || commandDraft) && !busy && voice.status === "idle" && question.length > 0 && question.length <= MAX_CHARS;
  const commands: Command[] = listClosed ? [] : listFor(draft);
  const highlighted = Math.min(cmdIndex, Math.max(commands.length - 1, 0));

  function note(rows: NoteRow[]) {
    setNotes((n) => [...n, rows].slice(-10));
  }

  /** The action commands of the registry (lumiCommands.ts): they act here and send nothing to the platform. */
  async function runCommand(name: string, args: string) {
    if (name === "help") {
      const word = args.split(/\s+/)[0] ?? "";
      return note(helpRows(word || undefined) ?? [{ command: "", line: unknownCommandWords(word.replace(/^\//, "")) }]);
    }
    if (name === "new") return onNewConversation ? onNewConversation() : setTurns([]);
    if (name === "setup") { setShowSetup(true); return; }
    if (name === "doctor") {
      try {
        const r = await api.lumiCheckPlatform();
        const rows: NoteRow[] = [{ command: "/doctor", line: `Conexión con la plataforma: ${r.detail}` }];
        if (r.diagnosis) rows.push({ command: "", line: "Diagnóstico sin claves; incluye direcciones IP y la configuración del proxy de este equipo, revísalo antes de compartirlo:", block: r.diagnosis });
        return note(rows);
      } catch (e) {
        return note([{ command: "/doctor", line: `No se pudo comprobar la conexión: ${errorText(e)}` }]);
      }
    }
    if (onSlashCommand) {
      const output = await onSlashCommand(name, args);
      if (output) note(output.split("\n").map((line, index) => ({ command: index === 0 ? `/${name}` : "", line })));
    }
  }

  function complete(c: Command | undefined) {
    if (!c) return;
    setDraft(`/${c.name} `);
    setListClosed(true);
  }

  async function submitPlatformKey(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const field = keyInput.current;
    if (!field || setupState === "verifying") return;
    const key = field.value;
    field.value = "";
    setSetupState("verifying");
    try {
      const result = await api.lumiConfigureKey(key);
      if (result === "stored" || result === "stored_for_session") {
        const present = await api.lumiStatus().catch(() => false);
        setConfigured(present);
        setSetupState(present ? result : "unreachable");
        setSessionOnly(present && result === "stored_for_session");
        if (present) setShowSetup(false);
      } else {
        setSetupState(result);
        if (result === "rejected") {
          // a rejected key that was the session's is dropped by the app: read both states again
          api.lumiKeySessionOnly().then(setSessionOnly, () => setSessionOnly(false));
          api.lumiStatus().then(setConfigured, () => setConfigured(false));
        }
      }
    } catch {
      setSetupState("unreachable");
    } finally {
      field.value = "";
    }
  }

  async function send() {
    if (!canSend) return;
    // H-081 (R-13.29): a "/command" is Sounding's, never the model's.
    const parsed = parseCommand(question);
    if (parsed.kind !== "send") {
      setDraft("");
      return parsed.kind === "unknown" ? note([{ command: "", line: unknownCommandWords(parsed.name) }]) : await runCommand(parsed.name, parsed.args);
    }
    if (working && image === null) {
      // The session is working: the person's note enters its conversation, and Lumi's next turn for that session
      // receives it. Nothing reaches the platform model or the external agent from here.
      const text = parsed.text;
      setDraft("");
      setError(null);
      try {
        await invoke("session_interject", { session: working.session, text });
        setTurns((items) => addPersonNote(items, working.session, working.name, text));
      } catch (e) {
        setError(errorText(e));
      }
      return;
    }
    const sent = image;
    const next: ChatItem[] = [...turns, { id: crypto.randomUUID(), role: "user", content: parsed.text, attached: sent !== null }];
    const history = forPlatformAsk(next);
    setTurns(next);
    setDraft("");
    setImage(null);
    setError(null);
    setBusy(true);
    try {
      const a = await api.lumiAsk(repoId, history, sent, currentView);
      if (a.selected_repo_id !== undefined) onSelectRepository?.(a.selected_repo_id);
      if (a.organization_view) onShowOrganization?.(a.organization_view);
      const activity: ChatItem[] = (a.activities ?? []).map((content) => ({ role: "activity", content, at: Date.now() }));
      if (a.activities?.includes("Lumi analizó el mapa local del repositorio")) {
        window.dispatchEvent(new Event("sounding:knowledge-map-updated"));
      }
      if (a.organization_view) activity.push({ role: "activity", content: `Lumi · abrió la organización @${a.organization_view}`, at: Date.now() });
      if (a.selected_repo_id !== undefined) activity.push({ role: "activity", content: `Lumi · seleccionó el repositorio #${a.selected_repo_id}`, at: Date.now() });
      setTurns((items) => [...items, ...activity, { id: crypto.randomUUID(), role: "assistant", content: a.cut_short ? `${a.text}\n\n(Respuesta recortada por longitud.)` : a.text, ...(a.content_blocks ? { content_blocks: a.content_blocks } : {}) }]);
    } catch (e) {
      setError(errorText(e));
    } finally {
      // the app drops a session key the platform rejected, and may have taken one meanwhile
      api.lumiKeySessionOnly().then(setSessionOnly, () => undefined);
      api.lumiStatus().then(setConfigured, () => undefined);
      setBusy(false);
    }
  }

  return (
    <>
      <div className="lumi-messages" aria-live="polite">
        {historyItems && <div className="lumi-history-list" aria-label="Conversaciones guardadas">
          <span className="t-label muted">Historial local</span>
          {historyItems.length === 0 ? <span className="t-body-sm muted">Aún no hay conversaciones guardadas.</span> : historyItems.map((item) => (
            <button key={item.id} className="btn btn-sm t-body-sm lumi-history-item" type="button" onClick={() => {
              sessionStorage.setItem("sounding.lumi.conversation-id", item.id);
              setConversationId(item.id);
              try { setTurns(ensureMessageIds(withoutContextNotes(JSON.parse(localStorage.getItem(`sounding.lumi.conversation.${item.id}`) ?? "[]") as ChatItem[]), item.id)); } catch { setTurns([]); }
              setHistoryItems(null);
            }}>
              <span>{item.preview}</span><span className="muted">{item.count} mensajes</span>
            </button>
          ))}
          <button className="btn btn-sm t-button-sm" type="button" onClick={() => setHistoryItems(null)}>Cerrar historial</button>
        </div>}
        {uploads !== null && <div className="lumi-history-list lumi-uploads" aria-label="Envíos a la plataforma y a agentes">
          <span className="t-label muted">Envíos a la plataforma y a agentes</span>
          <span className="t-body-sm muted">Cada petición a la plataforma y cada respuesta a un agente emparejado quedan registradas antes de salir: tamaño, huella SHA-256 y tipos de datos, nunca el contenido.</span>
          {typeof uploads === "string" ? <span className="t-body-sm" role="alert">{uploads}</span>
            : uploads.length === 0 ? <span className="t-body-sm muted">Aún no se ha enviado nada.</span>
            : uploads.map((u) => (
              <div key={u.id} className="lumi-upload-row t-body-sm" data-upload-id={u.id}>
                <span>{new Date(u.at).toLocaleString("es")} · <code className="t-code">{u.route}</code> · {u.provider === "peer" ? `respuesta al agente ${u.model}` : u.model}</span>
                <span className="muted">{(u.bytes / 1024).toFixed(1)} KiB · {u.kinds || "sin tipos"} · {u.status === "committed" ? "en curso" : `${u.outcome ?? "?"}${u.duration_ms === null ? "" : ` en ${(u.duration_ms / 1000).toFixed(1)} s`}`} · <span title={u.sha256}>{u.sha256.slice(0, 12)}</span></span>
              </div>
            ))}
          <button className="btn btn-sm t-button-sm" type="button" onClick={() => setUploads(null)}>Cerrar envíos</button>
        </div>}
        {sessionOnly && (
          <p className="t-body-sm err" role="alert">
            La plataforma aceptó la clave, pero este equipo no permitió guardarla en el Administrador de credenciales de Windows.
            Puedes trabajar ahora; tendrás que escribirla de nuevo cada vez que abras Sounding. El fallo quedó anotado en
            incidents.jsonl, en la carpeta de datos de Sounding, para que lo reportes.
          </p>
        )}
        {(configured === false || showSetup) && (
          <section className="lumi-setup-card" aria-labelledby="lumi-setup-title">
            <h3 id="lumi-setup-title" className="t-title">No se detectó una clave de plataforma</h3>
            <p className="t-body-sm">
              Obtén una clave en la consola de la plataforma. Abre <span className="lumi-platform-url">https://platform.inovacc.dev</span>,
              entra en “AI services” / “Serviços de IA” y elige “Create service” / “Criar serviço”.
              Activa las capacidades “Chat” y “Knowledge” / “Conhecimento”. Copia la clave cuando aparezca: el secreto se muestra una sola vez.
            </p>
            <p className="t-body-sm muted">
              La comprobación envía una solicitud sin modelo ni mensajes. La clave se guarda en el Administrador de credenciales de Windows solo después de aceptarla.
            </p>
            <form className="lumi-setup-form" onSubmit={(event) => void submitPlatformKey(event)}>
              <label className="t-label" htmlFor="lumi-platform-key">Clave de plataforma</label>
              <input
                ref={keyInput}
                id="lumi-platform-key"
                className="lumi-setup-input t-body"
                type="password"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                aria-label="Clave de plataforma"
                disabled={setupState === "verifying"}
              />
              {setupState === "verifying" && <p className="t-body-sm muted" role="status">Verificando la clave…</p>}
              {setupState === "rejected" && <p className="t-body-sm err" role="alert">La plataforma rechazó la clave. Comprueba que la copiaste correctamente e inténtalo de nuevo.</p>}
              {setupState === "malformed" && <p className="t-body-sm err" role="alert">El formato de la clave no es válido. Revísala e inténtalo de nuevo.</p>}
              {setupState === "no_connection" && <p className="t-body-sm err" role="alert">No hay conexión con la plataforma desde este equipo. La clave no se envió ni se guardó. Revisa la red, la VPN o el software de seguridad e inténtalo de nuevo.</p>}
              {setupState === "audit_failed" && <p className="t-body-sm err" role="alert">Sounding no pudo anotar el envío en su índice local, así que no envió nada. La clave no se guardó. El fallo quedó anotado en incidents.jsonl, en la carpeta de datos de Sounding.</p>}
              {setupState === "unreachable" && <p className="t-body-sm err" role="alert">No se pudo comprobar la clave. No se guardó; puedes volver a intentarlo. El detalle quedó anotado en incidents.jsonl, en la carpeta de datos de Sounding.</p>}
              <button className="btn btn-sm btn-accent t-button-sm" type="submit" disabled={setupState === "verifying"}>
                {setupState === "verifying" ? "Verificando…" : "Verificar y guardar"}
              </button>
            </form>
          </section>
        )}
        {setupState === "stored" && configured === true && (
          <div className="lumi-setup-card t-body-sm" role="status">
            La clave se guardó en el Administrador de credenciales. Ya puedes hablar con Lumi.
          </div>
        )}
        {turns.map((t, i) =>
          t.role === "agent_step" ? (
            agentHandlers ? <AgentStepView key={i} s={t.step} ctx={context} handlers={agentHandlers} /> : null
          ) : (
            <div key={t.role === "user" || t.role === "assistant" ? t.id ?? `legacy-${conversationId}-${i}` : i} className={`lumi-msg ${t.role} t-body`} data-party={t.role === "user" ? "person" : t.role === "assistant" ? "lumi" : "activity"}>
              {t.role === "user" && t.via && (
                <span className="agent-bubble-label t-label">
                  <strong>Tú</strong>
                  <span className="muted"> a la sesión: {t.via}</span>
                </span>
              )}
              {t.role === "assistant" || t.role === "user" ? <LumiMarkdown
                text={t.content}
                blocks={t.content_blocks}
                conversationId={conversationId}
                messageId={t.id ?? `legacy-${conversationId}-${i}`}
                author={t.role}
                onArtifactSaved={(block) => setTurns((items) => items.map((item) => {
                  if ((item.role !== "assistant" && item.role !== "user") || item.id !== t.id) return item;
                  const blocks = item.content_blocks ?? [];
                  return blocks.some((existing) => existing.id === block.id)
                    ? item
                    : { ...item, content_blocks: [...blocks, block] };
                }))}
              /> : t.content}
              {(t.role === "assistant" || t.role === "user") && <MessageActions locale="es" onCopy={() => copyMessage(t)} />}
              {"attached" in t && t.attached && <span className="t-body-sm muted lumi-attached">Con una imagen (no se guarda)</span>}
            </div>
          ),
        )}
        {working && (
          <div className="lumi-msg activity" role="status">
            <AgentIcon size={12} /> Lumi trabaja para la sesión «{working.name}» · lo que escribas entra en su conversación y Lumi lo tendrá en su próximo turno
          </div>
        )}
        {notes.map((rows, i) => (
          <div key={`note-${i}`} className="lumi-note" role="note">
            <span className="t-label muted">Sounding</span>
            {rows.map((r, j) => (
              <Fragment key={j}>
                <div className="lumi-note-row t-body-sm">
                  {r.command && <code className="t-code">{r.command}</code>}
                  <span className="muted">{r.line}</span>
                </div>
                {/* keyed by its text: a note shifted into this position by the ten-note cap starts with its own copy state */}
                {r.block && <NoteBlock key={r.block} text={r.block} />}
              </Fragment>
            ))}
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
        {commands.length > 0 && (
          <div className="lumi-cmds" id="lumi-cmds" role="listbox" aria-label="Comandos">
            {commands.map((c, i) => (
              <div
                key={c.name}
                id={`lumi-cmd-${c.name}`}
                className="lumi-cmd t-body-sm"
                role="option"
                aria-selected={i === highlighted}
                onMouseDown={(e) => { e.preventDefault(); complete(c); }}
              >
                <code className="t-code">/{c.name}</code>
                <span className="muted">{c.line}</span>
              </div>
            ))}
          </div>
        )}
        <textarea
          id="lumi-message"
          name="message"
          className="t-body lumi-input"
          placeholder={working ? `Escribe a la sesión «${working.name}»…` : "Pregunta o pide un análisis… (/help, los comandos)"}
          aria-label="Mensaje para Lumi"
          role="combobox"
          aria-autocomplete="list"
          aria-controls="lumi-cmds"
          aria-expanded={commands.length > 0}
          aria-activedescendant={commands.length > 0 ? `lumi-cmd-${commands[highlighted].name}` : undefined}
          value={draft}
          maxLength={MAX_CHARS}
          onChange={(e) => { setDraft(e.target.value); setCmdIndex(0); setListClosed(false); }}
          onBlur={() => setListClosed(true)}
          onPaste={paste}
          onKeyDown={(e) => {
            if (commands.length > 0) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const n = commands.length;
                setCmdIndex((highlighted + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
                return;
              }
              if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
                e.preventDefault();
                complete(commands[highlighted]);
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                e.stopPropagation();
                setListClosed(true);
                return;
              }
            }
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
