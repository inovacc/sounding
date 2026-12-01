# panel — the reference Lumi panel
<!-- rev:012 (RFC 3339) 2026-11-25T00:50:11Z -->

Reference code (ADR 0016) for the panel of the `graphical` profile: [`spec/13-design.md`](../../../spec/13-design.md)
sections 3 to 5, 7 and 9 and [`spec/22-presence.md`](../../../spec/22-presence.md) sections 3 and 4, as React 19 components
over one interface the host fills. Derived from the specification and the Figma designs; the text wins on every disagreement.
`"private": true`; never published. Styles use only the [`tokens`](../tokens/README.md) custom properties (R-13.8).

## Use

### Rich content (SPECIFIED, `spec/28`)

`RichContent` is Lumi Core's shared message renderer. It accepts the legacy text body and an optional list of
versioned `LumiContentBlock` values. It renders sanitized Markdown, GFM tables and tasks, safe collapsible sections, local
inline/display math with KaTeX, bounded code, JSON/JSONC/JSON5/YAML/TOML/XML trees, searchable sortable CSV/TSV tables,
and local raster image, audio and video previews without autoplay.
KaTeX's fonts and CSS are bundled locally; untrusted TeX runs with `trust: false`; unknown or invalid blocks become an
observable safe fallback. Code is displayed, copied or exported only through explicit controls and is never executed.
`LumiPanel` routes assistant replies and optional typed blocks through this shared renderer and shows a version badge
from loaded package metadata. `LUMI_CORE_VERSION` reads `package.json`; consuming hosts use that value rather than keeping
a second version string (`spec/28` R-28.9).

Renderer selection uses a version-1 declarative registry. A host may pass a validated registry at runtime with
`rendererRegistry`; the registry can select only packaged implementations (`markdown`, `code`, `json`, `structured`, `table`, `media`, `diagram`, `text`).
Unknown or invalid definitions are ignored, a safe text renderer always remains, and a block's `renderer_id` is a hint
that cannot override a higher-priority compatible match. The registry has no module URL or executable extension path.

### App and agent mentions (PROPOSED, Q-26.39)

A host may provide `PanelHost.mentions()` with its available app and agent entries. The panel offers `@app/<id>` and
`@agent/<id>` completion and passes resolved references as the optional second argument to `send`. This remains a
routing hint: the host must enforce its ordinary capability and authorization checks, and the activity lane reports
actual progress events only. It is gated by `q-26-39` and off by default; it is not part of a conformance level until
Q-26.39 is answered.

```tsx
import "<path>/tokens/src/tokens.css";
import "<path>/panel/src/panel.css";
import { LumiPanel, type PanelHost } from "<path>/panel/src/index";

<LumiPanel host={host} locale="pt-BR" context="Plan Q3 · Orders" toolLabel={(id) => labels[id] ?? id} />
```

The package imports `react` and `react-dom` (19) from the host's own dependencies. Mount it in a column of the window
(R-13.3) that is sized by its content (a flex item that does not grow, or a grid track `auto`), never by a fixed width:
open, the panel gives the column its 416 px (`--lumi-panel-width`), never under 320 px (R-13.4); closed, the panel
draws only the edge tab, which is out of the flow, so the column has no width and the content reaches the window's
right edge. No strip of the tab's width is left beside the content (R-13.3, C-13.3-3). A host whose content is
native, drawn above its page, resizes that content to the window's edge on `setCollapsed(true)` and shows the tab in
a surface of its own above it (C-13.3-2): the package's tab is an element of the page and a native view covers it.

## Seam 4, the window: `PanelHost`

| Member | What the host does | Rule |
|---|---|---|
| `send(text)` | runs one turn; resolves with `{kind:"text", text}` or `{kind:"failure", code}` | `02` section 4 |
| `status()` | says whether a credential and an inference route exist (never a value) | L10 |
| `onProgress(listener)` | delivers the progress event `{phase, tool, ok}` and nothing else; returns the unsubscribe | R-10.35, R-10.18, L10 |
| `stop()` (optional) | stops the running turn at its next stop point; the turn then ends with `host.cancelled` | R-13.7, `02` section 4.6 |
| `capabilities` | `stop`, `capture`, `voice`; a control the host cannot serve is drawn disabled with its reason | R-13.7, R-13.11 |
| `setCollapsed(collapsed)` (optional) | tells the host the person collapsed or reopened the panel; closed, Lumi takes no width, so a host with native content gives that width back to it and shows the tab above it; a host whose column is sized by its content needs nothing | R-13.3, R-13.5 |
| `openSetup()` (optional) | opens the host surface where the app is configured; absent, `/setup` says the app has none | R-13.31 |
| `setDebug(on)` (optional) | switches the full diagnostics view; absent, `/debug` says it is not available | R-13.31 |
| `commands` (optional) | `HostCommand[]`: `{name, aliases, line, usage, kind, run(args)}`; `run`s returned text shows as a local notice marked not from the AI and is never sent; a core name or alias is rejected at registry build (for example `/doctor`) | R-13.30, R-13.31, R-13.37 |
| `commandAliases` (optional) | aliases in the host language for core commands, `{ new: ["nova"] }` | R-13.31 |
| `onNote(listener)` (optional) | delivers `{kind:"show", note:{id, text, mark?, image?}}` or `{kind:"remove", id}`; a note is drawn as a note of the app, its text as written (never Markdown), its picture only from a PNG or JPEG data URL or a `blob:` URL; returns the unsubscribe; read only with the flag on | `26` section 22.5 (PROPOSED, Q-26.26), form of R-13.34; flag `q-26-26` |

## What is drawn

| State or part | Design | Rules | Where |
|---|---|---|---|
| Header (48 px: identity, new conversation, history, collapse), context line, messages, composer | `Lumi/Panel` Idle `152:27` | R-13.7, R-13.13 | `LumiPanel.tsx` |
| Person and Lumi bubbles, Markdown, trace chips | `Lumi/Message` | R-13.7 | `LumiPanel.tsx`, `Markdown.tsx` |
| S09 Turn running: the lane, elapsed time, Stop, one step per progress event | F12 `Thinking`, F13 `Tool activity`, `Lumi/Activity step` | R-13.22, R-22.4, R-22.14, R-22.18, R-22.22, R-22.46, L28 | `activity.ts`, `LumiPanel.tsx` |
| S10 Turn ended without an answer: the traces so far and a callout with the code | F14 `Failed`, F15 `Stopped` | R-02.4, R-02.57, R-02.70 | `LumiPanel.tsx` |
| Composer: 4 000 characters with counter, Enter and Shift+Enter, capture and speak present and disabled with their reason | `Lumi/Panel` Idle | R-13.7, R-13.11 | `LumiPanel.tsx` |
| History of earlier conversations (opened read only, kept for the life of the panel) | header action | R-13.7 | `LumiPanel.tsx` |
| The edge tab (a floating button 28 px wide at the vertical centre of the right edge, busy, a polite announcement); the header's collapse glyph `Icon/collapse-right`, drawn by the panel | `Lumi/Edge tab` `Busy=false`, `Busy=true` | R-13.3, R-13.5, R-13.35 | `LumiPanel.tsx`, `icons.tsx` |
| Commands: one registry (`commands.ts`), `/help`, `/help <name>`, `/new`, `/stop`, `/setup`, `/debug [message]`, host commands, the unknown-command answer, `//`, and the listbox above the composer (8 rows, Up/Down, Tab/Enter, Escape) | none | R-13.29–R-13.33 | `commands.ts`, `LumiPanel.tsx` |
| pt-BR and en for every string | none | `13` section 1, L13 | `i18n.ts` |

## Next (not drawn yet)

| Design | What | Rules |
|---|---|---|
| F03, F04, F05, F26, F27, F10 | action cards: high impact, low impact, send, composite, presentation preference, stale | R-13.10, R-13.18, R-13.19 |
| F01, F02, F06, F07, F08, F09, F11 | gate and host surfaces: not enrolled, enrollment, rotation, recovery, locked, wrong PIN, grants | R-19.* |
| F16, F17, F20, `Lumi/Party mark`, `Busy=peer` | agent session line, party marks, peer call status, the peer edge tab | R-22.1–R-22.3, R-22.13, R-22.15 |
| F18, F19, F21 | pairing, scope request, revealed after hold | R-14.*, R-22.19–R-22.25 |
| F22, F23 | memory candidate, skill review | R-21.* |
| F24, F25, F28, F29 | task running with Pause, authorization invalidated, closure by kind | R-13.20, R-13.21, R-13.23 |
| `Lumi/Voice pill`, the capture editor | recording and annotated images | R-13.11, R-13.12 |
| section 4.1 | `/assisted` and `/auto` (the panel has no turn modes), and the host-side `/debug` turn mode beyond the panel switch | R-13.31 |

The open state is not remembered across runs, and the history lives for the life of the panel (a host-side store is a next
step).

## Flags

One flag exists, `q-26-26`, off by default; a host turns it on with `flags={{ "q-26-26": true }}`. On, the panel reads
`onNote` and draws each note of the app the host hands it (`26` section 22.5, PROPOSED, Q-26.26). Off, it never calls
`onNote` and draws none. A PROPOSED rule (`13` section 3.1) without a flag is not drawn. R-13.34's "not stored in the
history" holds for every note: a new conversation clears the notes of the app, a host command's notice included, and the
history keeps none; a note that arrives while an earlier conversation is open goes to the current one.

## Tests

`npm test` runs [`test/panel.test.tsx`](test/panel.test.tsx) in jsdom, one test per case it can observe, named by the case
id: C-13.7-1, C-13.7-2, C-13.7-4, C-13.4-1 (the scroll rule and the width token, not a measurement), C-13.22-1 (en and pt-BR),
C-22.4-1, C-22.4-2, C-22.46-1, C-13.16-1, C-13.5-1 (tab state, not its pixel width), C-13.3-3 (what the panel draws
when closed and the tab's style rule, not a measured width), C-13.14-1, C-13.8-1; and the halves of
C-13.29-1, C-13.30-1, C-13.31-1, C-13.32-1, C-13.33-1 (`test/commands.test.tsx`); C-13.23-1 (Stop only: no Pause, no task) and C-13.15-2 (a stopped turn, no card) the code can reach. Cases that need a
measured style or a screenshot (C-13.13-1, C-13.12-1), a card, a task or an agent session are left to a later slice.
[`test/notes.test.tsx`](test/notes.test.tsx) holds the tests of the host's note of the app; they are named by the question
(Q-26.26, flag `q-26-26`) because a PROPOSED rule has no conformance case. A test
result is a fact about the code at a commit; only a person declares a level met (`docs/GOVERNANCE.md` section 2).
