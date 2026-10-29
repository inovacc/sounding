// The agent's session in the Lumi panel (Lumi spec 14 §4.10, R-14.70): every step an external
// agent's MCP command took inside Sounding, as it happens, from the host's own events — its request
// to pair, with the eight-digit code the person reads to it (or refuses here), each tool Lumi ran
// for it and how it ended — and the agents already paired, which the person can forget. Names
// carry the principal kind ("agente:"). Follow, on by default, moves the window to what a call reads.
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { AgentMark } from "./agentMarks";

export interface AgentStep {
  session: string;
  agent: string;
  kind:
    | "pair"
    | "paired"
    | "wrong_code"
    | "refused"
    | "expired"
    | "resumed"
    | "call"
    | "result"
    | "error"
    | "closed"
    | "session_message"
    | "session_granted"
    | "session_ignored"
    | "session_work"
    | "session_reply"
    | "session_error"
    | "session_status";
  pairing?: string;
  code?: string;
  seconds?: number;
  /** When the code stops being valid, in ms since the epoch (set by the window on arrival). */
  until?: number;
  tries_left?: number;
  call?: string;
  tool?: string;
  label?: string;
  follow?: { repo_id: number; tab: string } | null;
  bytes?: number;
  truncated?: boolean;
  message?: string;
  /** A coding-assistant session of this machine (Lumi spec 14 section 4.13): its project folder, its text. */
  project?: string;
  text?: string;
  granted?: boolean;
  unknown?: boolean;
  /** Arrived while Lumi had no PIN or was locked (spec/19 R-19.144): not held, not acted on, answered `peer.refused`. */
  refused?: boolean;
  status?: unknown;
  done?: number;
  total?: number;
}

export interface SessionGrant {
  session: string;
  name: string;
  until: number;
}

export interface PairedAgent {
  agent: string;
  token_sha256: string;
  created_at: number;
  last_seen: number;
}

function size(bytes: number) {
  return bytes < 1024 ? `${bytes} bytes` : `${Math.round(bytes / 102.4) / 10} KB`;
}

/** Granting a session asks Lumi's PIN, typed here in Sounding's own window (spec/19 R-19.124); the field is cleared
 * after each try and the PIN is never shown back. */
function GrantForm({ session, onGrant }: { session: string; onGrant: (session: string, hours: number, pin: string) => Promise<string | null> }) {
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState("");
  const grant = async (hours: number) => {
    const typed = pin;
    setPin("");
    setBusy(true);
    setFailed((await onGrant(session, hours, typed)) ?? "");
    setBusy(false);
  };
  return (
    <>
      <input
        className="pin-field"
        type="password"
        inputMode="numeric"
        autoComplete="off"
        aria-label="PIN de Lumi para dar el permiso"
        placeholder="PIN"
        value={pin}
        disabled={busy}
        onChange={(e) => setPin(e.target.value.replace(/\D/g, "").slice(0, 12))}
      />
      <button className="btn btn-sm t-button-sm" type="button" disabled={busy || pin.length < 6} onClick={() => void grant(1)}>
        Permitir 1 h
      </button>
      <button className="btn btn-sm t-button-sm" type="button" disabled={busy || pin.length < 6} onClick={() => void grant(8)}>
        Permitir 8 h
      </button>
      {failed && (
        <span className="err" role="alert">
          {failed}
        </span>
      )}
    </>
  );
}

const time = (ms: number) => new Date(ms).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" });
const day = (secs: number) => new Date(secs * 1000).toLocaleDateString("es", { day: "numeric", month: "short", year: "numeric" });

export function AgentSession({
  steps,
  peers,
  follow,
  onFollow,
  onClear,
  onForget,
  grants,
  onGrant,
  onIgnore,
  onRevoke,
}: {
  steps: AgentStep[];
  peers: PairedAgent[];
  grants: SessionGrant[];
  /** Resolves to the refusal in the person's words, or null when granted. */
  onGrant: (session: string, hours: number, pin: string) => Promise<string | null>;
  onIgnore: (message: string) => void;
  onRevoke: (session: string) => void;
  follow: boolean;
  onFollow: (on: boolean) => void;
  onClear: () => void;
  onForget: (tokenSha256: string) => void;
}) {
  const ended = new Set(steps.filter((s) => s.kind === "paired" || s.kind === "refused" || s.kind === "expired").map((s) => s.pairing));
  const open = new Set(steps.filter((s) => s.kind === "paired" || s.kind === "resumed").map((s) => s.session));
  for (const s of steps) if (s.kind === "closed") open.delete(s.session);
  const pendingCalls = new Map<string, AgentStep>();
  for (const s of steps) {
    if (s.kind === "call" && s.call) pendingCalls.set(s.call, s);
    if ((s.kind === "result" || s.kind === "error") && s.call) pendingCalls.delete(s.call);
  }
  const activeCall = [...pendingCalls.values()].at(-1);
  // A held session message stays answerable until its session is granted or the message ignored.
  const settled = new Set(steps.filter((s) => s.kind === "session_ignored").map((s) => s.message));
  const grantedSessions = new Set(steps.filter((s) => s.kind === "session_granted").map((s) => s.session));
  const lastWork = new Map<string, number>();
  steps.forEach((s, i) => {
    if (s.kind === "session_work") lastWork.set(s.session, i);
  });
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    list.current?.scrollTo({ top: list.current.scrollHeight });
  }, [steps.length]);
  return (
    <section className="agent-session" aria-label="Sesión de agente" aria-live="polite">
      <div className="agent-head">
        <span className="t-label text">Sesión de agente{open.size > 0 ? " · conectada" : ""}</span>
        <label className="t-body-sm muted check">
          <input type="checkbox" checked={follow} onChange={(e) => onFollow(e.target.checked)} /> Seguir
        </label>
        {steps.length > 0 && (
          <button className="btn btn-sm t-button-sm" type="button" onClick={onClear}>
            Limpiar
          </button>
        )}
      </div>
      {activeCall && (
        <div className="agent-live-call t-body-sm" role="status" aria-live="polite">
          <span className="agent-live-dot" aria-hidden="true" />
          <span className="agent-live-label t-label">Llamada de agente</span>
          <span className="agent-live-detail">
            <strong>
              <AgentMark name={activeCall.agent} /> agente: {activeCall.agent}
            </strong>{" "}
            está usando {activeCall.label ?? "una herramienta"}
          </span>
        </div>
      )}
      <div className="agent-steps" ref={list}>
        {steps.map((s, i) => {
          const waiting = s.kind === "pair" && !ended.has(s.pairing) && (s.until ?? 0) > Date.now();
          return (
            <div key={i} className={`agent-step ${s.kind}${s.call && pendingCalls.has(s.call) ? " active" : ""} t-body-sm`}>
              {s.kind === "pair" && (
                <>
                  <span className="text">
                    <strong><AgentMark name={s.agent} /> agente: {s.agent}</strong> <span className="muted">(no verificado)</span> pide emparejarse con Sounding. Si lo pediste tú, léele este código:
                  </span>
                  {waiting ? (
                    <span className="agent-pair">
                      <span className="agent-code" aria-label={`Código ${s.code?.split("").join(" ")}`}>
                        {s.code}
                      </span>
                      <span className="muted">Vale hasta las {time(s.until ?? 0)}.</span>
                      <button className="btn btn-sm t-button-sm" type="button" onClick={() => void invoke("agent_refuse", { pairing: s.pairing })}>
                        Rechazar
                      </button>
                    </span>
                  ) : (
                    <span className="muted">Este código ya no vale.</span>
                  )}
                  <span className="muted">
                    Emparejado, podrá leer los repositorios del índice (historial, cambios, búsqueda, métricas, hallazgos, esfuerzo), preguntar a Lumi y
                    mover la ventana; no puede cambiar nada. El emparejamiento dura hasta que lo olvides.
                  </span>
                </>
              )}
              {s.kind === "paired" && <span className="muted"><AgentMark name={s.agent} /> agente: {s.agent} presentó el código: queda emparejado con Sounding.</span>}
              {s.kind === "wrong_code" && (
                <span className="err">
                  <AgentMark name={s.agent} /> agente: {s.agent} presentó un código equivocado; le quedan {s.tries_left} intentos.
                </span>
              )}
              {s.kind === "refused" && <span className="muted">Rechazaste a <AgentMark name={s.agent} /> agente: {s.agent}.</span>}
              {s.kind === "expired" && <span className="muted">El código de <AgentMark name={s.agent} /> agente: {s.agent} dejó de valer (caducó o hubo demasiados intentos).</span>}
              {s.kind === "resumed" && <span className="muted"><AgentMark name={s.agent} /> agente: {s.agent} se conectó (emparejado).</span>}
              {s.kind === "call" && (
                <span className="text">
                  <span className="agent-call-tag t-label">LLAMADA</span>
                  <strong><AgentMark name={s.agent} /> agente: {s.agent}</strong> → {s.label}
                </span>
              )}
              {s.kind === "result" && (
                <span className="text">
                  <strong>Lumi</strong> → respondió {size(s.bytes ?? 0)}{s.truncated ? " (demasiado grande: no se envió)" : ""}
                </span>
              )}
              {s.kind === "error" && (
                <span className="err">
                  <strong>Lumi</strong> → no pudo: {s.message}
                </span>
              )}
              {s.kind === "closed" && <span className="muted"><AgentMark name={s.agent} /> agente: {s.agent} se desconectó.</span>}
              {s.kind === "session_message" && (
                <>
                  <span className="text">
                    <strong>
                      <AgentMark name={s.agent} session={!s.unknown} /> sesión: {s.agent || "desconocida"}
                    </strong>
                    <span className="muted"> (no verificada)</span>
                    {s.project ? <span className="muted"> ({s.project})</span> : null} escribe a Lumi:
                  </span>
                  <span className="session-text">{s.text}</span>
                  {s.unknown ? (
                    <span className="muted">No está en el registro de sesiones de este equipo: Lumi no hace nada con este mensaje.</span>
                  ) : s.refused ? (
                    <span className="muted">
                      Llegó con Lumi sin PIN o bloqueado: no hace nada con este mensaje, no lo guarda y responde «rechazado».
                    </span>
                  ) : s.granted ? (
                    <span className="muted">Tiene permiso: Lumi lo hace y le responde.</span>
                  ) : settled.has(s.message) ? (
                    <span className="muted">Ignorado.</span>
                  ) : grantedSessions.has(s.session) ? (
                    <span className="muted">Le diste permiso: Lumi lo hace y le responde.</span>
                  ) : (
                    <span className="agent-pair">
                      <span className="muted">
                        Lumi no hará nada hasta que lo permitas con tu PIN. El permiso deja a esta sesión pedir a Lumi y recibir sus
                        respuestas; puedes revocarlo.
                      </span>
                      <GrantForm session={s.session} onGrant={onGrant} />
                      <button className="btn btn-sm t-button-sm" type="button" onClick={() => s.message && onIgnore(s.message)}>
                        Ignorar
                      </button>
                    </span>
                  )}
                </>
              )}
              {s.kind === "session_granted" && (
                <span className="muted">
                  <AgentMark name={s.agent} session /> sesión: {s.agent} puede pedir a Lumi hasta las {time((s.until ?? 0) * 1000)}.
                </span>
              )}
              {s.kind === "session_work" && lastWork.get(s.session) === i && (
                <span className="text">
                  <strong>Lumi</strong> → {s.label}
                </span>
              )}
              {s.kind === "session_reply" && (
                <details className="text">
                  <summary>
                    <strong>Lumi</strong> → respondió a <AgentMark name={s.agent} session /> sesión: {s.agent} ({size(s.bytes ?? 0)})
                  </summary>
                  <span className="session-text">{s.text}</span>
                </details>
              )}
              {s.kind === "session_error" && (
                <span className="err">
                  <strong>Lumi</strong> → no pudo responder a <AgentMark name={s.agent} session /> sesión: {s.agent}: {s.message}
                </span>
              )}
              {s.kind === "session_status" && <span className="muted"><AgentMark name={s.agent} session /> sesión: {s.agent || "?"} avisa: {s.label}</span>}
            </div>
          );
        })}
      </div>
      {grants.length > 0 && (
        <div className="agent-peers" aria-label="Sesiones con permiso">
          <span className="t-label text">Sesiones con permiso</span>
          {grants.map((g) => (
            <div key={g.session} className="agent-peer t-body-sm">
              <span className="text">
                <AgentMark name={g.name} session /> sesión: {g.name}
              </span>
              <span className="muted">no verificada · hasta las {time(g.until * 1000)}</span>
              <button className="btn btn-sm t-button-sm" type="button" onClick={() => onRevoke(g.session)}>
                Revocar
              </button>
            </div>
          ))}
        </div>
      )}
      {peers.length > 0 && (
        <div className="agent-peers" aria-label="Agentes emparejados">
          <span className="t-label text">Agentes emparejados</span>
          {peers.map((p) => (
            <div key={p.token_sha256} className="agent-peer t-body-sm">
              <span className="text">
                <AgentMark name={p.agent} /> agente: {p.agent}
              </span>
              <span className="muted">
                no verificado · desde {day(p.created_at)} · último uso {day(p.last_seen)}
              </span>
              <button className="btn btn-sm t-button-sm" type="button" onClick={() => onForget(p.token_sha256)}>
                Olvidar
              </button>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
