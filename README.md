# Sounding
<!-- rev:033 (RFC 3339) 2026-12-31T20:24:12Z -->

A local desktop app (Windows) for browsing git repositories: history, the diff of each commit, the files at HEAD,
uncommitted changes, and search across every repository you add. Repositories are opened read-only and are never
modified; what a scan reads is kept in a local SQLite index. Everything works offline except Lumi, optional semantic
indexing/search in Conocimiento (both use the operator's AI platform, `api.inovacc.dev`), and update checks/downloads
from Sounding's GitHub releases.

## Install

Run `Sounding_<version>_windows_x64-setup.exe` from the Sounding release page (`github.com/inovacc/sounding`), after checking
it against its `.sha256` file; the build is not code-signed. It installs per user and needs WebView2,
which Windows 11 ships.

From the release after 0.1.8, the installer also puts the console program in `%LOCALAPPDATA%\Sounding\bin` and adds that folder to your PATH, so a
new terminal finds `sounding`; uninstalling takes that entry out and leaves the rest of your PATH as it is.
`sounding path` says whether the folder is there and which `sounding` a new terminal finds first.

`sounding doctor` says whether what Sounding needs on this machine answers (the index, `git`, `gh`, Lumi's platform and
key, the notary and the plugins) and what to do about what does not. It changes nothing and exits with an error when
something fails.

### The notary: a plan before the work

`sounding notary on <session>` makes one open session of Claude Code hand in a plan before it changes anything: what the
user will be able to do, what will be shown, the folders it writes in and waves of 90 minutes at most. Without an
accepted plan its edits, and the commands that change something, are refused with the reason; reading always passes.
Every action it takes is written down.

`sounding notary status` lists each open session with its plan, its last test and its last action. `sounding notary next
--session <name>` says what that session may do next, best first, and `sounding notary log <name>` shows what it did and
what was refused. `sounding notary off <name>` stops asking; without a name, for all.

It needs Sounding's plugin in Claude Code (`sounding plugin install --host claude`). A session that was open before the
plugin arrived asks the notary only after `/reload-plugins` is typed in it, and `status` says so. The rules are in
[the notary's design](docs/designs/2026-12-31-notary.md).

### Compile turns

`sounding build run --session <name> --target <repository/task> -- <command>` reads the memory, waits for a turn, runs
the command and gives the turn back. `sounding build list` says who holds a turn and who waits. It is the same queue as
`quilate build`: [the note of what came in](docs/absorption/2026-12-31-quilate-turns.md).


### Sounding in front of `gh`

`sounding shims install gh`, in an administrator's terminal, renames GitHub's `gh.exe` to `orig-gh.exe` and puts a copy
of Sounding named `gh.exe` in Sounding's own folder. A new terminal's `gh` then runs the original with the arguments as
typed and gives back its output and exit code. Each call is noted in `%LOCALAPPDATA%\Sounding\passthrough.jsonl`: the
command, the names of its options, the folder, who called, the exit code and the time; never the value of an option or an argument. `sounding shims
report` lists what was called most. Git's GitHub credentials that name `gh.exe` by its full path are pointed at the new
name.

`sounding shims status` says whether it is in place: an update of `gh` puts the original back, and the same install
command takes it again. `sounding shims restore gh` undoes everything; run it before uninstalling Sounding. `git` is
not installed this way yet.

## Use

1. **Añadir carpeta**: pick a folder; every git repository in it, up to three levels down, is read and indexed.
   Adding the same folder again refreshes it.
2. Pick a repository on the left. **Historial** lists its commits; choosing one shows the files it changed and the
   diff against its first parent. **Cambios** shows what is not committed yet (staged or not, new files included)
   against HEAD. **Archivos** lists the files at HEAD, with a filter. **Hallazgos** lists paths worth a look (names
   that usually hold secrets, large files, binaries, dependency or build folders); **Métricas** shows commits by month
   and author and size by extension, as D3 charts that grow into place (not under reduced motion), with a
   tooltip on hover and a table for screen readers. **Esfuerzo** measures the code's complexity with Sounding's integrated analyzer (score
   0–100 and T-shirt size XS–XXL, by dimension, with the hotspot functions) and sizes a change described in words
   (the files it is about and its relative size; hours only with a calibration). **Conocimiento** includes a local
   Tree-sitter code map, separate Understand Anything, Graphify and CodeGraph visualizations, semantic symbol search
   through the platform's vector service, and documents Lumi writes on request. See [Knowledge and semantic search](docs/KNOWLEDGE.md)
   for the data flow and configuration.
3. **Buscar** (top bar) finds commits by summary or id prefix and files by path, across all indexed repositories. The icon beside the search switches between light and dark mode.
4. **Lumi** opens from the tab on the right edge, whether or not you have indexed repositories; whether it is open is remembered. It receives the active Sounding section with each question. It can select another indexed repository and, when asked, read that repository's pull requests, issues, and comments through the official GitHub API using the authenticated `gh` CLI. The results are sent to `api.inovacc.dev` for Lumi to analyze. Keep `gh` installed and authenticated with `gh auth login`. Ask about the open
   repository: Lumi sends your question and a summary of it (branch, HEAD, the last 30 commits with their author,
   the names and line counts of uncommitted changes) to `api.inovacc.dev`, never a file's content, and changes
   nothing. GitHub descriptions are not retrieved for lists; comment text is fetched only when requested. The requested GitHub results are sent to `api.inovacc.dev` for analysis. If no platform key is detected, the chat shows a setup card: open https://platform.inovacc.dev, choose “AI services” / “Serviços de IA”, then “Create service” / “Criar serviço”, enable the “Chat” and “Knowledge” / “Conhecimento” capabilities, and copy the secret when it is shown (the platform shows it once). Paste it into the separate masked field in Lumi. Sounding checks the key with a request that has no model or messages, then saves it in Windows Credential Manager (service `sounding`, user `ai.inovacc.dev`) only for the accepted validation statuses. The existing Credential Manager entry still works, including a key under the earlier service name `d-coder` (deprecated; this version still reads it). The assumption that a validation error means the key authenticated is unproven until tried against the real platform with a real key; a 2xx response is treated as unreachable and is never saved.
   The camera button attaches a capture of the screen (Sounding's window left out), sent with the question; an image
   can also be pasted or dropped. The microphone's recording is sent to `api.inovacc.dev` to be transcribed into the
   box. Neither the image nor the recording is kept.
5. **Agents** reach Lumi through MCP: register `sounding mcp` (the installed `sounding.exe` with the argument `mcp`)
   as a stdio server in the agent. The first time, the Lumi panel shows an eight-digit code: read it to the agent,
   which presents it (`pair_claim`); the pairing is kept until you press Olvidar under "Agentes emparejados". Each
   call shows in the panel and, with Seguir on, moves the window to what it reads. The tools only read. Two of them are for agents
   only: `search_code` counts and locates literal text in the files at HEAD (where and how often, never the text
   itself), and `map_repository` outlines folders, languages, build manifests, tests and CI from the index.
6. **Claude Code sessions** on this machine can write to Lumi: Lumi appears among them as `sounding-lumi`. A
   session's first message waits in the panel until you press Permitir 1 h or Permitir 8 h (or Ignorar); with that
   permission Lumi does what it asks and replies to that session. Asked for a self-check, Lumi runs every window
   command, agent tool, command-line subcommand and its own tools once against one repository, compares each with
   `git` and `gh`, and replies with PASA / FALLA / OMITIDO per component (what writes or sends is not run).

An agent or session that talks to Lumi is shown with its product's logo (Claude, Codex, Gemini, Cursor, GitHub
Copilot; a generic icon otherwise), marked "no verificado" because the product is only what the agent declares; while
it is with Lumi, the logo also sits on the Lumi tab.

**Configuración** (gear in the top bar) opens update controls. Installed builds check for a signed release at startup,
then hourly for six checks and every two hours after that. If one is available, Sounding shows its changelog while it
downloads and installs, then restarts. Development builds do not auto-install. Updates need an internet connection.

The index lives at `%LOCALAPPDATA%\Sounding\index.sqlite`. Deleting that file empties the app; the repositories are
untouched. A folder left by the earlier name (`%LOCALAPPDATA%\d-coder`) is moved there on first start.

## Command line

`sounding scan <folder>` indexes from a terminal into the same file; `repos`, `log`, `files`, `refs`, `status` and
`diff` read it back (`sounding --help`). It is the same program as the window: with no argument it opens the window.

`sounding sessions` keeps the claude and codex sessions you work in (name, folder, harness): it lists them with which
ones are open now, and `sounding sessions open` shows a menu and opens the ones you choose, one Windows Terminal tab
each, continuing its last conversation. `sounding sessions add <name> --dir <folder>` saves one.

A saved session is a particular instance of a coding harness such as Claude Code or Codex, attached to its working
folder. The harness may be working autonomously or in a conversation with a person. The `sessions` commands list,
save, and resume those harness instances; they do not ask a harness a repository question or inspect repository content
on the person's behalf. For repository facts, use Sounding's indexed commands such as `projects`, `repos`, `log`,
`files`, `refs`, `status`, and `diff`. To ask an AI question about the selected repository, use Lumi in the Sounding
window.

## Requirements

Esfuerzo includes the complexity analyzer in Sounding; it does not need a separate CLI installation. Its estimates show hours only when the repository has a `[calibration]` section in `complexity.toml`. Lumi and Conocimiento need the platform key in the Windows Credential Manager. Conocimiento's semantic indexing also needs `SOUNDING_ORGANIZATION_ID`, an enabled and ready platform vector database, and explicit confirmation before uploading symbol paths and signatures. The source files and graph stay local; embeddings and vectors are stored by the platform, not on the device. See [Knowledge and semantic search](docs/KNOWLEDGE.md).

## Visual self-check

To walk the seven main tabs and Lumi in a real WebView2 window, capture screenshots and write a JSON report:

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222"
task run:dev
```

In another terminal, run `npm run selfcheck --prefix ui`. Images and `report.json` go to `ui/out/selfcheck/`.
The check navigates the UI and reads rendered text/layout only; it does not invoke repository-writing commands.

## Build

`task package` makes the installer and `task run:dev` opens the window in development (Rust stable and Node; `task ui:deps`
once). `task --list` names the rest. Releases: [`docs/RELEASING.md`](docs/RELEASING.md).

## Known limitations

See [`docs/ISSUES.md`](docs/ISSUES.md): Lumi keeps
its conversations only in this window (the last 200 turns) and writes only to Sounding's own stores and, by cloning
and by Organizar, under the destination folder, never into a repository you added; an agent pairs by an eight-digit code over a plaintext local link, **Buscar** does not look inside files
(`sounding ask` and an agent's `search_code` do), and very large diffs and histories are capped.
## Lumi app and agent mentions (PROPOSED, Q-26.39)

The shared Lumi panel proposal uses `@app/<id>` and `@agent/<id>` from a host-declared catalogue. Mentions are routing
hints; they do not run an app or agent or grant authority. Actual use must be represented by Lumi's recorded tool
activity. The proposal and shared panel surface are in `B:\platform\inovacc-shared\specs\lumi\spec\26-capabilities-proposed.md`
section 26.4. Sounding's separate Lumi chat has not yet connected this catalogue.

## Slash commands

Enter app commands in the Lumi chat composer; the global search field remains for searching commits and files. The terminal still accepts them (`sounding /repo status foo`), as old forms: each one says on stderr which command to use, and none is removed before 2027-01-24 ([`docs/COMMAND-TAXONOMY.md`](docs/COMMAND-TAXONOMY.md)).

- `/repos`
- `/repo index destination`, `/repo refresh <nombre|all>`, `/repo status <nombre>`, `/repo history <nombre>`, `/repo files <nombre>`, `/repo diff <nombre>`, `/repo search <texto>`
- `/organize duplicates`, `/organize plan`, `/organize status`
- `/worktrees <repo>`, `/worktree create <repo> <nombre>`, `/worktree remove <nombre>`

`/repo index destination` reads the configured destination;
`/repo refresh all` rereads every indexed repository; `/repo diff <nombre>` shows the newest indexed commit's diff.
`/worktree remove <nombre>` removes only that named worktree when it is finished, clean, unlocked and safe to remove;
otherwise Sounding prints why it was kept.
