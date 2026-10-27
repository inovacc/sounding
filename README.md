# Sounding
<!-- rev:009 (RFC 3339) 2026-10-27T00:52:58Z -->

A local desktop app (Windows) for browsing git repositories: history, the diff of each commit, the files at HEAD,
uncommitted changes, and search across every repository you add. Repositories are opened read-only and are never
modified; what a scan reads is kept in a local SQLite index. Everything works offline except Lumi, the assistant
panel on the right, which answers through the operator's AI platform (`ai.inovacc.dev`).

## Install

Run `Sounding_0.1.0_windows_x64-setup.exe` from the public releases page (`github.com/inovacc/sounding`), after checking
it against its `.sha256` file; the build is not code-signed. It installs per user and needs WebView2,
which Windows 11 ships.

## Use

1. **Añadir carpeta**: pick a folder; every git repository in it, up to three levels down, is read and indexed.
   Adding the same folder again refreshes it.
2. Pick a repository on the left. **Historial** lists its commits; choosing one shows the files it changed and the
   diff against its first parent. **Cambios** shows what is not committed yet (staged or not, new files included)
   against HEAD. **Archivos** lists the files at HEAD, with a filter. **Hallazgos** lists paths worth a look (names
   that usually hold secrets, large files, binaries, dependency or build folders); **Métricas** shows commits by month
   and author and size by extension, as D3 charts that grow into place (not under reduced motion), with a
   tooltip on hover and a table for screen readers. **Esfuerzo** measures the code's complexity with `cargo complexity` (score
   0–100 and T-shirt size XS–XXL, by dimension, with the hotspot functions) and sizes a change described in words
   (the files it is about and its relative size; hours only with a calibration). **Conocimiento** holds documents
   Lumi writes on request — what the repository is and does and does not, its version history, and the C4 model's
   context, container and component levels with diagrams — kept in the index until rewritten.
3. **Buscar** (top bar) finds commits by summary or id prefix and files by path, across all indexed repositories.
4. **Lumi** opens from the tab on the right edge; whether it is open is remembered. Ask about the open
   repository: Lumi sends your question and a summary of it (branch, HEAD, the last 30 commits with their author,
   the names and line counts of uncommitted changes) to `ai.inovacc.dev`, never a file's content, and changes
   nothing. Its key is read from the Windows Credential Manager, entry service `sounding`, user `ai.inovacc.dev` (a key saved under the earlier service name `d-coder` is still read until 2026-11-26).
   The camera button attaches a capture of the screen (Sounding's window left out), sent with the question; an image
   can also be pasted or dropped. The microphone's recording is sent to `ai.inovacc.dev` to be transcribed into the
   box. Neither the image nor the recording is kept.
5. **Agents** reach Lumi through MCP: register `sounding mcp` (the installed `sounding.exe` with the argument `mcp`)
   as a stdio server in the agent. The first time, the Lumi panel shows an eight-digit code: read it to the agent,
   which presents it (`pair_claim`); the pairing is kept until you press Olvidar under "Agentes emparejados". Each
   call shows in the panel and, with Seguir on, moves the window to what it reads. The tools only read.

The index lives at `%LOCALAPPDATA%\Sounding\index.sqlite`. Deleting that file empties the app; the repositories are
untouched. A folder left by the earlier name (`%LOCALAPPDATA%\d-coder`) is moved there on first start.

## Command line

`sounding scan <folder>` indexes from a terminal into the same file; `repos`, `log`, `files`, `refs`, `status` and
`diff` read it back (`sounding --help`). It is the same program as the window: with no argument it opens the window.

## Requirements

Esfuerzo runs the installed `cargo-complexity` (`cargo install --locked --path crates/complexity/cli` in the
monorepo); without it the tab says so. Lumi and Conocimiento need the platform key in the Windows Credential Manager.

## Build

`cargo tauri build` in `crates/app` (needs Rust stable and Node). Development: `cargo tauri dev` in `crates/app`.
Releases: [`docs/RELEASING.md`](docs/RELEASING.md).

## Known limitations

See [`docs/ISSUES.md`](docs/ISSUES.md): Lumi keeps no
conversation history and takes no actions, an agent pairs by an eight-digit code over a plaintext local link, search does not look inside files, and very large diffs and histories are
capped.
