//! Sounding's plugin content: string literals in source (aihost `02` R-2.10 form a), so no loose `SKILL.md` in this
//! repository activates in an agent working on Sounding itself. Every command delegates to the `sounding` skill
//! (R-2.7); every asset reaches Sounding through its command-line program with `--json` (R-8.7: no MCP server is
//! declared).

use crate::Asset;

const SKILL: &str = r#"name: sounding
description: Use when the person wants to create a new project or repository (where it goes, its bootstrap, opening Claude or Codex in it), list their projects and organizations, start or finish a feature branch with its own worktree, clean the branches and worktrees a repository has piled up, find projects that hold the same code under other names, or ask which projects use something or where in the code something is done (answered from Sounding's index of the strings of every file). Everything goes through the `sounding` command line."#;

const SKILL_BODY: &str = r#"# Sounding

Sounding (<%.Version%>) knows where the person's repositories live: one home folder (`<home>\<org>\<repo>`),
its organizations, and an index of every repository it has read. The home differs from one machine to the next:
`sounding projects --json` lists by it, and when none is set the command says how to set it; never assume a folder.
Use the `sounding` program in a terminal; it is on `PATH`. Where a command below is written
with `--json`, read that, not the text; the others have no such form.

## Projects and organizations

- `sounding projects --json` lists the organizations under the home and the repositories in each, with what each one
  says it is (first sentence of its README) and its stacks. `sounding projects <org> --json`
  lists one.
- When the person asks where something lives, answer from this list; do not search the disk.

## A new project

Never create a project before you know what it is. Grill the person first, one question at a time, until you can state
all of this; propose an answer from what they already said and let them correct it:

1. **name**: short, lowercase, letters, digits and dashes;
2. **about**: what it does, in one sentence;
3. **why**: why it is wanted now, what it replaces or unblocks;
4. **users**: who uses it;
5. **stack**: rust, go, tauri, node, python, java, dotnet or other;
6. **kind**: cli, library, service or desktop;
7. **notes**: anything else that decides how it is built (platform, data, integrations), one `--note` each;
8. **visibility**: private unless they say public.

Then show where it would go, without creating anything:

```
sounding new <name> --about "<about>" --why "<why>" --users "<users>" --stack <stack> --kind <kind> --note "<note>" --dry-run
```

It prints the organizations ranked by how close their projects are, and the projects that already look like this one.
Show both to the person. If a similar project exists, ask whether this should be a new project at all. Ask which
organization (the first ranked is the suggestion), then create it:

```
sounding new <name> --org <org> --about "<about>" --why "<why>" --users "<users>" --stack <stack> --kind <kind> --note "<note>" --yes --harness none
```

Add `--public` only when they said public, `--no-github` only when they do not want a GitHub repository. It creates
`<home>\<org>\<name>` with README, AGENTS.md, CLAUDE.md, LICENSE, `.gitignore`, the stack's build files and CI, one
commit on `main`, the GitHub repository, and the push. Report the path it prints and whether GitHub and the push
happened: it says so when they did not, and the local repository stays. `--harness none` because you are already the
harness; tell the person to open the folder in a new session when they want to start there.

## A feature

- Sounding is the one door for a new branch (operator, 2026-11-20): never `git branch`, `git checkout -b`,
  `git switch -c` or `git worktree add` by hand. Ask first: `sounding feature <name> --repo <org/repo or folder>
  --kind <feat|fix|chore|docs|refactor|test|perf> --check` answers `sí` or `no` with the reason and makes nothing.
  On `no`, do what it says (finish or deliver what is open, or continue in the branch that exists); do not go around it.
- `sounding feature <name> --repo <org/repo or folder> --kind <kind> --estimate <duration>` creates branch
  `<kind>/<name>` (`feat` by default) from the base branch and checks it out in its own folder inside the home
  (`<home>\worktrees\<org>_<repo>_<name>`), with its submodules. It prints the folder; work there. `--from <branch>`
  starts elsewhere.
- Every workstream opens with its estimate (operator, 2026-12-16): `--estimate` takes `90m`, `2h` or `1d`, and
  `--owner <name>` names who answers for it (else `SOUNDING_OWNER`, else the Windows user). Without `--estimate`
  Sounding asks on a terminal and refuses everywhere else, before making anything: state how long the work will take.
  `sounding workstreams [--repo <repo> | --all] [--json]` lists the open ones with their estimate and how far past due;
  every `sounding feature`, `worktrees` and `janitor` on a repository prints one `reclamo:` line per workstream of it
  past due. `--done` and `--deliver` close it.
- A worktree exists only while its feature is worked on. `sounding feature` refuses a new one while the repository
  has a finished worktree (nothing uncommitted and the branch on its remote) or a record with no folder, and beyond
  three open ones. When the feature is delivered (pushed, pull request open) remove its worktree in the same turn.
  When the repository already has open worktrees, `sounding feature` (and `--check`) says how many and which before
  it makes anything: the rule is one per repository per session; it does not refuse for that.
- `sounding worktrees --repo <repo> --json` lists a repository's worktrees: branch, state (`abierto`, `terminado`,
  `sin carpeta`, `resto vacío`: an empty folder a half-finished removal left, not an open worktree and never
  counted as one), uncommitted files, whether the base already holds the branch. `sounding worktrees --all` lists
  those of every repository with the totals.
- `sounding worktrees --finish --repo <repo>` removes the finished worktrees and the records with no folder; an open
  one is never touched and the branches stay. With `--all` it does so in every repository: show the person the
  `--all` list first and run that one only when they say so.
- `sounding feature <name> --repo <repo> --done` ends it: the folder goes only when nothing in it is uncommitted, the
  branch only when the base holds it; otherwise it says what it kept and why. Never remove a worktree by hand.

## Sessions

- `sounding sessions list --json` lists the claude and codex sessions the person keeps: name, folder, harness, and
  whether each is open now (read from claude's own registry; a codex session is never reported as open).
- `sounding sessions add <name> --dir <folder> --harness claude|codex -- <their arguments>` saves one;
  `sounding sessions remove <name>` takes it off the list and touches nothing else.
- `sounding sessions open <name>...` opens each in a new Windows Terminal tab, continuing its last conversation; one
  that is already open is skipped unless `--force`. `--dry-run` prints the commands. Each session takes memory: open
  the ones the person names, never `--all` on your own. The menu (no names) needs a terminal, so it is the person's.

## Branch cleaning

- `sounding janitor --repo <repo> --json` names, for one repository: the branches the base already holds, those whose
  commits their remote branch holds in full (`pushed`), those whose remote branch is gone, those untouched for 90 days
  (`--stale-days N`), the recent ones that are none of these, the copies Organizar brought (`copia/*`), the worktrees
  whose folder is gone and the worktree records with no `gitdir`. `sounding janitor --all` ranks every repository
  under the home; its `--json` names them all.
- `sounding janitor --repo <repo> --sweep` deletes only the branches the base holds that no worktree has checked out,
  and the worktree records that point nowhere. It deletes branches: show the person the list first and run it only
  when they say so. Add `--pushed`, `--gone` or `--stale` only for the classes the person named: they delete branches
  whose commits the base does not hold (`--pushed` ones are on their remote; `--gone` and `--stale` may exist nowhere
  else). Never the base, `main`, a branch checked out anywhere or `copia/*`; branches named `archive/`, `wip/`,
  `backup/` or `snapshot/` are kept by those three classes (reported as kept), and in a repository with no
  `origin/HEAD`, `main` or `master` those classes are skipped altogether (the base would be a guess). A worktree
  git cannot read stops every deletion in that repository. Every deleted branch's tip is written
  first to `.git\sounding-janitor.log` (`git branch <name> <tip>` brings it back); a failure on one branch is
  reported and the sweep goes on.
- `sounding land --repo <repo>` (or `--all`) prints, per open pull request, `fusionar` or `deja` with the reason (held by
  `--skip <n>`, head already in the base, draft, fork, aimed at another branch, conflict, mergeability not computed
  yet, checks failing or running) and writes nothing; `--json` gives an array of
  `{repo, number, url, title, verdict, reason, merged, error}`. `--apply` merges the `fusionar` ones (never marking a
  draft ready), brings the base checkout up to date and sweeps the branches the base holds and the finished
  worktrees; a merge GitHub refuses is printed with its reason and the run goes on. It never deletes a remote branch
  or an unmerged branch.
- `sounding janitor --rename-master` renames `master` to `main` where no `main` exists and no worktree has `master`
  checked out.
- Leftovers that no class reaches, each an act of the application (never by hand). All of them write their line to
  `.git\sounding-janitor.log` first (a failed write means the act does not happen), do nothing on a bare repository,
  and report every refusal with its reason (`acts[].refused` in `--json`, `failed` for `--branch`); one refusal never
  stops the other repositories. `--repo` may be given several times. In one call they run in this order:
  rename-master, `--trunk`, `--sync-main`, `--adopt`, the reading, `--worktrees`, `--branch` and the normal sweep.
  - `--trunk <branch> --repo <repo>` creates `main` at that branch's tip when no local `main` exists (log class
    `trunk`); it never touches HEAD and refuses when `main` exists or the branch does not.
  - `--sync-main` moves local `main` to `origin/main` when `main` is a strict ancestor of it (log class `sync`; `origin`
    is read first). `main` checked out in the main checkout: only with a clean tree; in a linked worktree: skipped; with
    commits `origin/main` lacks: skipped with the reason.
  - `--adopt` puts the main checkout on `main`, only when a local `main` exists and no linked worktree has it. If
    `main` is held by the branch HEAD is on, `main` moves to that tip and HEAD follows without touching the index or
    the working tree, so uncommitted files stay as they are (refused when `origin/main` would be left behind main). If
    that branch is held by `main` (or is named with `--branch`), the checkout moves to `main` only from a clean tree
    (untracked files count; ignored ones do not). Otherwise it says `divergida`. Log class `adopt`.
  - `--sweep --worktrees` removes a linked worktree that is unlocked, on a branch (never detached), whose folder
    `sounding feature --done` would remove (nothing uncommitted, nothing ignored that a build does not remake), and
    whose branch the base holds, is named with `--branch`, or is pushed/gone with `--pushed`/`--gone` in the same
    call. Log class `worktree`; the branch is then left to the sweep of that call.
  - `--sweep --branch <name> --repo <repo>` (repeatable) deletes exactly those local branches whatever their class,
    including `wip/`, `archive/` and recent ones, and in a repository with no trunk (log class `named`). It still
    refuses the base, `main`, a branch checked out anywhere, `copia/*` and a name that does not exist. These are
    deletions: show the person the names and run it only when they have named them.

## Projects doing the same thing

- `sounding synergy --json` compares every indexed repository by the contents of its files and groups those sharing at
  least half (`--min 0.5`). Each group says how many histories it holds: two histories with the same code are two
  projects doing the same thing, candidates to join or to share a library. Copies of one history are left out
  (`--include-copies` shows them); Organizar brings those together. It reads the index only and writes the full report
  next to it as `synergy.json`. It takes about a minute on a large index; run it in the background and report the
  groups with two or more histories first.
- `sounding synergy --between <repo> <repo> [<repo>...]` answers how much code two or more projects have in common line
  by line, also when no file is identical: the lines each holds alone, and those each pair and all of them share. Use it
  when the person names the projects. `--json` gives the same.

## A question about the code of every project

When the person asks which applications or projects use something, or where in the code something is done
("which applications use base64", "where do we do encoding"), do not grep the disk and do not open repositories one by
one: ask Sounding, which answers from its index of the strings of every file.

- `sounding ask "<the question, as the person asked it>" --json` takes the terms the question asks about (text between
  quotes is kept whole) and returns, per term, the projects under the home that hold it, how many files, the folders
  with most of them and the first `path:line` of each. Read `terms` first: when they are not what the person meant,
  ask again with `--term <text>` (repeatable), which replaces them.
- A term is a whole word, and the parts of a camel-case name count (`base64` is found in `base64Encode`). `encod*`
  finds the words that begin so (`encode`, `encoder`, `encoding`); use it when the whole word finds little.
- `--org <org>` asks one organization; `--all` every repository the index holds, also outside the home;
  `--locations <n>` sets how many files are listed per project (3 by default).
- `pending` above zero means that many file contents are not in the index of strings yet: run `sounding strings` (it
  continues where it stopped) and ask again. `sounding scan` and `sounding repo rescan` fill it for what they read.
- `--scan` reads the HEAD of every repository instead of the index and looks for the term as a literal, with exact
  line counts. It takes minutes on a large home: use it only when the person wants a literal or the lines counted.
- Answer with the projects, most files first, and the paths; say which terms were searched.
"#;

const NEW: &str = r#"description: Create a new project in the right organization, after a questionnaire about what it is
argument-hint: "[name or idea]""#;
const NEW_BODY: &str = "Use the `sounding` skill, section \"A new project\": grill the person about $ARGUMENTS until every \
field is known, show the dry run, ask for the organization, then create it.\n";

const PROJECTS: &str = r#"description: List the person's organizations and projects, or find where one lives
argument-hint: "[org or project]""#;
const PROJECTS_BODY: &str =
    "Use the `sounding` skill, section \"Projects and organizations\", for $ARGUMENTS.\n";

const FEATURE: &str = r#"description: Start a feature on its own branch and worktree, list worktrees, or finish one
argument-hint: "<name> [repo] [done]""#;
const FEATURE_BODY: &str = "Use the `sounding` skill, section \"A feature\", for $ARGUMENTS. Without a repository, use the \
repository of the current folder.\n";

const JANITOR: &str = r#"description: Show the branches and worktrees a repository has piled up, and clean what loses nothing
argument-hint: "[repo | all]""#;
const JANITOR_BODY: &str = "Use the `sounding` skill, section \"Branch cleaning\", for $ARGUMENTS. Show the list before any \
sweep, sweep only when the person says so, and pass `--pushed`, `--gone` or `--stale` only for the classes they \
named.\n";

const SYNERGY: &str = r#"description: Find projects that hold the same code under other names
argument-hint: "[min share, e.g. 0.6]""#;
const SYNERGY_BODY: &str =
    "Use the `sounding` skill, section \"Projects doing the same thing\", for $ARGUMENTS.\n";

const ASK: &str = r#"description: Ask which projects use something, or where in the code something is done
argument-hint: "<question>""#;
const ASK_BODY: &str = "Use the `sounding` skill, section \"A question about the code of every project\", for \
$ARGUMENTS.\n";

/// Every asset of the plugin.
#[must_use]
pub fn all() -> Vec<Asset> {
    vec![
        Asset::new("skills/sounding/SKILL.md", SKILL, SKILL_BODY),
        Asset::new("commands/new.md", NEW, NEW_BODY),
        Asset::new("commands/projects.md", PROJECTS, PROJECTS_BODY),
        Asset::new("commands/feature.md", FEATURE, FEATURE_BODY),
        Asset::new("commands/janitor.md", JANITOR, JANITOR_BODY),
        Asset::new("commands/synergy.md", SYNERGY, SYNERGY_BODY),
        Asset::new("commands/ask.md", ASK, ASK_BODY),
    ]
}
