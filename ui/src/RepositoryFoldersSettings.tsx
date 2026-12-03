// Configuración: the two folders where repositories live (operator, 2026-12-03). One holds every repository
// (`<carpeta>\<org>\<repo>`, the destination Organizar fills); the other the repositories in use (B:\platform). A copy
// under either is the canonical one in Organizar. Saving creates a folder that does not exist yet.
import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errorText, REPOSITORY_FOLDERS_SAVED } from "./api";

export function RepositoryFoldersSettings() {
  const [repositories, setRepositories] = useState("");
  const [workspace, setWorkspace] = useState("");
  // Saving sends both fields and an empty one clears its folder, so nothing is saved before the saved values are read.
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);

  useEffect(() => {
    void api.repositoryFolders().then((f) => {
      setRepositories(f.repositories ?? "");
      setWorkspace(f.workspace ?? "");
      setLoaded(true);
    }).catch((e) => setMessage({ text: errorText(e), error: true }));
  }, []);

  async function choose(current: string, set: (value: string) => void) {
    const picked = await open({ directory: true, defaultPath: current || undefined }).catch(() => null);
    if (typeof picked === "string") set(picked);
  }

  async function save() {
    setBusy(true);
    setMessage(null);
    try {
      const saved = await api.setRepositoryFolders(repositories, workspace);
      setRepositories(saved.repositories ?? "");
      setWorkspace(saved.workspace ?? "");
      window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVED, { detail: saved }));
      setMessage({ text: "Carpetas guardadas.", error: false });
    } catch (e) {
      setMessage({ text: errorText(e), error: true });
    } finally {
      setBusy(false);
    }
  }

  const field = (label: string, hint: string, value: string, set: (value: string) => void, id: string, placeholder: string) => (
    <label className="repo-folder-field" htmlFor={id}>
      <span className="t-label">{label}</span>
      <span className="t-body-sm muted">{hint}</span>
      <span className="repo-folder-row">
        <input id={id} className="lumi-setup-input t-body-sm" value={value} placeholder={placeholder} disabled={busy || !loaded} onChange={(e) => set(e.target.value)} />
        <button className="btn btn-sm t-button-sm" type="button" disabled={busy || !loaded} onClick={() => void choose(value, set)}>Elegir…</button>
      </span>
    </label>
  );

  return (
    <section className="repo-folders" aria-labelledby="repo-folders-title">
      <h3 className="t-title" id="repo-folders-title">Carpetas de repositorios</h3>
      {field("Repositorios", "Donde vive cada repositorio, como <carpeta>\\<org>\\<repo>. Es el destino con el que Organizar empieza; una organización con su propia carpeta configurada va a esa carpeta, y el plan muestra cada destino antes de aplicar.", repositories, setRepositories, "repo-folder-all", "D:\\repos")}
      {field("Repositorios de trabajo", "Los repositorios que usas. Una copia aquí es la canónica antes que cualquier otra.", workspace, setWorkspace, "repo-folder-work", "B:\\platform")}
      {message && <p className={`t-body-sm ${message.error ? "err" : "muted"}`} role="status">{message.text}</p>}
      <div className="update-dialog-actions">
        <button className="btn btn-sm btn-accent t-button-sm" type="button" disabled={busy || !loaded} onClick={() => void save()}>{busy ? "Guardando…" : "Guardar carpetas"}</button>
      </div>
    </section>
  );
}
