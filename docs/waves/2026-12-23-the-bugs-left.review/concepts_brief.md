# Concepts brief: the bugs left open on 2026-12-23

* **Why these rows.** The operator's goal is «termina todos lo bugs». Every other open bug row carries its change and
  waits for his verdict; these six are the ones a session can still work on.
* **Why five waves.** Six rows, five causes. No two share a file except the command line's list of commands.
* **Order.** 1 first: 36 repositories in their own place are invisible to `duplicates`, `keep` and `plan`, which decide
  about deleting copies. 2 next: every delivery uses it. 3 is small. 4 and 5 add a command each; 5 reaches others only
  with a release.
* **Seen on 2026-12-23.** On scratch copies of `pi-hole\tre`, `git fetch --refetch origin` and a boundary in
  `.git\shallow` followed by `git fetch --unshallow origin` both end with the whole log (182 lines), and
  `--unshallow` removes the mark.
* **Trade-off of 1.3.** Marking first and fetching after leaves an honest repository when origin is gone, but cuts every
  parent of the commit it names: hence decision 2.
* **Trade-off of 3.1.** A list of organizations with their purpose would be exact and would go stale. The words the
  projects use about themselves are read every time.
* **Left out.** A search by similar lines instead of equal ones (4.1), a repair of the 9 other unreadable folders, a
  PATH for every user of the machine.
