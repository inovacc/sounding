# Concepts brief: what the proofs of 2026-12-22 found

Written from the reading of the registers at 24f2b7a and of the seams each row names; no interview.

## Where the rows come from

The four waves of `docs/waves/2026-12-22-bugs-not-reached.md` ran proofs on staged data and deliveries on GitHub.
Those runs filed four rows (BUG-178 to BUG-181) and left open parts in BUG-177. The operator's goal of 2026-12-22 is
«termina todos lo bugs», so this file takes the bug rows that can be changed and shown without his data, his window
or a decision of his.

## Causes, and why the rows are grouped so

1. **A delivery reads the base before its own merge reached it (BUG-178).** `deliver` fetches before the merge and
   relies on a fast-forward pull of the base checkout to move `origin/<base>` after it. When that pull is skipped, the
   branch is counted against the old base and kept. The same command prints git's failed push bare. Both are in
   `deliver` and its two helpers, so they are one wave.
2. **A branch's name is taken as proof the work was brought (BUG-181).** `plan` and `apply` both stop at «the `wip`
   branch exists». Only `keep` compares trees, which is why nothing is lost; the newer work is just not brought.
3. **A read that fails is taken as «nothing there» (BUG-179 e, BUG-177 b).** A manifest that cannot be read names no
   path; a configuration that cannot be removed is not mentioned. Two crates, one cause, two small changes.
4. **A source found broken never reaches the code that brings whole branches (BUG-180).** The capability exists
   (`mirror`, one pack per reference) and is reached only by a source that scanned healthy. It edits the same two
   files as wave 2, so it follows it.

## Trade-offs

* Wave 1 cannot be shown on GitHub without merging a pull request for the purpose, which the earlier files class as a
  decision. Its proof is a test with the forge replaced plus a reading at the file's own deliveries; the state that
  triggers the defect (a base checkout that cannot be fast-forwarded) is not staged live. The file says so.
* 2.1 keeps the older `wip` branch and adds a second one, instead of moving the first: a branch already pushed is
  never rewritten.
* 3.1 makes a copy wait on a manifest nobody can read. That can keep a copy that could go; it never lets one go.
* 4.1 is the largest item: it gives an unreadable row a place in the plan. It starts with a read (does git open such
  a folder) and is amended if the answer is no.

## Left out, and why

* BUG-93 acts on 86 repositories of the operator in `D:\repos`: his decision.
* BUG-16, BUG-74, BUG-72: a new command or a new kind of evidence each; no proof can be named before a design.
* Parts that need a changed access right, the window, a measurement first (R7), or a message only a reporter has.
