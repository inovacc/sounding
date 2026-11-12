// Lumi's conversation and composer (the Lumi panel's body below its header). The questions go to the
// operator's AI platform with a summary of the chosen repository; the conversation lives in this panel
// only, and "Nueva conversación" (a new key from App) starts an empty one. An image (a screen
// capture, a dropped or a pasted file) rides with the next question only and is never kept.
import { useCallback, useEffect, useRef, useState, type ClipboardEvent, type FormEvent } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { invoke } from "@tauri-apps/api/core";
import { api, errorText, type LumiImage, type UploadRow } from "./api";
import { AgentStepView, stepContext, type AgentStep, type StepHandlers } from "./AgentSession";
import { AgentIcon } from "./icons";
import { addAgentSteps, addPersonNote, forPlatformAsk, sessionWorking, type Item } from "./agentConversation";
import { CameraIcon, MicIcon } from "./icons";
import { useVoice } from "./useVoice";
import { helpRows, listFor, parseCommand, unknownCommandWords, type Command, type NoteRow } from "./lumiCommands";

const MAX_CHARS = 4000;
type SetupState = "idle" | "verifying" | "stored" | "rejected" | "unreachable" | "malformed";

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

export function LumiChat({ agentSteps, agentHandlers, repoId, currentView, onSelectRepository, onShowOrganization, prefillPrompt, onPromptPrefilled, onNewConversation }: { agentSteps?: AgentStep[]; agentHandlers?: StepHandlers; onNewConversation?: () => void; repoId: number | null; currentView: string; onSelectRepository?: (repoId: number) => void; onShowOrganization?: (owner: string) => void; prefillPrompt?: string | null; onPromptPrefilled?: () => void }) {
  type ChatItem = Item;
  const [conversationId, setConversationId] = useState(() => sessionStorage.getItem("sounding.lumi.conversation-id") ?? "0");
  const conversationKey = `sounding.lumi.conversation.${conversationId}`;
  const [turns, setTurns] = useState<ChatItem[]>(() => {
    try { return JSON.parse(localStorage.getItem(conversationKey) ?? "[]") as ChatItem[]; } catch { return []; }
  });
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [setupState, setSetupState] = useState<SetupState>("idle");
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
  const lastContext = useRef<string | null>(null);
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
  useEffect(() => {
    const context = `${currentView}|${repoId ?? "none"}`;
    if (lastContext.current !== null && lastContext.current !== context) {
      const [oldView] = lastContext.current.split("|");
      const name = repoId === null ? "sin repositorio" : `repositorio #${repoId}`;
      const movement = oldView === currentView ? `contexto actualizado: ${currentView}` : `contexto actualizado: ${oldView} → ${currentView}`;
      setTurns((items) => [...items, { role: "activity", content: `Lumi · ${movement} · ${name}`, at: Date.now() }]);
    }
    lastContext.current = context;
  }, [currentView, repoId]);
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
  const canSend = (configured === true || working !== null) && !busy && voice.status === "idle" && question.length > 0 && question.length <= MAX_CHARS;
  const commands: Command[] = listClosed ? [] : listFor(draft);
  const highlighted = Math.min(cmdIndex, Math.max(commands.length - 1, 0));

  function note(rows: NoteRow[]) {
    setNotes((n) => [...n, rows].slice(-10));
  }

  /** The action commands of the registry (lumiCommands.ts): they act here and send nothing to the platform. */
  function runCommand(name: string, args: string) {
    if (name === "help") {
      const word = args.split(/\s+/)[0] ?? "";
      return note(helpRows(word || undefined) ?? [{ command: "", line: unknownCommandWords(word.replace(/^\//, "")) }]);
    }
    if (name === "new") return onNewConversation ? onNewConversation() : setTurns([]);
    if (name === "setup") setShowSetup(true);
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
      if (result === "stored") {
        const present = await api.lumiStatus().catch(() => false);
        setConfigured(present);
        setSetupState(present ? "stored" : "unreachable");
        if (present) setShowSetup(false);
      } else {
        setSetupState(result);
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
      return parsed.kind === "unknown" ? note([{ command: "", line: unknownCommandWords(parsed.name) }]) : runCommand(parsed.name, parsed.args);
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
    const next: ChatItem[] = [...turns, { role: "user", content: parsed.text, attached: sent !== null }];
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
      setTurns((items) => [...items, ...activity, { role: "assistant", content: a.cut_short ? `${a.text}\n\n(Respuesta recortada por longitud.)` : a.text }]);
    } catch (e) {
      setError(errorText(e));
    } finally {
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
              try { setTurns(JSON.parse(localStorage.getItem(`sounding.lumi.conversation.${item.id}`) ?? "[]") as ChatItem[]); } catch { setTurns([]); }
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
              {setupState === "unreachable" && <p className="t-body-sm err" role="alert">No se pudo comprobar la clave ahora. No se guardó; puedes volver a intentarlo.</p>}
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
            <div key={i} className={`lumi-msg ${t.role} t-body`} data-party={t.role === "user" ? "person" : t.role === "assistant" ? "lumi" : "activity"}>
              {t.role === "user" && t.via && (
                <span className="agent-bubble-label t-label">
                  <strong>Tú</strong>
                  <span className="muted"> a la sesión: {t.via}</span>
                </span>
              )}
              {t.role === "assistant" ? inline(t.content) : t.content}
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
              <div key={j} className="lumi-note-row t-body-sm">
                {r.command && <code className="t-code">{r.command}</code>}
                <span className="muted">{r.line}</span>
              </div>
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
          disabled={configured !== true && working === null}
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
