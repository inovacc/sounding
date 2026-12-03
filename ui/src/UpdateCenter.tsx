import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { SettingsIcon } from "./icons";
import { PinSettings } from "./PinSettings";
import { bundledNotes, compareVersions, notesBetween, NotesText, readLastSeen, writeLastSeen, type ReleaseNote } from "./whatsNew";

const HOUR = 60 * 60 * 1000;
const NEXT_CHECKS = 6;
type Dialog = "settings" | "changelog" | "whats-new" | null;
type Phase = "idle" | "checking" | "available" | "installing" | "error";

function nextDelay(index: number): number {
  return index <= NEXT_CHECKS ? HOUR : 2 * HOUR;
}

function formatBytes(value: number): string {
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  return `${(value / 1024 / 1024).toFixed(1)} MB`;
}

export function UpdateCenter() {
  const [dialog, setDialog] = useState<Dialog>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [currentVersion, setCurrentVersion] = useState("—");
  const [update, setUpdate] = useState<Update | null>(null);
  const [previewNotes, setPreviewNotes] = useState(false);
  const [downloaded, setDownloaded] = useState(0);
  const [total, setTotal] = useState<number | null>(null);
  const [message, setMessage] = useState("");
  const [whatsNew, setWhatsNew] = useState<ReleaseNote[]>([]);
  const running = useRef(false);

  useEffect(() => {
    if (!isTauri()) return;
    void getVersion().then((version) => {
      setCurrentVersion(version);
      // Once per update: the notes of every version since the last one this person saw. With none
      // remembered (a first install, or an update from a version before this dialog existed), the
      // running version's notes alone.
      const last = readLastSeen();
      const notes = last === null
        ? notesBetween(bundledNotes(), null, version).slice(0, 1)
        : notesBetween(bundledNotes(), last, version);
      if ((last === null || compareVersions(version, last) > 0) && notes.length > 0) {
        setWhatsNew(notes);
        setDialog((open) => open ?? "whats-new");
      } else {
        writeLastSeen(version);
      }
    }).catch(() => {});
  }, []);

  function close() {
    if (dialog === "whats-new" && currentVersion !== "—") writeLastSeen(currentVersion);
    setDialog(null);
  }

  useEffect(() => {
    if (!dialog || phase === "installing") return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  async function install(found: Update) {
    setPhase("installing");
    setDownloaded(0);
    setTotal(null);
    setDialog("changelog");
    // Allow React to paint the release notes before the native download starts.
    await new Promise((resolve) => window.setTimeout(resolve, 60));
    let count = 0;
    try {
      await found.downloadAndInstall((event) => {
        if (event.event === "Started") {
          setTotal(event.data.contentLength ?? null);
        } else if (event.event === "Progress") {
          count += event.data.chunkLength;
          setDownloaded(count);
        }
      });
      await relaunch();
    } catch (error) {
      setPhase("error");
      setMessage(`No se pudo instalar la actualización: ${String(error)}`);
    }
  }

  async function checkForUpdate(automatic: boolean) {
    if (running.current || !isTauri()) return;
    running.current = true;
    setPhase("checking");
    setMessage("");
    try {
      try {
        const launched = await invoke<boolean>("attempt_r2_update", { trigger: automatic ? "scheduled" : "manual" });
        if (launched) return;
      } catch (error) {
        // Keep the existing Tauri updater available whenever the R2 route is unavailable.
        console.warn("[update] R2 check unavailable; using Tauri updater:", error);
      }
      const found = await check({ timeout: 15_000 });
      if (!found) {
        setPreviewNotes(false);
        setPhase("idle");
        if (!automatic) setMessage("Sounding está actualizado.");
        return;
      }
      setPreviewNotes(false);
      setUpdate(found);
      setDialog("changelog");
      setPhase("available");
      if (automatic) await install(found);
    } catch (error) {
      setPhase("error");
      if (!automatic) setMessage(`No se pudo buscar actualizaciones: ${String(error)}`);
      else console.error("[update] check failed:", error);
    } finally {
      running.current = false;
    }
  }

  useEffect(() => {
    // Development builds never replace themselves while being worked on.
    if (import.meta.env.DEV || !isTauri()) return;
    let active = true;
    let index = 1;
    let timer: number | undefined;
    const tick = async () => {
      if (!active) return;
      await checkForUpdate(true);
      index += 1;
      if (active) timer = window.setTimeout(() => void tick(), nextDelay(index));
    };
    timer = window.setTimeout(() => void tick(), HOUR);
    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
    };
    // The updater scheduler is intentionally mounted once for the window lifetime.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <>
      <button
        className="icon-btn settings-button"
        type="button"
        aria-label="Configuración y actualizaciones"
        title="Configuración y actualizaciones"
        onClick={() => {
          setMessage("");
          setDialog("settings");
        }}
      >
        <SettingsIcon />
      </button>

      {dialog && (
        <div className="update-overlay" data-lumi-exclude onMouseDown={(event) => {
          if (event.target === event.currentTarget && phase !== "installing") close();
        }}>
          <section className="update-dialog" role="dialog" aria-modal="true" aria-labelledby="update-title">
            <header className="update-dialog-head">
              <div>
                <h2 className="t-title" id="update-title">{dialog === "settings" ? "Configuración" : dialog === "whats-new" ? "Novedades de Sounding" : `Novedades de Sounding ${update?.version ?? (previewNotes ? "0.1.1" : "")}`}</h2>
                <p className="t-body-sm muted">Versión instalada: {currentVersion}</p>
              </div>
              {phase !== "installing" && (
                <button className="icon-btn" type="button" aria-label="Cerrar" onClick={() => close()}>×</button>
              )}
            </header>

            {dialog === "settings" ? (
              <div className="update-settings-body">
                <p className="t-body">Sounding comprueba actualizaciones al iniciar y después periódicamente.</p>
                {import.meta.env.DEV && <p className="t-body-sm muted">Las actualizaciones automáticas están desactivadas en compilaciones de desarrollo.</p>}
                {message && <p className={`t-body-sm ${phase === "error" ? "err" : "muted"}`} role="status">{message}</p>}
                <div className="update-dialog-actions">
                  <button className="btn btn-sm t-button-sm" type="button" onClick={() => void checkForUpdate(false)} disabled={phase === "checking" || import.meta.env.DEV}>
                    {phase === "checking" ? "Buscando…" : "Buscar actualizaciones"}
                  </button>
                  <button className="btn btn-sm t-button-sm" type="button" disabled={currentVersion === "—"} onClick={() => {
                    setWhatsNew(notesBetween(bundledNotes(), null, currentVersion));
                    setDialog("whats-new");
                  }}>Novedades</button>
                  {import.meta.env.DEV && (
                    <button className="btn btn-sm t-button-sm" type="button" onClick={() => {
                      setUpdate(null);
                      setPreviewNotes(true);
                      setPhase("available");
                      setDialog("changelog");
                    }}>Vista previa del changelog</button>
                  )}
                </div>
                <PinSettings />
              </div>
            ) : dialog === "whats-new" ? (
              <>
                <div className="update-notes t-body" aria-label="Novedades de las versiones instaladas">
                  {whatsNew.map((note) => <NotesText key={note.version} text={note.text} />)}
                </div>
                <div className="update-dialog-actions">
                  <button className="btn btn-sm btn-accent t-button-sm" type="button" onClick={close}>Entendido</button>
                </div>
              </>
            ) : (
              <>
                <div className="update-notes t-body" aria-label="Notas de la versión">
                  <NotesText text={update?.body?.trim() || (previewNotes ? "Mejoras en navegación y estabilidad.\n\nConsulta el detalle de esta versión antes de continuar." : "Esta versión incluye mejoras y correcciones.")} />
                </div>
                {phase === "installing" && (
                  <p className="t-body-sm muted" role="status">
                    Descargando actualización{total ? ` · ${formatBytes(downloaded)} de ${formatBytes(total)}` : ` · ${formatBytes(downloaded)}`}…
                  </p>
                )}
                {phase === "error" && <p className="t-body-sm err" role="alert">{message}</p>}
                {phase === "available" && (
                  <div className="update-dialog-actions">
                    {update ? (
                      <>
                        <button className="btn btn-sm btn-accent t-button-sm" type="button" onClick={() => void install(update)}>Instalar y reiniciar</button>
                        <button className="btn btn-sm t-button-sm" type="button" onClick={() => close()}>Más tarde</button>
                      </>
                    ) : <span className="t-body-sm muted">Vista previa local; no se instalará nada.</span>}
                  </div>
                )}
                {phase === "error" && (
                  <div className="update-dialog-actions">
                    <button className="btn btn-sm t-button-sm" type="button" onClick={() => void checkForUpdate(false)}>Reintentar</button>
                    <button className="btn btn-sm t-button-sm" type="button" onClick={() => close()}>Cerrar</button>
                  </div>
                )}
              </>
            )}
          </section>
        </div>
      )}
    </>
  );
}
