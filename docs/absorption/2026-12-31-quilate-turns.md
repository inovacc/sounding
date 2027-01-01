# Quilate absorbed into Sounding: the compile turns
<!-- rev:001 (RFC 3339) 2027-01-01T01:20:00Z -->

The operator, 2026-12-31: «empieza con eso, haz un porting, o sea, una absorción de código y cada una tienes que
documentarla en sounding y en quilate», and in Quilate's session the same night: «Que sea solamente una aplicación
sounding para evitar tener tantos binarios». Quilate's code comes here piece by piece, and each piece has a note like
this one in both repositories.

## What came in

`sounding build`: one queue of compile turns for every session of the machine.

| Command | What it does |
|---|---|
| `sounding build run --session <s> --target <repo/target> -- <command>` | reads the memory, waits for a turn, runs the command, gives the turn back |
| `sounding build list` | who holds a turn, who waits, which compilers are running |
| `sounding build report` | the turns of the history, per repository |
| `sounding build wait`, `acquire`, `release` | the same by hand, for a compile that is not one command |
| `sounding build priority set`, `show`, `clear` | the order of the sessions that wait |

`acquire` and `wait` take a turn that somebody has to give back; `run` gives it back by itself.

## From where

Quilate's `crates/engine/src` at commit `e4ce7a9`, twelve files. Quilate is private and this repository is public, so the
code lives in the private library `inovacc-shared/turns`, which Sounding takes as the submodule `shared/turns`. Its
`PROVENANCE.md` lists each file and everything that changed. What is here is the command, `crates/cli/src/build.rs`.

## One queue, two programs

`sounding build` and `quilate build` read and write the same slot folder, the same history and the same formats, and a job
that waits talks to the same queue server, whichever of the two started it. A session may use either. The lines they print
are Quilate's, and some still say `quilate build`.

`quilate.exe` keeps working. Its retirement gets a date at least 30 days away once this command is installed, and nobody
removes it without the operator's word.

## What did not come

- `quilate build waitlist` and the cleaning of build folders that Quilate does after a job.
- Verification, coverage, secrets, dependencies, jobs with a number, and the work sent to another machine: the next
  pieces, in that order (`BACKLOG.md` B-105).
