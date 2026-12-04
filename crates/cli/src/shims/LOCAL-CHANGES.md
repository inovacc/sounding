# LOCAL-CHANGES — scoop-better-shimexe `shim.c`

Deviations from the upstream file at commit `bd14d36a7fd8af7bf8790dd409745e98567ae223`, in the order
they were made. Everything else is byte-for-byte upstream (CRLF kept).

1. **Provenance header** (`//go:build ignore` + a comment block) — inherited from `apps/gitc`, where the
   Go toolchain had to be told not to compile a stray `.c`. Harmless here; kept so the file stays
   identical to gitc's copy and one diff covers both.
2. **`#include <share.h>`** — so `_SH_DENYNO` resolves under the mingw/UCRT toolchain the launcher is
   cross-compiled with (`zig cc`); MSVC exposes it through `<stdio.h>`. Made in gitc, 2026-07.

No behavioural change: the launcher reads `<name>.shim`, execs `path` with `args` plus its own argv,
under a kill-on-close job object, Ctrl+C forwarded, exit code returned.
