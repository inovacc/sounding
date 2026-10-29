# Knowledge and semantic search
<!-- rev:008 (RFC 3339) 2026-10-29T00:42:52Z -->

Sounding's **Conocimiento** tab contains three graph views, Lumi-authored repository documents, and optional semantic search. Lumi can explain visible nodes and help interpret search results. The graph and its cache are built from the indexed Git `HEAD`; Sounding does not scan or modify the working tree for this feature.

## Views

- **Understand Anything** is the local graph of supported source files. Extraction is the `codegraph` crate of inovacc/crates, CodeGraph's kernel ported to Rust: 20 languages (TypeScript, JavaScript, Java, Python, Go, C, C++, Rust, C#, Ruby, PHP, Swift, Kotlin, R, Lua, Luau, Scala, Dart, with TSX and JSX), their declarations and the edges inside each file. Edges across files are Sounding's interim step, not CodeGraph's resolver: a call, extension, implementation, instantiation or function reference becomes an edge only when exactly one declaration in the repository carries that name. Parameters and import/export statements are not drawn. Limits are 10,000 files, 1 MiB per file (CodeGraph's own limit; a larger file is not parsed and counts in `skipped_files`), 128 MiB total input and 250,000 graph items, and the viewer receives the whole graph (its overview groups it by layer); larger inputs are marked partial, and files the extractor cannot read are counted (`skipped_files`). A map saved by an earlier extractor is rebuilt on its next use.
- **Graphify** is the original Graphify page (`graph.html`, its communities, search and node panel), unchanged.
- **CodeGraph** is the original CodeGraph viewer (Steps, Entry points, Map, Symbol, Flow, Dead code), unchanged.

The Understand Anything viewer and its local layer/tour heuristics are imported under `ui/vendor/understand-anything/`; Sounding adapts its locally parsed graph into that viewer. Graphify and CodeGraph upstream repositories are present under `ui/vendor/` with their pinned source commits and licences recorded in each `UPSTREAM.toml`, and run from there as they are.

All three views follow the repository selected in Sounding and show that repository only:

- Understand Anything receives the selected repository's graph (`knowledge_graph(repoId)`) by `postMessage`, with file-to-file `depends_on` edges derived from the symbol edges that cross files (upstream gets them from its own file analysis), and a diff overlay for **Diff**: the files the HEAD commit changed against its first parent and the declarations inside its hunks, plus the nodes with an edge into them (upstream diffs the working tree; Sounding reads commits only). A merge whose first-parent diff is empty leaves Diff off.
- **Domain** (UA's business view: domains, flows, steps) is written by UA's own `domain-analyzer` agent on the platform (`crates/app/src/ua_ai.rs`), only after the person pressed «Permitir para este repositorio» above the view, and never for a client's repository: a repository whose folder or a remote names `bullla` (more names in `SOUNDING_CLIENT_NAMES`, comma-separated) is refused before anything is sent. What leaves is the graph as the agent's "Option B" reads it: declaration names and kinds, file paths and file-to-file relations, never source text; the request has an upload row like every platform request. The agent answers a compact shape that Sounding expands into UA's domain-graph schema (deviation: the full schema did not fit the platform's answer). The permission is kept in `<index dir>/ua-ai-permissions.json` per repository id and folder and can be withdrawn; the domain graph is kept in the index per repository and HEAD.
- **Layers** come from upstream's local heuristic (by path) until the person has UA's `architecture-analyzer` write them, under the same permission and with the same material: Sounding computes the agent's Phase 1 itself (directory groups under the common prefix, or tests and the rest for a flat project; references between and inside groups; the most referenced files; for up to 200 files, every file with its declarations), and the agent answers which groups and files form each layer, which Sounding expands into UA's layers so every file is in exactly one (deviation: compact answer, as for the domain). Kept per repository and HEAD; they replace the heuristic layers in the Overview.
- **Tour** comes from upstream's heuristic until the person has UA's `tour-builder` write it, under the same permission and with the same material: Sounding computes the agent's Phase 1 over files (scored entry points, the reading order by BFS from the best one, fan-in and fan-out, files that depend on each other, the layers written for this HEAD or else the directory groups, and the declarations of the files named), and the agent answers steps that name file paths, which Sounding turns into node ids and numbers (deviation: compact answer). Kept per repository and HEAD; it replaces the heuristic tour in Learn. UA's node summaries (`file-analyzer`) are not written yet: that agent reads source text, which this permission does not cover.
- For Graphify and CodeGraph (`crates/app/src/original_views.rs`), Sounding writes a copy of the selected repository's indexed `HEAD` under `<index dir>/views/<repository>-<head>/` (the repository itself is only read), runs `graphify extract --code-only` + `graphify cluster-only` and `codegraph init` over that copy the first time, and starts CodeGraph's viewer for that copy. The tab frames one loopback gateway, `127.0.0.1:5180`, which answers for the selected copy only: `/graphify/graph.html` is its Graphify page, everything else goes to its CodeGraph viewer. Selecting another repository stops the previous viewer (and the process it relaunches itself as) before anything else. Responses are not cached and may be framed by Sounding's window only.
- Telemetry (`DO_NOT_TRACK`, `CODEGRAPH_TELEMETRY=0`) and every Graphify LLM backend (`GRAPHIFY_BACKEND=none`) are off. Graphify's page loads its graph library from unpkg.com, as upstream does.
- Development builds only, for now: the tools run from the source checkout (CodeGraph's built `dist/`, Graphify's `.venv`), and CodeGraph needs Node 22 (it refuses newer majors), taken from `SOUNDING_NODE22` or `<index dir>/tools/node22/node.exe`.

CodeGraph's extraction kernel also runs in Rust (ported, above); its TypeScript resolution and Graphify's Python analyzers are not ported yet. The node views use React Flow.

Lumi-authored documents (repository overview, history and C4 diagrams) remain in the local SQLite index. Generating those documents uses the separate Lumi documentation flow described in [`ISSUES.md`](ISSUES.md).

## Semantic indexing and data location

Semantic search is optional and requires a separate explicit confirmation before Sounding sends any indexed source signatures. After confirmation:

1. Sounding takes declaration signatures from the local graph for the selected repository scope. The current limit is 2,000 symbols per indexing request; each sent text is capped at 6,000 bytes.
2. It sends those signatures, file paths and symbol metadata over HTTPS to `ai.inovacc.dev`. The platform's managed vector database applies its configured embedding profile and stores the resulting vectors in the platform, in `local` scope for the configured organization.
3. Sounding sends semantic queries to the same platform vector database and returns matching symbols, paths, lines and similarity scores to the UI.
4. Sounding keeps the graph, and references needed to synchronize/delete remote vector IDs, in its local SQLite index. It does not store vector values there. When indexing a new `HEAD`, Sounding attempts to delete old remote vectors after the replacement is ingested.

Here, **local scope names the platform's vector-data scope; it does not mean the vectors stay on the user's computer**. Repository source files and the parsed graph remain on the device, while the selected signatures and paths leave it after confirmation. Ordinary graph viewing does not perform that upload.

## Configuration and availability

- Save the platform key in Windows Credential Manager under service `sounding`, user `ai.inovacc.dev` (the legacy credential name is documented in the root README).
- Set `SOUNDING_ORGANIZATION_ID` in the environment available to Sounding.
- The organization must have vector database access enabled and a database in `READY` state. If no database exists, Sounding requests a multilingual profile and creates one. The platform may reject this when the feature is disabled or no suitable profile is available.
- Select a repository with an indexed `HEAD`, then request indexing or semantic search from the Knowledge view through Lumi. Before it indexes source signatures, Lumi explains the upload and requires the exact reply `Confirmo el envío de firmas de código a ai.inovacc.dev`. Choose a repository-relative scope (or `all`). Semantic search needs a prior index for the same repository and `HEAD`.

`SOUNDING_ORGANIZATION_ID` is not configured in the environment used for this documentation update. Database readiness, upload, query and stale-vector deletion have therefore not been exercised against a live organization.
