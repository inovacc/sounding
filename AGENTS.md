# Sounding: agent instructions
<!-- rev:032 (RFC 3339) 2026-12-31T20:24:12Z -->

Sounding (named d-coder until 2026-10-26) is a Windows desktop app (Tauri 2, Rust, React, SQLite) that reads git repositories without modifying them,
with Lumi, the in-app assistant. What it does for a person is in [`README.md`](README.md).

## Layout

A cargo workspace, edition 2024, `unsafe_code = "deny"` ([`Cargo.toml`](Cargo.toml)); the `allow(unsafe_code)` exceptions are: `crates/app/src/console.rs` (console attach), `crates/app/src/sessions.rs` (sessions), `crates/cli/src/sessions.rs` (sessions), `crates/cli/src/workstream.rs` (workstream), `crates/cli/src/workspace.rs` (the job that ends a git with its children), `crates/cli/src/user_path.rs` (telling open programs that the PATH changed), `crates/cli/src/shims/passthrough.rs` (Ctrl+C and the job that ends the original with its shim), `crates/git/src/lib.rs` (libgit2 owner validation, two places) and `crates/project/src/holders.rs` (process lookup of a held folder):

- `crates/domain`: pure types (commits, diffs, insights);
- `crates/git`: the read-only git reader (libgit2);
- `crates/index`: the SQLite index; its `text` module is the index of strings: the words of each distinct file
  content (FTS5), which lead to the files and their paths through `files.blob`. `sounding strings` fills it and
  `sounding ask "<question>"` answers from it (`crates/cli/src/strings.rs`, `ask.rs`);
- `crates/organize`: Organizar: the decisions from the index (which repositories are one project, which copy is canonical,
  what each other copy still holds), the destination plan (`plan`) and the step that writes it (`apply`), which writes only
  under the destination tree and never a source;
- `crates/project`: the projects under the home folder (`<home>\<org>\<repo>`): organizations, where a new project belongs,
  the projects that already look like it, and a new project's bootstrap (`sounding projects`, `sounding new`), feature worktrees (`sounding feature`, `sounding worktrees`) and the branch janitor (`sounding janitor`);
- `crates/synergy`: projects that hold the same code under other names (`sounding synergy`; `--between`, the lines a named set has in common): a MinHash fingerprint of
  each indexed repository's file contents, the pairs alike grouped; reads the index only;
- `crates/aihost`: Sounding's plugin for Claude Code and Codex by the aihost standard
  (`B:\platform\inovacc-shared\specs\aihost`): its commands (`/sounding:new`, `projects`, `feature`, `janitor`, `synergy`)
  and its `sounding` skill as string literals, rendered, installed, registered and diagnosed (`sounding plugin`); CLI-first,
  no MCP server declared; Gemini CLI not built;
- `crates/cli`: the command line (`sounding --help` lists its commands), a library run by `sounding.exe`, and the console program `sounding-cli` installed as `sounding.exe` in `~/.local/bin`, or by the installer in `<install>\bin`, which it puts on the user's PATH, so that `sounding` works in any terminal and can ask questions (the window's binary is a GUI program a terminal does not wait for; without arguments the console program opens the window through `window.path` next to the index);
  The notary of the sessions (`sounding notary`, `crates/cli/src/notary/`; [`docs/designs/2026-12-31-notary.md`](docs/designs/2026-12-31-notary.md)) is there too: the plugin's hook asks it before every tool call of Claude Code, and its data is `%LOCALAPPDATA%\Sounding\notary.sqlite` (`SOUNDING_NOTARY_DB` for a test);
- `crates/app`: the Tauri host and the one binary `sounding` (window, command line, MCP bridge `sounding mcp`), including Lumi;
- `ui/`: the React front end.

## Commands

Every command of this repository is a task of [`Taskfile.yml`](Taskfile.yml); `task --list` names them all.

| Purpose | Task |
|---|---|
| Format, lint, test (the gate) | `task check` (`fmt:check`, `lint`, `test`, one after another) |
| One crate or one test | `task test -- -p <crate> <filter>` |
| Type-check the UI | `task ui:typecheck` |
| Run the console program from this tree | `task run:cli -- <arguments>` |
| Install the console program | `task install:cli` (the session sets `CARGO_TARGET_DIR`) |
| Run the window in development | `task run:dev` |
| Build the installer | `task package` (the session sets `CARGO_TARGET_DIR`; output `release\bundle\nsis\` in it, without the updater's signature) |

## DLV-1 profile

What `~/.claude/docs/DELIVERY_FLOW.md` (R14) leaves to each product.

1. **Product path.** The console program `sounding` in a terminal (`~/.local/bin/sounding.exe`, `crates/cli`). An
   agent observes it by running it: read-only with `sounding worktrees --repo inovacc/sounding` and `sounding
   feature <name> --repo inovacc/sounding --kind docs --check`; from a worktree, before anything is installed, with
   `task run:cli -- <arguments>`. The window (`crates/app`) is observed through Motus in agent mode.
2. **Ship and rollback.** Ship is `task install:cli` in the base checkout at the merged commit: it builds the
   console program and copies it over `~/.local/bin/sounding.exe` (`Taskfile.yml:54-66`). The program it replaces
   stays beside it as `sounding.prev.exe`; no task puts it back ([`docs/BACKLOG.md`](docs/BACKLOG.md) B-68), and the
   program has no version line that names the installed build (B-69). The window ships only by a `vX.Y.Z` tag, on
   the operator's go for that release.
3. **Gate.** `task check` (`Taskfile.yml:37`). Slow: clippy and the tests each compile the workspace; it has not
   been timed end to end. It runs once per change, in a Quilate turn (`quilate build run`); a narrow run is `task test -- -p <crate> <filter>`.
   The long-command threshold is 20 minutes. The `github` crate is a path dependency (`Cargo.toml:22`): a build
   compiles the checkout `B:\platform\inovacc-shared\github` as it stands on disk, another session's uncommitted
   files included, while a release compiles the commit pinned in `.github/workflows/release.yml:56`
   ([`docs/BUGS.md`](docs/BUGS.md) BUG-51).
4. **Real data.** A command that only reads runs on the real repositories and the real index. A proof that writes
   runs in a scratch home under the session's scratch directory: a bare clone of the real repository as `origin`,
   a clone of that at `<scratch>\home\<org>\<repo>`, and its own index (`sounding --db <scratch>\index.sqlite
   projects --set-home <scratch>\home`). A proof that needs GitHub uses the pull request of a real change that is
   wanted anyway.
5. **Standing go.** Local install and restart: `~/.claude/CLAUDE.md`, *Only destructive questions* (operator,
   2026-11-05: an install, a restart and a relaunch are done, then reported). Pull requests and merges of this
   repository: the operator, 2026-12-04: «Sounding, motus y casement están autorizados a fusionar PRs conforme lo
   necesiten. Eso no debe ser un impedimento para estas aplicaciones.» A release tag, a publish and anything billed
   are never covered.

## Boundaries

- **Sounding keeps the repositories clean, remote and local: a hard rule (operator, 2026-12-04).** Only the default
  branch stays on the remote and no work is lost. Pull requests, remote branches, local branches, worktrees and base
  checkouts are inventoried and cleaned through Sounding's own commands (`janitor`, `janitor --remote`, `worktrees`,
  `feature --done`), never by hand with `gh` or `git`: that is the official way. Where a command is missing, the work
  done by hand is a row in [`docs/BACKLOG.md`](docs/BACKLOG.md) (B-51) and the gap is closed in Sounding, not repeated.
  A fork never gets a pull request (it would open against its upstream); its own work is kept as a tag.
- **`sounding land [--repo <r> | --all] [--apply] [--skip <n>...] [--json]`** (operator, 2026-12-16, B-85 part 7) is the
  one command that merges the open pull requests without conflict, repository by repository, and cleans up. Without
  `--apply` it only prints, per pull request, `fusionar` or `deja` with the reason (held by `--skip`, head already in
  the base, draft, fork, aimed at another branch, conflict, mergeability not yet computed, checks failing or running);
  the base is the default branch GitHub reports, not the clone's `origin/HEAD`. With `--apply` it merges the
  `fusionar` ones without marking any draft ready, brings the base checkout up to date and runs the janitor sweep of
  the branches the base holds and the finished worktrees. A refused merge is printed with GitHub's reason and the run
  goes on. It never deletes a remote branch or a branch the base does not hold.
- **Repositories are read, never written.** No code path may write to, fetch into or check out a repository the app
  analyses; tests run on throwaway copies.
  **Organizar** (`sounding organize apply`, Lumi's `organize_apply`; [`docs/ORGANIZE.md`](docs/ORGANIZE.md), ADR-0002) is the one
  exception: it creates repositories and refs only under the destination tree the person chooses, never overwrites an
  existing target, never touches a source, and journals every step in the index. `organize_apply` asks for no PIN
  in Lumi (operator, 2026-11-12; `crates/app/src/effect.rs`).
  **`sounding new`** (operator, 2026-11-14) is the second: it creates one new repository at `<home>\<org>\<name>`,
  refusing a folder that exists and is not empty, makes its GitHub repository (private unless `--public`) and pushes
  `main` to it; it writes into no existing repository.
  **`sounding repo clone`** (operator, 2026-11-15) clones one GitHub repository into `<destination>\<org>\<repo>`
  (the setting `destination` or `--dest`), refusing a folder that exists and is not empty, and clones nothing the
  index already holds on disk; it writes into no existing repository. `sounding repo list` only reads.
  **`sounding feature`** and **`sounding janitor --sweep`** (operator, 2026-11-14) are the third: `feature` adds a branch
  `feat/<name>` and its linked worktree to a repository, and `--done` removes that worktree's folder only when nothing in
  it is uncommitted and its branch only when the base holds it; `janitor --sweep` deletes only branches the base holds
  that no worktree has checked out, and prunes worktree records whose folder is gone. Nothing either removes is held
  nowhere else. Every new worktree is a workstream (operator, 2026-12-16, B-86): `feature` opens it only with its
  owner's estimate (`--estimate`, asked on a terminal, refused elsewhere), records it in the index table
  `workstreams`, and `--done`/`--deliver` close it; past its due time every `feature`, `worktrees` and `janitor` on that
  repository prints a `reclamo:` line. It refuses nothing for being late.
  **`sounding plugin install|uninstall`** (operator, 2026-11-14) writes only under the person's home: the plugin's own
  folders (`~\.claude\plugins\marketplaces\sounding`, `~\.codex\plugins\sounding`), the `enabledPlugins` entry in
  `~\.claude\settings.json` and Sounding's entry in `~\.agents\plugins\marketplace.json`, each file read and written
  back whole, refused when it is not a JSON object; it runs only when the person runs it.
  **`sounding organize keep --delete`** (operator, 2026-11-14: "la única manera que permanezcan ahí es con una justificativa
  plausible") deletes a repository folder only when it has no reason to stay (no file uncommitted, no
  stash, no commit of its own in 90 days, not inside one that stays and tracks it, not in the home of its organization) and a repository in its place
  `<destination>\<org>\<repo>` holds every object its refs, stashes and HEAD reach, checked again just before the
  deletion; it judges nothing under the destination but a submodule checkout its repository no longer tracks, in place
  and never with `--delete` (BUG-153). The destination holds only `<org>\<repo>`: Sounding's work area
  (`intake`, `files`) lies beside it, at `<parent>\sounding\<destination name>` (operator, 2026-11-15).
- **Lumi's rules come from the Lumi specification** at `B:\platform\inovacc-shared\specs\lumi` (folder `lumi/` of
  `github.com/inovacc-shared/specs`, branch `main`; moved there from `B:\rust\lumi` on 2026-10-28, ADR 0017, with
  its history, so the commit ids in earlier readings still resolve), never from this code. A difference is a
  distance recorded here, in [`docs/lumi/conformance/`](docs/lumi/conformance/), and never written into that tree.
- **Secrets stay in the Windows Credential Manager** (the platform key: service `sounding`, user `ai.inovacc.dev`;
  agent tokens: service `sounding agente`; the earlier `d-coder` and `d-coder agente` are deprecated and still read, B-6). Never print, log or commit one.
- Lumi conversations and repository summaries go to `api.inovacc.dev` as documented in `README.md`. The signed updater checks and downloads release artifacts from `github.com/inovacc/sounding`; it does not send repository data.
- Every crate keeps `publish = false`. Windows comes first; other platforms are deferred.
- The visual design comes from the company Figma file `IG1gDRsAOOHHhyanW2ObUj`; the app is Sounding, never shown as
  Inova Cloud.

## Where it lives and how it ships

Sounding owns its source, versioning, and Windows release workflow in the public repository `inovacc/sounding`.
Use [`scripts/release-version.ps1`](scripts/release-version.ps1) to show or change the version; a `vX.Y.Z` tag runs
`.github/workflows/release.yml`. The workflow uses the repository secrets `RELEASES_REPO_TOKEN`,
`TAURI_SIGNING_PRIVATE_KEY_SOUNDING`, and `LEAK_TERMS`; set `TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING` only when
the existing signing key has a password. The release assets are public with the repository. See
[`docs/RELEASING.md`](docs/RELEASING.md).

## Records

What is left and who has it, one line each, read first and updated with each step: [`docs/COMPLETION.md`](docs/COMPLETION.md).
Defects to fix: [`docs/BUGS.md`](docs/BUGS.md). Future work: [`docs/BACKLOG.md`](docs/BACKLOG.md). Limitations
accepted on purpose: [`docs/ISSUES.md`](docs/ISSUES.md). How commands are named, and the old names with their dates:
[`docs/COMMAND-TAXONOMY.md`](docs/COMMAND-TAXONOMY.md). Living Markdown carries a `rev` tag under its H1, bumped on
every edit.
