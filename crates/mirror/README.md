# mirror
<!-- rev:002 (RFC 3339) 2026-11-11T01:06:02Z -->

Mirrors every repository of a GitHub organization into a local folder. A blocking Rust port of the
core of `inovacc/org-mirror`, taken at commit `a694eb865af4a56014f3b8c2bd6c3d19056beb6f`
(`internal/mirror`, `internal/ratelimit`, `internal/githubauth`, `internal/githubapi`).

```
cargo run -p mirror --example mirror -- <org> --dest <dir> [--dry-run] [--limit N] [--delay-ms N]
```

## What it writes

Only under `<dest>`: working copies at `<dest>/<org>/<repo>` and `<dest>/<org>/metadata.json`
(a dry run writes nothing). Names that are not a single safe folder name are refused.

## Rule: never reset, stash or delete

A working copy is cloned, fetched, or fast-forwarded (`git merge --ff-only @{u}`) and nothing else.
A copy that is detached, diverged, ahead, or has uncommitted changes is reported as `conflict` and left
exactly as found. The token reaches git through a credential helper that reads an environment
variable, so it is never in an argument list, a log line, an error or a `Debug` output.

## Verify

```
cargo run -p mirror --example verify -- <folder> [--depth N] [--delay-ms N]
```

Reports, for each git repository found under `<folder>` (default depth 2; a repository is not
descended into; `node_modules`, `target` and `.git` are skipped), how it stands against its remote:
`in_sync`, `ahead`, `behind`, `diverged`, `no_remote`, `detached`, `branch_gone_upstream`,
`remote_unreachable`, `not_a_repository`, plus `error` when a local comparison command fails. The
working tree's `dirty` flag is recorded separately.

**Read-only guarantee.** The analysed repository is never written. The only git commands run are
`rev-parse`, `symbolic-ref`, `config --get`, `status --porcelain`, `cat-file -e`,
`merge-base --is-ancestor`, `rev-list --count` and `ls-remote` (network, writes nothing). Never
`fetch`, `pull`, `remote update`, `gc` or `checkout`. Every `git` call carries
`GIT_OPTIONAL_LOCKS=0` so `status` does not refresh the index. A unit test fails if a command
outside that list is run. The token is handed only to `ls-remote` of `github.com` URLs; userinfo is
stripped from any stored URL.

**Limitation: behind-unknown.** Without a fetch, git cannot tell "behind" from "diverged" when the
remote tip is not present locally. That case is reported as `behind` with `behind_unknown` set and
no counts: "upstream has commits not present locally; fetch is not done by design".

## Deviations from the Go original

- A branch git reports as `[ahead N, behind M]` is classified as diverged; Go only looked for the
  word "diverged", which git never prints, and reported it as ahead.
- A fast-forward that moved nothing (`Already up to date.`) is `unchanged`; Go reported every
  fetched copy as `updated`. git runs with `LC_ALL=C` (and `GIT_OPTIONAL_LOCKS=0`) so the messages matched are never translated.
- The Windows Credential Manager blob is read as bytes and decoded as UTF-8 (how go-keyring/`gh`
  writes it), falling back to UTF-16LE.
- No `context.Context`: calls block. Cancellation is an `AtomicBool` checked between repositories.
- `mirror_with_options` returns `Result<Metadata, Error>`; on error the partial metadata is not
  returned (Go returned both).
- `limit` is `Option<usize>` (`None` = no cap); the example maps `--limit 0` to `None`.
- Rate limiting is a simplified blocking wrapper: no pre-emptive "hold" at a 5-request reserve, no
  pacer inside the HTTP layer. It waits on 429, on 403 with `Retry-After` or
  `X-RateLimit-Remaining: 0`, and backs off on 5xx and transport errors (max 5 attempts, one wait
  capped at 15 min); `Retry-After` HTTP-dates are not parsed.
- Env var for the token helper is `SOUNDING_MIRROR_GITHUB_TOKEN` (Go: `ORG_MIRROR_GITHUB_TOKEN`);
  git's stdin is null; stdout then stderr are concatenated rather than interleaved; on Windows git is
  started with `CREATE_NO_WINDOW`.
- `hosts.yml` is read by a small indentation reader, not a YAML library, and only at
  `%GH_CONFIG_DIR%\hosts.yml` or `%APPDATA%\GitHub CLI\hosts.yml` (no XDG paths: Windows first). An
  unreadable file is an error; a missing one is an empty config.
- Credential Manager is read through `keyring` with go-keyring's target name `gh:<host>:<user>`
  (fallback `gh:<host>:`); only the `go-keyring-base64:` wrapper is decoded.
- `generatedAt` has whole-second precision (Go: nanoseconds).
- A repository or organization name containing a path separator, drive colon, `.` or `..` is refused
  (Go joined it unchecked).
- Not ported: `ProgressWaiting`, `RepositoryCount`, the authenticated-user call, the full
  `/rate_limit` resource list (only `core`), the CLI commands and checkpoint store.
- `Outcome::Unchanged` and `AbsentFromDiscovery` exist for metadata compatibility; as in Go, sync
  never produces them.
- Jitter randomness comes from `std::hash::RandomState`, not a PRNG crate.
