// Lumi's PIN on this computer (spec/19 sections 3.1, 4.1, 4.2, 6.1), in Configuración: Sounding's own surface, never
// the chat. The PIN is typed only here, never shown back, and each field is cleared after one use. Every change
// dispatches "sounding:gate" so the Lumi panel's state line follows.
import { useEffect, useState, type FormEvent } from "react";
import { api, errorText, type GateStatus, type SecurityEvent } from "./api";

const SURFACES: Record<string, string> = { setup: "configuración", enroll: "alta del PIN", unlock: "desbloqueo", lock: "bloqueo", confirm: "confirmación", rotate: "cambio de PIN", remove: "retirada del PIN", recovery: "recuperación", remote: "petición externa", pairing: "emparejamiento", grant_issue: "permiso a una sesión", grant_revoke: "permiso retirado", scope_approval: "alcance aprobado" };
const OUTCOMES: Record<string, string> = { ok: "correcto", wrong: "PIN incorrecto", throttled: "en espera", not_enrolled: "sin PIN", refused: "rechazado" };

/** A refusal from the gate, in the person's words. */
export function refusal(e: unknown): string {
  const raw = errorText(e);
  const [code, n] = raw.split(":");
  if (code === "gate.wrong") return `PIN incorrecto (${n} ${n === "1" ? "fallo seguido" : "fallos seguidos"}).`;
  if (code === "gate.throttled") return `Demasiados intentos: espera ${n} s antes de probar otra vez.`;
  if (code === "gate.format") return "El PIN tiene de 6 a 12 dígitos, solo números.";
  if (code === "gate.locked") return "Sounding está bloqueado: desbloquéalo en Configuración.";
  if (code === "gate.not_enrolled") return "Aún no hay PIN: defínelo en Configuración.";
  if (code === "gate.recovery_required") return "El PIN no se puede verificar: hace falta recuperarlo.";
  return raw;
}

export function PinSettings() {
  const [status, setStatus] = useState<GateStatus | null>(null);
  const [events, setEvents] = useState<SecurityEvent[]>([]);
  const [pin, setPin] = useState("");
  const [again, setAgain] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const refresh = (s?: GateStatus) => {
    if (s) setStatus(s);
    else api.gateStatus().then(setStatus, (e) => setMessage(errorText(e)));
    api.gateEvents(20).then(setEvents, () => setEvents([]));
    window.dispatchEvent(new Event("sounding:gate"));
  };
  useEffect(() => { refresh(); }, []);

  async function run(step: () => Promise<GateStatus>) {
    setBusy(true);
    setMessage(null);
    try {
      refresh(await step());
    } catch (e) {
      setMessage(refusal(e));
      refresh();
    } finally {
      setPin("");
      setAgain("");
      setBusy(false);
    }
  }

  function submitEnroll(event: FormEvent) {
    event.preventDefault();
    if (pin !== again) {
      setPin("");
      setAgain("");
      setMessage("Los dos PIN no coinciden.");
      return;
    }
    const value = pin;
    void run(() => api.gateEnroll(value));
  }

  function submitUnlock(event: FormEvent) {
    event.preventDefault();
    const value = pin;
    void run(() => api.gateUnlock(value));
  }

  const field = (label: string, value: string, set: (v: string) => void, id: string) => (
    <label className="pin-field t-body-sm" htmlFor={id}>
      {label}
      <input id={id} className="lumi-setup-input" type="password" inputMode="numeric" autoComplete="off" maxLength={12}
        value={value} onChange={(e) => set(e.target.value.replace(/\D/g, ""))} disabled={busy} />
    </label>
  );

  const state = status?.state;
  return (
    <section className="pin-settings" aria-labelledby="pin-title">
      <h3 className="t-title" id="pin-title">PIN de Lumi</h3>
      <p className="t-body-sm" role="status" data-gate-state={state ?? ""}>{status ? status.text : "Leyendo el estado…"}</p>
      <p className="t-body-sm muted">Sounding comprueba el PIN aquí, en su propia ventana; nunca se pide en el chat ni a un agente. Se guarda solo su verificador (Argon2id) en el Administrador de credenciales de Windows.</p>
      {(state === "UNINITIALIZED" || state === "INITIALIZATION_PENDING") && (
        <div className="update-dialog-actions">
          <button className="btn btn-sm btn-accent t-button-sm" type="button" disabled={busy} onClick={() => void run(api.gateOpenEnrollment)}>Definir PIN</button>
        </div>
      )}
      {state === "PIN_ENROLLMENT" && (
        <form className="pin-form" onSubmit={submitEnroll}>
          {field("PIN nuevo (6 a 12 dígitos)", pin, setPin, "pin-new")}
          {field("Repite el PIN", again, setAgain, "pin-again")}
          <div className="update-dialog-actions">
            <button className="btn btn-sm btn-accent t-button-sm" type="submit" disabled={busy || pin.length < 6 || again.length < 6}>{busy ? "Guardando…" : "Guardar PIN"}</button>
            <button className="btn btn-sm t-button-sm" type="button" disabled={busy} onClick={() => void run(api.gateAbandonEnrollment)}>Dejar para después</button>
          </div>
        </form>
      )}
      {state === "ACTIVE" && (
        <div className="update-dialog-actions">
          <button className="btn btn-sm t-button-sm" type="button" disabled={busy} onClick={() => void run(api.gateLock)}>Bloquear ahora</button>
        </div>
      )}
      {state === "LOCKED" && (
        <form className="pin-form" onSubmit={submitUnlock}>
          {field("PIN", pin, setPin, "pin-unlock")}
          {status && status.retry_after_s > 0 && <p className="t-body-sm" role="alert">Espera {status.retry_after_s} s antes de probar otra vez.</p>}
          <div className="update-dialog-actions">
            <button className="btn btn-sm btn-accent t-button-sm" type="submit" disabled={busy || pin.length < 6}>{busy ? "Comprobando…" : "Desbloquear"}</button>
          </div>
        </form>
      )}
      {(state === "RECOVERY_REQUIRED" || state === "RECOVERY_IN_PROGRESS") && (
        <p className="t-body-sm">La recuperación del PIN aún no está disponible en Sounding.</p>
      )}
      {message && <p className="t-body-sm err" role="alert">{message}</p>}
      <details className="pin-events">
        <summary className="t-body-sm">Eventos de seguridad ({events.length})</summary>
        {events.length === 0 ? <p className="t-body-sm muted">Aún no hay eventos.</p> : (
          <ul className="t-body-sm">
            {events.map((ev, i) => (
              <li key={`${ev.at}-${i}`}>
                {new Date(ev.at).toLocaleString("es")} · {SURFACES[ev.surface] ?? ev.surface} · {OUTCOMES[ev.outcome] ?? ev.outcome}
                {ev.transition ? ` · ${ev.transition}` : ""}{ev.counter !== undefined ? ` · fallos ${ev.counter}` : ""}
              </li>
            ))}
          </ul>
        )}
      </details>
    </section>
  );
}
