# Knowledge and semantic search
<!-- rev:002 (RFC 3339) 2026-10-28T15:53:36Z -->

Sounding's **Conocimiento** tab contains three graph views, Lumi-authored repository documents, and optional semantic search. Lumi can explain visible nodes and help interpret search results. The graph and its cache are built from the indexed Git `HEAD`; Sounding does not scan or modify the working tree for this feature.

## Views

- **Understand Anything** is the local graph of supported source files. Extraction is the `codegraph` crate of inovacc/crates, CodeGraph's kernel ported to Rust: 20 languages (TypeScript, JavaScript, Java, Python, Go, C, C++, Rust, C#, Ruby, PHP, Swift, Kotlin, R, Lua, Luau, Scala, Dart, with TSX and JSX), their declarations and the edges inside each file. Edges across files are Sounding's interim step, not CodeGraph's resolver: a call, extension, implementation, instantiation or function reference becomes an edge only when exactly one declaration in the repository carries that name. Parameters and import/export statements are not drawn. Limits are 2,000 files, 256 KiB per file, 32 MiB total input and 30,000 graph items; larger inputs may be marked partial, and files the extractor cannot read are counted (`skipped_files`). A map saved by an earlier extractor is rebuilt on its next use.
- **Graphify** renders a Sounding view of the most-connected nodes and their local graph relationships (up to 36 nodes and 120 edges on screen).
- **CodeGraph** groups local graph nodes by repository folder to show module relationships (up to 32 groups).

The Understand Anything viewer and its local layer/tour heuristics are imported under `ui/vendor/understand-anything/`; Sounding adapts its locally parsed graph into that viewer. Graphify and CodeGraph upstream repositories are also present under `ui/vendor/` with their pinned source commits and licences recorded in each `UPSTREAM.toml`. Their current screens are Sounding adapters over the local graph. CodeGraph's extraction kernel runs (ported, above); its TypeScript resolution and Graphify's Python analyzers are not ported yet. The node views use React Flow.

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
