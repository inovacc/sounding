// Configuración: the two folders where repositories live (operator, 2026-12-03). One holds every repository
// (`<carpeta>\<org>\<repo>`, the destination Organizar fills); the other the repositories in use (B:\platform). A copy
// under either is the canonical one in Organizar. Saving creates a folder that does not exist yet.
import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { announceFolderSave, api, errorText, folderSaveState, REPOSITORY_FOLDERS_SAVED, REPOSITORY_FOLDERS_SAVING, type OrganizationArea } from "./api";

export function RepositoryFoldersSettings() {
  const [repositories, setRepositories] = useState("");
  // The working folder as saved: the area selector goes by it, not by what is typed and not saved.
  const [savedWorkspace, setSavedWorkspace] = useState("");
  const [workspace, setWorkspace] = useState("");
  // Saving sends both fields and an empty one clears its folder, so nothing is saved before the saved values are read.
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(false);
  // A save started from an earlier opening of Configuración may still be running: nothing new starts until it ends.
  const [otherSave, setOtherSave] = useState(() => folderSaveState.active);
  const ownSave = useRef(false);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);
  const [areas, setAreas] = useState<OrganizationArea[] | null>(null);
  const [areasFailed, setAreasFailed] = useState(false);

  // The one way the saved folders and the organization list are read: each read takes a number and only the latest one
  // is shown; until it answers the fields and the selectors stay off (Codex review of PR #34, passes 40 and 41).
  const reads = useRef(0);
  function reload() {
    const mine = ++reads.current;
    setLoaded(false);
    setAreas(null);
    setAreasFailed(false);
    void api.repositoryFolders().then((f) => {
      if (mine !== reads.current) return;
      setRepositories(f.repositories ?? "");
      setWorkspace(f.workspace ?? "");
      setSavedWorkspace(f.workspace ?? "");
      setLoaded(true);
    }).catch((e) => {
      if (mine === reads.current) setMessage({ text: errorText(e), error: true });
    });
    void api.organizationAreas().then((a) => {
      if (mine === reads.current) setAreas(a);
    }).catch((e) => {
      if (mine !== reads.current) return;
      setAreasFailed(true);
      setMessage({ text: errorText(e), error: true });
    });
  }

  useEffect(() => {
    reload();
    const onSaving = (event: Event) => {
      const active = Boolean((event as CustomEvent<boolean>).detail);
      setOtherSave(active);
      // A save this opening did not make has ended: everything is read again before anything can be sent.
      if (!active && !ownSave.current) reload();
    };
    window.addEventListener(REPOSITORY_FOLDERS_SAVING, onSaving);
    return () => window.removeEventListener(REPOSITORY_FOLDERS_SAVING, onSaving);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function choose(current: string, set: (value: string) => void) {
    const picked = await open({ directory: true, defaultPath: current || undefined }).catch(() => null);
    if (typeof picked === "string") set(picked);
  }

  async function save() {
    if (folderSaveState.active) return;
    setBusy(true);
    setMessage(null);
    // Organizar drops its plan as the save starts, not when it answers: nothing can be applied to a folder that is being
    // replaced (Codex review of PR #34, pass 37).
    window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVED, { detail: null }));
    ownSave.current = true;
    // A read still pending from before this save is not shown after it.
    reads.current += 1;
    announceFolderSave(true);
    try {
      const saved = await api.setRepositoryFolders(repositories, workspace);
      setRepositories(saved.repositories ?? "");
      setWorkspace(saved.workspace ?? "");
      setSavedWorkspace(saved.workspace ?? "");
      window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVED, { detail: saved }));
      setMessage({ text: "Carpetas guardadas.", error: false });
      // The list is a refresh: its failure does not hide that the folders were saved.
      await api.organizationAreas().then(setAreas).catch((e) => setMessage({ text: `Carpetas guardadas; la lista de organizaciones no se pudo leer: ${errorText(e)}`, error: true }));
    } catch (e) {
      setMessage({ text: errorText(e), error: true });
      // The list read this save made stale is made again, so it does not stay on «Leyendo…» (Codex review of PR #34,
      // pass 42).
      const mine = ++reads.current;
      void api.organizationAreas().then((a) => { if (mine === reads.current) setAreas(a); }).catch(() => { if (mine === reads.current) setAreasFailed(true); });
      // Part of it may be saved (the two folders are two writes): Organizar drops its plan either way (Codex review of
      // PR #34, pass 22).
      window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVED, { detail: null }));
    } finally {
      setBusy(false);
      announceFolderSave(false);
      ownSave.current = false;
    }
  }

  // Each organization lives in one of the two folders (operator, 2026-12-03: «mueve esta organización para la otra
  // área»). Changing it decides where Organizar plans that organization; nothing is written until Aplicar. It uses the
  // folders as saved, never what is typed in the fields and not saved yet (Codex review of PR #34, pass 15).
  async function moveOrganization(org: string, toWorkspace: boolean) {
    if (folderSaveState.active) return;
    setBusy(true);
    setMessage(null);
    window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVED, { detail: null }));
    ownSave.current = true;
    // A read still pending from before this save is not shown after it.
    reads.current += 1;
    announceFolderSave(true);
    try {
      const saved = await api.repositoryFolders();
      setSavedWorkspace(saved.workspace ?? "");
      if (toWorkspace && !saved.workspace) throw new Error("Guarda primero la carpeta de repositorios de trabajo.");
      setAreas(await api.setOrganizationArea(org, toWorkspace ? saved.workspace ?? "" : ""));
      const where = toWorkspace ? saved.workspace : saved.repositories;
      setMessage({
        text: where
          ? `El plan de Organizar pone ahora ${org} en ${where}. Aplicar crea o pone al día sus repositorios allí; las copias que ya existen se quedan donde están.${saved.repositories ? "" : " Organizar necesita además un destino (la carpeta de repositorios) antes de calcular su plan."}`
          : `${org} ya no tiene carpeta propia. No hay carpeta de repositorios guardada: Organizar necesita un destino antes de calcular su plan.`,
        error: false,
      });
      window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVED, { detail: saved }));
    } catch (e) {
      setMessage({ text: errorText(e), error: true });
      // The area may have been saved before the failure: the list is read again and any shown plan is dropped, so
      // neither screen keeps an area the index no longer has (Codex review of PR #34, pass 20).
      // Until the list is read again no selector is shown, and Organizar drops its plan whatever else fails.
      setAreas(null);
      setAreasFailed(false);
      window.dispatchEvent(new CustomEvent(REPOSITORY_FOLDERS_SAVED, { detail: null }));
      const mine = ++reads.current;
      await api.organizationAreas().then((a) => { if (mine === reads.current) setAreas(a); }).catch(() => { if (mine === reads.current) setAreasFailed(true); });
    } finally {
      setBusy(false);
      announceFolderSave(false);
      ownSave.current = false;
    }
  }

  const sameFolder = (a: string | null, b: string) => !!a && a.replace(/[\\/]+$/, "").toLowerCase() === b.replace(/[\\/]+$/, "").toLowerCase();
  const areaList = (
    <div className="repo-org-areas">
      <span className="t-label">Organizaciones</span>
      <span className="t-body-sm muted">Dónde vive cada organización del índice. Guarda primero las dos carpetas.</span>
      {areas === null ? (
        <span className="t-body-sm muted">{areasFailed ? "No se pudo leer la lista de organizaciones; vuelve a abrir Configuración." : "Leyendo…"}</span>
      ) : areas.length === 0 ? (
        <span className="t-body-sm muted">El índice no tiene repositorios con un origen que nombre su organización.</span>
      ) : (
        <ul className="repo-org-list">
          {areas.map((a) => {
            const inWorkspace = sameFolder(a.home, savedWorkspace);
            const elsewhere = !!a.home && !inWorkspace;
            return (
              <li key={a.org} className="repo-org-row">
                <span className="t-body-sm">{a.org}</span>
                <span className="t-body-sm muted">{a.repositories} {a.repositories === 1 ? "repositorio" : "repositorios"}</span>
                <select
                  className="lumi-setup-input t-body-sm"
                  aria-label={`Área de ${a.org}`}
                  value={elsewhere ? "other" : inWorkspace ? "work" : "all"}
                  disabled={busy || !loaded || otherSave}
                  onChange={(e) => void moveOrganization(a.org, e.target.value === "work")}
                >
                  <option value="all">Repositorios</option>
                  <option value="work" disabled={!savedWorkspace}>Repositorios de trabajo</option>
                  {elsewhere && <option value="other" disabled>{a.home}</option>}
                </select>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );

  const field = (label: string, hint: string, value: string, set: (value: string) => void, id: string, placeholder: string) => (
    <label className="repo-folder-field" htmlFor={id}>
      <span className="t-label">{label}</span>
      <span className="t-body-sm muted">{hint}</span>
      <span className="repo-folder-row">
        <input id={id} className="lumi-setup-input t-body-sm" value={value} placeholder={placeholder} disabled={busy || !loaded || otherSave} onChange={(e) => set(e.target.value)} />
        <button className="btn btn-sm t-button-sm" type="button" disabled={busy || !loaded || otherSave} onClick={() => void choose(value, set)}>Elegir…</button>
      </span>
    </label>
  );

  return (
    <section className="repo-folders" aria-labelledby="repo-folders-title">
      <h3 className="t-title" id="repo-folders-title">Carpetas de repositorios</h3>
      {field("Repositorios", "Donde vive cada repositorio, como <carpeta>\\<org>\\<repo>. Es el destino con el que Organizar empieza; una organización con su propia carpeta configurada va a esa carpeta, y el plan muestra cada destino antes de aplicar.", repositories, setRepositories, "repo-folder-all", "<unidad>:\\<carpeta>")}
      {field("Repositorios de trabajo", "Los repositorios que usas. Una copia aquí es la canónica antes que cualquier otra.", workspace, setWorkspace, "repo-folder-work", "<unidad>:\\<carpeta>")}
      {areaList}
      {message && <p className={`t-body-sm ${message.error ? "err" : "muted"}`} role="status">{message.text}</p>}
      <div className="update-dialog-actions">
        <button className="btn btn-sm btn-accent t-button-sm" type="button" disabled={busy || !loaded || otherSave} onClick={() => void save()}>{busy ? "Guardando…" : "Guardar carpetas"}</button>
      </div>
    </section>
  );
}
