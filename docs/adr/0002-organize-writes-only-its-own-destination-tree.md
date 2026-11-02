# ADR-0002: Organizar escribe solo en el árbol destino que ella misma crea

## Status

Proposed (2026-11-01, operator's order: *"Quiero que genere todos los planes y especificaciones. No vas a implementar código"*). Becomes Accepted when the operator approves slice 1 of [`../plans/2026-11-01-organize.md`](../plans/2026-11-01-organize.md).

## Context

Sounding's standing boundary ([`../../AGENTS.md`](../../AGENTS.md), "Boundaries") is that **repositories are read, never written**: no code path may write to, fetch into or check out a repository the app analyses.

The operator asked for a feature that goes further than reading (2026-11-01): map a disk, propose one tree `<destino>/<org>/<repo>`, and consolidate every copy of the same repository into one, each copy becoming a branch of the consolidated one, so the duplicated clones on `B:\` (60 repositories cloned more than once, three mirror trees of an older laptop, 353 working trees with uncommitted changes, per `B:\git-inventory-2026-11-01.md`) can be merged and then deleted by hand.

Consolidation needs to **create** repositories and **write** objects and refs into them. Reading the sources (their objects, refs, stashes and working trees) does not.

## Decision

1. The repositories Sounding **analyses** (every root in the index) stay read-only, exactly as today. Organizar never writes to, fetches into, checks out, commits in, stashes in or deletes any of them.
2. Organizar may create and write **only under the destination folder** the person chooses for it (`--dest` on the command line, the folder picker in the window). Inside that folder it creates `<org>/<repo>` repositories, fetches refs *from* the sources *into* them, and writes commits built from a source's working tree *into* them.
3. A destination path that is itself inside an indexed repository, or that already contains a repository Organizar did not create (no `.sounding-organize.json` marker at its root), is refused.
4. Deletion of the sources is never done by Sounding. The apply report names the paths that are now fully represented in the destination; the person deletes them.
5. Nothing is pushed. The destination repositories carry the source's `origin` URL as their `origin` so a later push is the person's explicit act.

## Risks and controls

- **Accidentally writing to a source.** Every write goes through one module (`crates/organize`, see the spec) that opens the destination with its own opener and only ever receives destination paths; the read side keeps using `crates/git::open`. A test asserts the source's `.git` directory bytes (refs, packed-refs, index, HEAD) are unchanged after a full apply.
- **Data loss on re-run.** Apply is idempotent per ref: a ref already present with the same target is skipped, a ref present with a different target is not overwritten but reported; a WIP commit is rebuilt only when the source working tree's hash differs from the one recorded in the marker.
- **Disk.** A full copy of every object is made. The plan reports the estimated size (sum of the sources' `.git` sizes for canonical clones only, since the other copies share most objects) before apply.
- **The boundary text in AGENTS.md** changes from "never written" to "never written, except the destination tree Organizar owns (ADR-0002)". That edit rides in the commit of slice 3, the first one that writes.
