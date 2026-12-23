# Lumi panel snapshot

This package is vendored so Sounding's GitHub build does not depend on an adjacent checkout.

Source path: `inovacc-shared/specs/lumi/core/web/panel`.
Source checkout HEAD when copied: `0d60f0a7ccf95bca78c3a1842b796bd7c81486c7`.
The source working tree had uncommitted changes, including files consumed by Sounding (`RichContent`, `MessageActions` and the Lumi core version export); this snapshot includes that working-tree state as of 2026-12-01.

When the Lumi panel is updated in `inovacc-shared/specs`, reconcile this directory deliberately and record the source commit. Do not restore the old cross-repository `file:` dependency: GitHub's release runner does not have an adjacent specs checkout.

Local change to this snapshot: `jsdom` (development only) is `^31.3.0`, above upstream `^26.0.0`, for GHSA-wp8c-jm64-5g84
(parse5), 2026-12-23. Carry it or drop it when the panel is brought again.
