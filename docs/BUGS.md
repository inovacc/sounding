# Bugs
<!-- rev:003 (RFC 3339) 2026-11-08T22:25:07Z -->

Defects to fix. Limitations accepted on purpose go in [`ISSUES.md`](ISSUES.md).

| Id | Since | Defect | Evidence |
|---|---|---|---|
| BUG-003 | 2026-10-29 (1090b846a) | `cargo clippy -p app --all-targets -- -D warnings` fails on `crates/app/src/scopes.rs`: `type_complexity` at line 81 (`MISSING`) and `unwrap_used` at line 395, in a test. The documented lint gate does not pass for this crate. | `B:\.scripts\33-B_clippy_sounding_app.ps1`, 2026-11-08, exit 101 (self-verified, same-model). |
