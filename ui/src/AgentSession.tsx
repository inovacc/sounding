// The agent's session in the Lumi panel (Lumi spec 14 §4.10, R-14.70): every step an external
// agent's MCP command took inside Sounding, as it happens, from the host's own events — its request
// to pair, with the eight-digit code the person reads to it (or refuses here), each tool Lumi ran
// for it and how it ended — and the agents already paired, which the person can forget. Names
// carry the principal kind ("agente:"). Follow, on by default, moves the window to what a call reads.
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef } from "react";

export interface AgentStep {
  session: string;
  agent: string;
  kind: "pair" | "paired" | "wrong_code" | "refused" | "expired" | "resumed" | "call" | "result" | "error" | "closed";
  pairing?: string;
  code?: string;
  seconds?: number;
  /** When the code stops being valid, in ms since the epoch (set by the window on arrival). */
  until?: number;
  tries_left?: number;
  call?: string;
  tool?: string;
  label?: string;
  args?: Record<string, unknown>;
  follow?: { repo_id: number; tab: string } | null;
  bytes?: number;
  truncated?: boolean;
  answer?: string | null;
  message?: string;
}

export interface PairedAgent {
  agent: string;
  token_sha256: string;
  created_at: number;
  last_seen: number;
}

function argsText(args: Record<string, unknown> | undefined) {
  if (!args) return "";
  return Object.entries(args)
    .map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`)
    .join(" · ");
}

function size(bytes: number) {
  return bytes < 1024 ? `${bytes} bytes` : `${Math.round(bytes / 102.4) / 10} KB`;
}

/** Lumi's answer as one line of text: Markdown emphasis and code marks dropped. */
function plain(text: string) {
  return text.replace(/\*\*|__|`/g, "");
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
}: {
  steps: AgentStep[];
  peers: PairedAgent[];
  follow: boolean;
  onFollow: (on: boolean) => void;
  onClear: () => void;
  onForget: (tokenSha256: string) => void;
}) {
  const ended = new Set(steps.filter((s) => s.kind === "paired" || s.kind === "refused" || s.kind === "expired").map((s) => s.pairing));
  const open = new Set(steps.filter((s) => s.kind === "paired" || s.kind === "resumed").map((s) => s.session));
  for (const s of steps) if (s.kind === "closed") open.delete(s.session);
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
      <div className="agent-steps" ref={list}>
        {steps.map((s, i) => {
          const waiting = s.kind === "pair" && !ended.has(s.pairing) && (s.until ?? 0) > Date.now();
          return (
            <div key={i} className={`agent-step ${s.kind} t-body-sm`}>
              {s.kind === "pair" && (
                <>
                  <span className="text">
                    <strong>agente: {s.agent}</strong> pide emparejarse con Sounding. Si lo pediste tú, léele este código:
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
              {s.kind === "paired" && <span className="muted">agente: {s.agent} presentó el código: queda emparejado con Sounding.</span>}
              {s.kind === "wrong_code" && (
                <span className="err">
                  agente: {s.agent} presentó un código equivocado; le quedan {s.tries_left} intentos.
                </span>
              )}
              {s.kind === "refused" && <span className="muted">Rechazaste a agente: {s.agent}.</span>}
              {s.kind === "expired" && <span className="muted">El código de agente: {s.agent} dejó de valer (caducó o hubo demasiados intentos).</span>}
              {s.kind === "resumed" && <span className="muted">agente: {s.agent} se conectó (emparejado).</span>}
              {s.kind === "call" && (
                <span className="text">
                  <strong>agente: {s.agent}</strong> → {s.label}
                  {argsText(s.args) && <span className="muted"> ({argsText(s.args)})</span>}
                </span>
              )}
              {s.kind === "result" && (
                <span className="text">
                  <strong>Lumi</strong> → {s.answer ? plain(s.answer) : `respondió ${size(s.bytes ?? 0)}${s.truncated ? " (demasiado grande: no se envió)" : ""}`}
                </span>
              )}
              {s.kind === "error" && (
                <span className="err">
                  <strong>Lumi</strong> → no pudo: {s.message}
                </span>
              )}
              {s.kind === "closed" && <span className="muted">agente: {s.agent} se desconectó.</span>}
            </div>
          );
        })}
      </div>
      {peers.length > 0 && (
        <div className="agent-peers" aria-label="Agentes emparejados">
          <span className="t-label text">Agentes emparejados</span>
          {peers.map((p) => (
            <div key={p.token_sha256} className="agent-peer t-body-sm">
              <span className="text">agente: {p.agent}</span>
              <span className="muted">
                desde {day(p.created_at)} · último uso {day(p.last_seen)}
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
