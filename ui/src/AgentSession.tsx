// The agent's session in the Lumi panel (Lumi spec 14 §4.10, R-14.70): every step an external
// agent's MCP command took inside Sounding, as it happens, from the host's own events — its request
// to pair, with the eight-digit code the person reads to it (or refuses here), each tool Lumi ran
// for it and how it ended, each scope it asks for (approved with the PIN or refused here, spec 14 section 4.3) — the
// scope grants in force, which the person can revoke, and the agents already paired, which the person can forget. Names
// carry the principal kind ("agente:"). Follow, on by default, moves the window to what a call reads.
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { AgentMark } from "./agentMarks";
import { AgentIcon } from "./icons";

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
    | "session_status"
    | "scope_request"
    | "scope_answered";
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
  /** An agent's scope request (Lumi spec 14 section 4.3): its id, the scope, the tool, the repository of the call that
   * asked (when it named one), the reason, and how it ended. */
  request?: string;
  scope?: string;
  repository?: string | null;
  reason?: string;
  answer?: "once" | "active" | "refused" | "timeout" | "locked";
}

/** An agent's scope grant, as Sounding keeps it. */
export interface ScopeGrant {
  id: number;
  agent: string;
  scope: string;
  tool: string;
  repository: [number, string] | null;
  once: boolean;
  granted_at: number;
  expires_at: number;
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

/** The person's answer to an agent's scope request: only this once or for 1, 7 or 30 days with Lumi's PIN (spec 14
 * R-14.52), optionally only for the repository the call named; or a refusal, one press. */
function ScopeForm({
  step,
  onScope,
}: {
  step: AgentStep;
  onScope: (request: string, choice: "once" | "days" | "refuse", days: number, onlyRepository: boolean, pin: string) => Promise<string | null>;
}) {
  const [pin, setPin] = useState("");
  const [days, setDays] = useState(7);
  const [onlyRepository, setOnlyRepository] = useState(true);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState("");
  const decide = async (choice: "once" | "days" | "refuse") => {
    const typed = choice === "refuse" ? "" : pin;
    setPin("");
    setBusy(true);
    setFailed((await onScope(step.request ?? "", choice, days, onlyRepository && !!step.repository, typed)) ?? "");
    setBusy(false);
  };
  return (
    <span className="agent-pair">
      {step.repository && (
        <label className="t-body-sm muted check">
          <input type="checkbox" checked={onlyRepository} disabled={busy} onChange={(e) => setOnlyRepository(e.target.checked)} /> Solo en {step.repository}
        </label>
      )}
      <input
        className="pin-field"
        type="password"
        inputMode="numeric"
        autoComplete="off"
        aria-label="PIN de Lumi para dar el permiso al agente"
        placeholder="PIN"
        value={pin}
        disabled={busy}
        onChange={(e) => setPin(e.target.value.replace(/\D/g, "").slice(0, 12))}
      />
      <button className="btn btn-sm t-button-sm" type="button" disabled={busy || pin.length < 6} onClick={() => void decide("once")}>
        Solo esta vez
      </button>
      <select className="t-body-sm" aria-label="Días del permiso" value={days} disabled={busy} onChange={(e) => setDays(Number(e.target.value))}>
        <option value={1}>1 día</option>
        <option value={7}>7 días</option>
        <option value={30}>30 días</option>
      </select>
      <button className="btn btn-sm t-button-sm" type="button" disabled={busy || pin.length < 6} onClick={() => void decide("days")}>
        Permitir {days} {days === 1 ? "día" : "días"}
      </button>
      <button className="btn btn-sm t-button-sm" type="button" disabled={busy} onClick={() => void decide("refuse")}>
        Rechazar
      </button>
      {failed && (
        <span className="err" role="alert">
          {failed}
        </span>
      )}
    </span>
  );
}

const time = (ms: number) => new Date(ms).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" });
const day = (secs: number) => new Date(secs * 1000).toLocaleDateString("es", { day: "numeric", month: "short", year: "numeric" });

/** What every step of the list needs to know about the others (a held message answered, a call ended, ...). */
export interface StepContext {
  ended: Set<string | undefined>;
  pendingCalls: Map<string, AgentStep>;
  settled: Set<string | undefined>;
  grantedSessions: Set<string>;
  answered: Set<string | undefined>;
  lastWork: Map<string, AgentStep>;
}

export function stepContext(steps: AgentStep[]): StepContext {
  const ended = new Set(steps.filter((s) => s.kind === "paired" || s.kind === "refused" || s.kind === "expired").map((s) => s.pairing));
  const pendingCalls = new Map<string, AgentStep>();
  for (const s of steps) {
    if (s.kind === "call" && s.call) pendingCalls.set(s.call, s);
    if ((s.kind === "result" || s.kind === "error") && s.call) pendingCalls.delete(s.call);
  }
  // A held session message stays answerable until its session is granted or the message ignored.
  const settled = new Set(steps.filter((s) => s.kind === "session_ignored").map((s) => s.message));
  const grantedSessions = new Set(steps.filter((s) => s.kind === "session_granted").map((s) => s.session));
  const answered = new Set(steps.filter((s) => s.kind === "scope_answered").map((s) => s.request));
  const lastWork = new Map<string, AgentStep>();
  for (const s of steps) if (s.kind === "session_work") lastWork.set(s.session, s);
  return { ended, pendingCalls, settled, grantedSessions, answered, lastWork };
}

export interface StepHandlers {
  onGrant: (session: string, hours: number, pin: string) => Promise<string | null>;
  onIgnore: (message: string) => void;
  onScope: (request: string, choice: "once" | "days" | "refuse", days: number, onlyRepository: boolean, pin: string) => Promise<string | null>;
}

/** One step of an agent session as an item of Lumi's message list (Lumi spec 13 section 4, "Messages"; R-14.63):
 * the agent's message is its bubble on the left with its mark (24 px) and verified name, Lumi's reply is the local
 * host's bubble on the right, work and tool calls are activity chips, and pairing, grants and scope requests are
 * host-surface cards in the flow, never bubbles. */
export function AgentStepView({ s, ctx, handlers }: { s: AgentStep; ctx: StepContext; handlers: StepHandlers }) {
  const { ended, pendingCalls, settled, grantedSessions, answered, lastWork } = ctx;
  const { onGrant, onIgnore, onScope } = handlers;
  const mark = (name: string | undefined, session: boolean) => <AgentMark name={name} session={session} size={24} />;
  if (s.kind === "session_message") {
    return (
      <>
        <div className="lumi-msg agent-bubble t-body" data-party="agent">
          <span className="agent-bubble-label t-label">
            {mark(s.agent, !s.unknown)}
            <strong>sesión: {s.agent || "desconocida"}</strong>
            <span className="muted"> (no verificada){s.project ? ` · ${s.project}` : ""}</span>
          </span>
          {s.text}
        </div>
        <div className="agent-step host-card t-body-sm">
          {s.unknown ? (
            <span className="muted">No está en el registro de sesiones de este equipo: Lumi no hace nada con este mensaje.</span>
          ) : s.refused ? (
            <span className="muted">Lumi está bloqueado, o esto cambia algo y su PIN no está activo: no hace nada con este mensaje, no lo guarda y responde «rechazado».</span>
          ) : s.granted ? (
            <span className="muted">Lumi lo hace y le responde.</span>
          ) : settled.has(s.message) ? (
            <span className="muted">Ignorado.</span>
          ) : grantedSessions.has(s.session) ? (
            <span className="muted">Le diste permiso: Lumi lo hace y le responde.</span>
          ) : (
            <span className="agent-pair">
              <span className="muted">
                Esto cambia o puede cambiar algo: Lumi no lo hará hasta que lo permitas con tu PIN. El permiso deja a esta sesión pedir a Lumi y
                recibir sus respuestas; puedes revocarlo.
              </span>
              <GrantForm session={s.session} onGrant={onGrant} />
              <button className="btn btn-sm t-button-sm" type="button" onClick={() => s.message && onIgnore(s.message)}>
                Ignorar
              </button>
            </span>
          )}
        </div>
      </>
    );
  }
  if (s.kind === "session_reply") {
    return (
      <div className="lumi-msg assistant lumi-bubble t-body" data-party="lumi">
        <span className="agent-bubble-label t-label">
          <AgentIcon size={24} />
          <strong>Lumi</strong>
          <span className="muted"> a sesión: {s.agent} · {size(s.bytes ?? 0)}</span>
        </span>
        {s.text}
      </div>
    );
  }
  if (s.kind === "session_error") {
    return (
      <div className="agent-step session_error t-body-sm" role="alert">
        <span className="err">
          <strong>Lumi</strong> → no pudo responder a <AgentMark name={s.agent} session /> sesión: {s.agent}: {s.message}
        </span>
      </div>
    );
  }
  if (s.kind === "session_work") {
    return lastWork.get(s.session) === s ? (
      <div className="lumi-msg activity" data-party="activity">
        Lumi → {s.label}
      </div>
    ) : null;
  }
  if (s.kind === "call") {
    return (
      <div className={`lumi-msg activity${s.call && pendingCalls.has(s.call) ? " active" : ""}`} data-party="activity">
        <AgentMark name={s.agent} /> agente: {s.agent} → {s.label}
      </div>
    );
  }
  if (s.kind === "result") {
    return (
      <div className="lumi-msg activity" data-party="activity">
        Lumi → respondió {size(s.bytes ?? 0)}
        {s.truncated ? " (demasiado grande: no se envió)" : ""}
      </div>
    );
  }
  if (s.kind === "session_status") {
    return (
      <div className="lumi-msg activity" data-party="activity">
        <AgentMark name={s.agent} session /> sesión: {s.agent || "?"} avisa: {s.label}
      </div>
    );
  }
  const waiting = s.kind === "pair" && !ended.has(s.pairing) && (s.until ?? 0) > Date.now();
  return (
    <div className={`agent-step host-card ${s.kind} t-body-sm`} data-party="host">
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
                    Emparejado, no lee nada por sí solo: cada herramienta (historial, cambios, búsqueda, métricas, hallazgos, esfuerzo, preguntar a
                    Lumi, mover la ventana) te pedirá permiso aquí la primera vez. No puede cambiar nada. El emparejamiento dura hasta que lo olvides.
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
              {s.kind === "error" && (
                <span className="err">
                  <strong>Lumi</strong> → no pudo: {s.message}
                </span>
              )}
              {s.kind === "closed" && <span className="muted"><AgentMark name={s.agent} /> agente: {s.agent} se desconectó.</span>}
              {s.kind === "session_granted" && (
                <span className="muted">
                  <AgentMark name={s.agent} session /> sesión: {s.agent} puede pedir a Lumi hasta las {time((s.until ?? 0) * 1000)}.
                </span>
              )}
              {s.kind === "scope_request" && (
                <>
                  <span className="text">
                    <strong>
                      <AgentMark name={s.agent} /> agente: {s.agent}
                    </strong>{" "}
                    <span className="muted">(no verificado)</span> pide permiso para «{s.label}» ({s.scope}){s.repository ? ` en ${s.repository}` : ""}.
                  </span>
                  {s.reason && <span className="muted">Motivo que da: {s.reason}</span>}
                  {answered.has(s.request) ? null : (s.until ?? 0) > Date.now() ? (
                    <>
                      <span className="muted">
                        Solo lectura. Hasta que respondas, no lee nada; si no respondes en 2 minutos, queda rechazado. Puedes revocarlo cuando quieras.
                      </span>
                      <ScopeForm step={s} onScope={onScope} />
                    </>
                  ) : (
                    <span className="muted">Esta petición ya no espera respuesta.</span>
                  )}
                </>
              )}
              {s.kind === "scope_answered" && (
                <span className="muted">
                  {s.answer === "once" && <>Diste permiso a <AgentMark name={s.agent} /> agente: {s.agent} para {s.scope} solo esta vez.</>}
                  {s.answer === "active" && (
                    <>
                      Diste permiso a <AgentMark name={s.agent} /> agente: {s.agent} para {s.scope}
                      {s.repository ? ` en ${s.repository}` : " en todos los repositorios"} hasta el {day(s.until ?? 0)}.
                    </>
                  )}
                  {s.answer === "refused" && <>Rechazaste {s.scope} a <AgentMark name={s.agent} /> agente: {s.agent}.</>}
                  {s.answer === "timeout" && <>La petición de {s.scope} de <AgentMark name={s.agent} /> agente: {s.agent} caducó sin respuesta.</>}
                  {s.answer === "locked" && <>La petición de {s.scope} de <AgentMark name={s.agent} /> agente: {s.agent} se rechazó al bloquear Lumi.</>}
                </span>
              )}
    </div>
  );
}

export function AgentSession({
  steps,
  peers,
  follow,
  onFollow,
  onClear,
  onForget,
  grants,
  onRevoke,
  scopes,
  onRevokeScope,
}: {
  steps: AgentStep[];
  peers: PairedAgent[];
  grants: SessionGrant[];
  scopes: ScopeGrant[];
  onRevokeScope: (id: number) => void;
  onRevoke: (session: string) => void;
  follow: boolean;
  onFollow: (on: boolean) => void;
  onClear: () => void;
  onForget: (tokenSha256: string) => void;
}) {
  const open = new Set(steps.filter((s) => s.kind === "paired" || s.kind === "resumed").map((s) => s.session));
  for (const s of steps) if (s.kind === "closed") open.delete(s.session);
  const pendingCalls = new Map<string, AgentStep>();
  for (const s of steps) {
    if (s.kind === "call" && s.call) pendingCalls.set(s.call, s);
    if ((s.kind === "result" || s.kind === "error") && s.call) pendingCalls.delete(s.call);
  }
  const activeCall = [...pendingCalls.values()].at(-1);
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
      {scopes.length > 0 && (
        <div className="agent-peers" aria-label="Permisos de agentes">
          <span className="t-label text">Permisos de agentes</span>
          {scopes.map((g) => (
            <div key={g.id} className="agent-peer t-body-sm">
              <span className="text">
                <AgentMark name={g.agent} /> agente: {g.agent} · {g.scope}
              </span>
              <span className="muted">
                {g.repository ? g.repository[1] : "todos los repositorios"} · {g.once ? "solo una vez" : `hasta el ${day(g.expires_at)}`}
              </span>
              <button className="btn btn-sm t-button-sm" type="button" onClick={() => onRevokeScope(g.id)}>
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
