# Concepts brief: waves 2026-12-12, branch life cycle

Written by the session that collected the rows, for the fresh readers. It says what was found, why the rows were
grouped this way, what each grouping costs, and what was left out. The file under review is
`docs/waves/2026-12-12-branch-lifecycle.md`; its layout and its rules are those of the skill `project-waves`
(`~/.claude/skills/project-waves/SKILL.md`, `references/waves-file.md`).

## Where the rows came from

On 2026-12-11 the operator told every session that Sounding is in charge of the life cycle of a repository, a
branch, a worktree and a pull request, and that sessions report their pains to it. Nine sessions answered. Their
findings were filed as BUG-127 to BUG-138 and B-55 to B-67 (pull requests 82 to 89 of this repository). His order
for this file: «Ahora usa EGM para refinar y hacer un plan para atacar todos ellos. Es un goal que sería atacar
todos ellos.»

The registers were read at `ef19700`: 140 rows in `docs/BUGS.md`, 66 in `docs/BACKLOG.md`, one open issue, no
`docs/ROADMAP.md`. `docs/BUGS.md` has no state column, so each row was read by its words; the file's `Register
reading` line gives the reading and the ids behind each count. Three rows could not be read as written and were
repaired in this branch.

## The causes

The bug rows of the order sit in six causes. Each cause was widened to every older open row that changes the same
function, read in the code first:

1. **One fetch in the whole product.** The only call in `crates/` that fetches is the `git pull --ff-only` of
   `--deliver --merge` (`crates/cli/src/workspace.rs:505`), and it is skipped when the base checkout is not clean
   or not on the base. `feature`, `--check`, `--done`, `worktrees --finish` and `janitor` judge against the refs
   the last `git fetch` left. Seven rows since
   2026-11-19 report one consequence each: BUG-47, 64, 84, 91, 114, 117, 127.
2. **`--repo` knows one home.** `resolve_repo` joins `<home>\<org>\<repo>` and stops; the worktrees root is always
   `<home>\worktrees`; `--check` prints the path with backslashes. Seven rows: BUG-88, 90, 128, 133, 134, 135, 136.
3. **What a build makes again.** `rebuildable` knows fixed shapes; a nested package and a tracked `.scripts/` are
   outside them. Six rows: BUG-48, 75, 77, 80, 82, 130.
4. **The end of a branch needs what is gone or already there.** `--deliver` asks GitHub's search for the open pull
   request and opens a second one when search is behind; `--done` and `--deliver` need the worktree's folder. Five
   rows: BUG-81, 86, 117, 127, 131.
5. **One session, two names.** `sessions open` and `sessions list` read claude's registry and disagree. Two rows:
   BUG-137, and BUG-59, read as built.
6. **The janitor's report.** The count and the tables are computed before the acts; a checked-out branch has no list
   of its own. Two rows: BUG-132, BUG-138.

The order is the skill's: the cause with more rows first, then the cause whose oldest row is older. Causes 1 and 2
have seven rows each; cause 1's oldest row is older.

## Why these groupings

- **By seam, not by report.** BUG-117 and BUG-127 each report three defects with three causes; they are split into
  parts (a), (b), (c), each in the wave of its cause. A row counts once in the count line.
- **Proof-only items.** Where the code already does what a row asks and nobody ran it on real data (BUG-47 (a),
  BUG-88, BUG-48 (a), BUG-59, BUG-75, BUG-77, BUG-82 (a)), the item is its proof. Those rows have waited between two and three
  weeks for one command.
- **"Reproduce, then fix"** for the four defects whose cause is not known: BUG-133, BUG-82 (b), BUG-137, and the
  pull request that `--deliver` does not see (BUG-86, BUG-117 (a), BUG-131), where the code gives a lead and the
  reports do not all fit it.
- **Every wave is a `fix`.** The rows that ask for a capability nobody claimed exists are left for a run of their
  own: B-55 to B-67, BUG-81 and BUG-136 (a).

## Trade-offs taken

- **The scope follows the order, not the whole register.** By the skill's order over all of `docs/BUGS.md`, a
  cause this file leaves out would rank among the first: a removal cut in the middle because a process holds the
  folder (BUG-67, 70, 83, 85 and 89 open; BUG-73 and 78 built). It is not among the rows the operator named.
  Decision 1 says so.
- **Six waves where five were asked.** The bug rows of the order sit in six causes; a file of five would leave one
  of them out.
- **Listing commands do not fetch.** `AGENTS.md` forbids a fetch into a repository Sounding reads. The commands
  that act already write (the third exception there); they fetch. The commands that list ask `git ls-remote` and
  say when the local copy is behind. The cost: a listing cannot count commits against a tip it does not have; it
  can only say that the answer is stale.
- **A proof that depends on timing.** The pull request that `--deliver` misses has to be seconds old. Decision 4
  says where the two real pull requests come from and what happens when there is no second one.
- **Scratch homes from GitHub.** Each proof that writes runs on a bare clone of the real repository. That costs a
  clone per wave and, in wave 3, the packages' own installs and builds.
- **Waves in a chain.** Five of the six waves change `crates/cli/src/workspace.rs` or
  `crates/project/src/worktree.rs`, so each waits for the one before it. Wave 5 touches only
  `crates/cli/src/sessions.rs` and can run at any time.

## Left out, and where it is

- 165 open rows are not reached; the count line of the file adds up to 197.
- `docs/ISSUES.md` I-18 accepts Dependabot alert 1 (GHSA-wrw7-89jp-8q8g, `glib`); GitHub still shows it open.
- An earlier draft of this plan, in six waves that mixed fixes and features, and its review are in this branch's
  history at `c05c275` (`docs/designs/2026-12-11-lifecycle-gaps.md` and its `.review` folder). This file replaces
  them.

## What the readers are asked

Whether the six causes are causes and not report order; whether an item hides more than one change; whether a
simpler cut exists for a wave; whether a proof would show the same line without its change; whether a decision
taken by default should have been the operator's before the file is sealed.

## After the readers

The two readers' findings are in `zoom_out_report.md` and their resolution in `goldfish_review_report.md`. What
changed in the plan: "merged" is decided against the remote's base (two blockers: a fetch alone moved nothing the
janitor reads); one fetch helper at the entry of the acting commands; a repository outside the home is found by the
ranked roots and its worktree goes to Sounding's work area; item 4.1 uses a read the shared crate already has.
