import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

type Progress = { label: string; notes: string; error: boolean };

function startupTheme(): "light" | "dark" {
  try {
    return localStorage.getItem("sounding.theme") === "dark" ? "dark" : "light";
  } catch {
    return "light";
  }
}

export function StartupSplash() {
  const [progress, setProgress] = useState<Progress>({ label: "Preparando Sounding…", notes: "", error: false });
  const [version, setVersion] = useState("—");

  useEffect(() => {
    let active = true;
    const continueStartup = () => void invoke("splash_ready").catch(() => {});
    void getVersion().then((value) => active && setVersion(value)).catch(() => {});

    if (!isTauri() || import.meta.env.DEV) {
      const timer = window.setTimeout(continueStartup, 900);
      return () => {
        active = false;
        window.clearTimeout(timer);
      };
    }

    void (async () => {
      try {
        setProgress({ label: "Buscando actualizaciones…", notes: "", error: false });
        try {
          const launched = await invoke<boolean>("attempt_r2_update", { trigger: "startup" });
          if (launched) return;
        } catch (error) {
          // R2 is the preferred path; an unavailable control plane falls through to Tauri's
          // signed updater manifest, just as an unconfigured R2 build does.
          console.warn("[update] R2 check unavailable; using Tauri updater:", error);
        }
        const update = await check({ timeout: 8_000 });
        if (!active) return;
        if (!update) {
          setProgress({ label: "Sounding está actualizado", notes: "", error: false });
          continueStartup();
          return;
        }
        setProgress({
          // The notes are shown in the main window after the restart (whatsNew.tsx), not in this
          // small splash, whose layout they broke (BUG-102).
          label: `Instalando la versión ${update.version}…`,
          notes: "",
          error: false,
        });
        await invoke("splash_installing");
        await update.downloadAndInstall();
        await relaunch();
      } catch (error) {
        if (!active) return;
        setProgress({ label: "Continuando con la versión instalada", notes: String(error), error: true });
        continueStartup();
      }
    })();

    return () => {
      active = false;
    };
  }, []);

  return (
    <main className="window startup-splash" data-theme={startupTheme()} aria-live="polite">
      <div className="startup-brand" aria-hidden="true">S</div>
      <div className="startup-copy">
        <h1 className="t-title">Sounding</h1>
        <p className="t-body-sm muted">{progress.label}</p>
        {progress.notes && <p className={`startup-notes t-body-sm${progress.error ? " err" : " muted"}`}>{progress.notes}</p>}
      </div>
      <span className="startup-spinner" aria-hidden="true" />
      <span className="startup-version t-label muted">{version}</span>
    </main>
  );
}
