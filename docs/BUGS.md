# Bugs
<!-- rev:003 (RFC 3339) 2026-11-13T16:46:46Z -->

Defects to fix. Limitations accepted on purpose go in [`ISSUES.md`](ISSUES.md).

Open defects found by the Organizar apply of 2026-11-13 on the real index (1401 projects).

| Id | Since | Defect | Evidence |
|---|---|---|---|
| BUG-1 | 2026-11-13 | Organizar: the plan runs on one thread and shows no count; over 4478 indexed repositories it takes about 30 minutes, during which the window says only «calculando el plan» and `organize_progress` shows 0. Every window switch pays it again | Apply of 2026-11-13: runs appeared ~30 min after `organize_apply`; `project_item` checks each copy branch against every target tip (`graph_descendant_of`) sequentially |
| BUG-2 | 2026-11-13 | Organizar: a repository with a file name Windows refuses (trailing space) fails the whole project at checkout instead of leaving that file out of the working tree with a note | Journal: `github:dyammarcano/governanca-contratos-avro`, step `head`: cannot checkout to invalid path `.github/workflows/compile-csharp.yml ` |
| BUG-3 | 2026-11-13 | Organizar: one broken branch in a source (ref that cannot be peeled) fails the whole project instead of skipping that branch with a note | Journal: `ruta:F:_Development\goroot`, `refs/heads/master` cannot be peeled |
| BUG-4 | 2026-11-13 | Organizar: a source with missing objects fails at `mirror` and brings nothing; the branches whose history is complete could still be brought, as the recoverable path does | Journal: 6 projects with `object not found` (athens, conecta-cli, three without origin); 15 by the end of the second apply. **Changed 2026-11-13:** `mirror` retries ref by ref when the whole pack misses an object, brings each complete branch or tag, names the others in the project's conflicts, and `head` checks out a brought branch when the source's HEAD was not brought (test `a_source_with_a_missing_object_brings_its_complete_branches_and_names_the_broken_one`, fails without the change). Not yet run on the real index |
| BUG-5 | 2026-11-13 | Organizar: a destination under a home folder owned by another Windows account fails at `init` with libgit2's ownership check instead of naming the folder and what to do | Journal: `B:/platform/inovacc/crates`, step `init`: is not owned by current user (`code=Owner`) |
