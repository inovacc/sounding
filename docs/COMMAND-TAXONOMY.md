# Command names
<!-- rev:004 (RFC 3339) 2026-12-31T21:55:00Z -->

How the commands of `sounding` are named, and the old names that still work.

## Rules

1. A command is a noun and a verb (`repo move`), or a frequent verb alone (`scan`, `search`, `feature`).
2. Names are lower case, words joined with a hyphen.
3. A group is made only where about six commands share an evident home.
4. One name for one meaning: a flag that means the same thing has the same name everywhere.
5. A bare plural lists (`worktrees`, `sessions`); its subcommands act.
6. A renamed command keeps its old form. It does what it did, says on stderr what it is called now, and is removed no
   earlier than 30 days after it became old. Its removal is a row in [`BACKLOG.md`](BACKLOG.md).
7. The old forms are in one table of the program, `crates/cli/src/old_forms.rs`. The notice takes its dates from it,
   and a test compares it with the table below.

## Old forms

The slash forms were a second way to write commands that already exist. The Lumi chat of the window has its own slash
commands ([`README.md`](../README.md)), and they do not change.

`<ruta>` is the whole path of the repository's folder; the newest commit is the first line of `sounding repo log <ruta>`.

| Old | Now | Old since | Not removed before |
|---|---|---|---|
| `sounding /repos` | `sounding repos` | 2026-12-24 | 2027-01-24 |
| `sounding /repo index destination` | `sounding scan <destino> --depth 2` | 2026-12-24 | 2027-01-24 |
| `sounding /repo refresh all` | `sounding repo rescan` | 2026-12-24 | 2027-01-24 |
| `sounding /repo refresh <nombre>` | `sounding repo rescan --repo <nombre>` | 2026-12-24 | 2027-01-24 |
| `sounding /repo status <nombre>` | `sounding repo status <ruta>` | 2026-12-24 | 2027-01-24 |
| `sounding /repo history <nombre>` | `sounding repo log <ruta>` | 2026-12-24 | 2027-01-24 |
| `sounding /repo files <nombre>` | `sounding repo files <ruta>` | 2026-12-24 | 2027-01-24 |
| `sounding /repo diff <nombre>` | `sounding repo diff <ruta> <commit más reciente>` | 2026-12-24 | 2027-01-24 |
| `sounding /repo search <texto…>` | `sounding search <texto>` | 2026-12-24 | 2027-01-24 |
| `sounding /organize duplicates` | `sounding organize duplicates` | 2026-12-24 | 2027-01-24 |
| `sounding /organize status` | `sounding organize states --json` | 2026-12-24 | 2027-01-24 |
| `sounding /organize plan` | `sounding organize plan --dest <destino>` | 2026-12-24 | 2027-01-24 |
| `sounding /worktrees <repo>` | `sounding worktrees --repo <repo>` | 2026-12-24 | 2027-01-24 |
| `sounding /worktree create <repo> <nombre>` | `sounding feature <nombre> --repo <repo>` | 2026-12-24 | 2027-01-24 |
| `sounding /worktree remove <nombre>` | `sounding worktrees remove <nombre>` | 2026-12-24 | 2027-01-24 |
| `sounding duplicates` | `sounding organize duplicates` | 2026-12-31 | 2027-01-31 |
| `sounding plan` | `sounding organize plan` | 2026-12-31 | 2027-01-31 |
| `sounding join` | `sounding organize join` | 2026-12-31 | 2027-01-31 |
| `sounding release` | `sounding organize release` | 2026-12-31 | 2027-01-31 |
| `sounding keep` | `sounding organize keep` | 2026-12-31 | 2027-01-31 |
| `sounding intake` | `sounding organize intake` | 2026-12-31 | 2027-01-31 |
| `sounding move` | `sounding organize move` | 2026-12-31 | 2027-01-31 |
| `sounding map` | `sounding organize map` | 2026-12-31 | 2027-01-31 |
| `sounding apply` | `sounding organize apply` | 2026-12-31 | 2027-01-31 |
| `sounding states` | `sounding organize states` | 2026-12-31 | 2027-01-31 |
| `sounding rescan` | `sounding repo rescan` | 2026-12-31 | 2027-01-31 |
| `sounding log` | `sounding repo log` | 2026-12-31 | 2027-01-31 |
| `sounding files` | `sounding repo files` | 2026-12-31 | 2027-01-31 |
| `sounding refs` | `sounding repo refs` | 2026-12-31 | 2027-01-31 |
| `sounding status` | `sounding repo status` | 2026-12-31 | 2027-01-31 |
| `sounding diff` | `sounding repo diff` | 2026-12-31 | 2027-01-31 |
| `sounding remove-worktree` | `sounding worktrees remove` | 2026-12-31 | 2027-01-31 |
