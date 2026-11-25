# Sounding, Lumi: distance to the specification at 27a734d

<!-- As-built record. Read 2026-11-25 by the specs session (Claude, same model as the author of the specification; Codex
did not read it) at sounding commit a07d254 (branch monorepo), measured against the specification commit 27a734d
(inovacc-shared/specs, branch feat/harness-learning: all of main plus 275 commits). Not edited in place after this
date; a later reading is a new file. A reading is never a verdict. -->

## Notice

This host deviates from the present specification and has to be aligned with it. The operator asked for this notice on
2026-11-25. The specification rules; the host adapts (`lumi/docs/guides/migration-manual.md` in the specification tree).

## Scope

Source read only: nothing was built or run, and no case of `spec/conformance/` was walked. At most twelve distances
were looked for; there are more. Vocabulary: READ at, DEVIATES, PARTIAL, NOT IMPLEMENTED, UNVERIFIED.

## How this host gets Lumi

- Own engine in `crates/app/src` (about 6 200 lines; `lumi.rs` has 1 394). No crate of the core is imported and there
  is no pin.
- `ui/package.json:34` takes the core's web panel by path, with no pin:
  `"panel": "file:../../../inovacc-shared/specs/lumi/core/web/panel"`. The UI imports `RichContent`, `MessageActions`
  and `LUMI_CORE_VERSION`. On 2026-11-25 those names exist only as uncommitted files in the main checkout of the
  specification repository: no commit of the specification holds them, so this host builds only on this machine.

Invariants L1 to L31 by reading: 4 held, 7 deviating or absent, 7 partial, 13 unverified.

## Distances

| # | Rule | Cell | Evidence | What the specification asks |
| --- | --- | --- | --- | --- |
| 1 | L2 | DEVIATES | `crates/app/src/effect.rs:59-62`, `:116-119` | A change of data waits for the card and the credential |
| 2 | L22, L26 | DEVIATES | `crates/app/src/effect.rs:116-125`: a session with a permission runs writes directly | A permission never replaces the card for a write |
| 3 | L15 | NOT IMPLEMENTED | `crates/app/src/audit.rs:6-7`: no seam | The row is written through the seam before the act |
| 4 | L13 | DEVIATES | `ui/src/LumiChat.tsx:283` | See `spec/00-overview.md:112-144` |
| 5 | R-02.90 | NOT IMPLEMENTED | `crates/app/src/lumi.rs:597-600`: no envelope | Outside text reaches the model inside the envelope |
| 6 | residency | DEVIATES | `crates/app/src/lumi.rs:55-56`, `:626`: stated by a sentence in the chat | Residency is a control of the host, not a sentence to the model |
| 7 | pin | DEVIATES | `ui/package.json:34` | A host pins the specification at a commit and takes only committed code |
| 8 | L12 | NOT IMPLEMENTED | no component ids | Component ids with the checker |

The newest reading before this one, `2026-11-24-lrce-sounding.md`, was measured against `096430d`.

## What follows in this host

1. Distances 1 to 3 are security rules and come first.
2. Pin the panel to a commit of the specification; the chapter 28 work has to be committed there first, and its
   status is the operator's decision.
3. Then the move of the engine onto the core's Rust crates.
