# Bugs
<!-- rev:002 (RFC 3339) 2026-11-06T12:53:59Z -->

Defects to fix. Limitations accepted on purpose go in [`ISSUES.md`](ISSUES.md).

| Id | Since | Defect | Evidence |
|---|---|---|---|
| BUG-001 | 2026-10-29 (1090b846a) | `selfcheck::tests::every_window_command_is_mapped` fails: the window commands `scope_decide`, `scope_grants` and `scope_revoke` are registered but missing from the selfcheck map, so the self-check never exercises them. | `cargo test --workspace` on fix/sounding-zip9 (lock-only change, PR #188), 2026-11-06: assertion `left == right` at `crates/app/src/selfcheck.rs:1612`; left has the three `scope_*`, right does not. Log `B:\monorepo\.scripts\72-ZH_gate_sounding_test.log`. |
| BUG-002 | unknown | `selfcheck::tests::every_command_line_subcommand_is_mapped` panics on `expect("end")` at `crates/app/src/selfcheck.rs:1699` on any `core.autocrlf=true` checkout: it searches `include_str!("../../cli/src/lib.rs")` for `"\n}\n"`, which a CRLF working copy does not contain. Fix: find the end of `enum Cmd` by lines (or tolerate `\r\n`), not by the literal `"\n}\n"`. | Same run; `git ls-files --eol apps/sounding/crates/cli/src/lib.rs` → `i/lf w/crlf`. |
