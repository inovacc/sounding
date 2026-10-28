# Local changes

This directory contains the complete tracked source from Egonex-AI/Understand-Anything at commit
`4e6d3299017a7432da15957874992837a315c5b4`. The upstream files are preserved verbatim at import.

Sounding-specific integration changes:

- `understand-anything-plugin/packages/dashboard/src/App.tsx`: adds an opt-in `sounding-embed=1`
  mode. It receives validated local graph and theme messages from Sounding and skips the upstream
  viewer-token and HTTP graph-loading path in that mode. Standalone behavior remains in place.
- `understand-anything-plugin/packages/dashboard/src/components/SearchBar.tsx`: forwards Enter on
  the semantic-search mode to the Sounding host; the host routes the question into Lumi.
- `understand-anything-plugin/packages/dashboard/src/index.css` and `themes/theme-engine.ts` are
  integrated with Sounding's existing design tokens and theme state.
- `understand-anything-plugin/packages/core/src/search.ts`: drops an unused cached field so the
  imported source passes Sounding's strict TypeScript no-unused check. Search behavior is unchanged.

The host adapter and Sounding-to-Understand-Anything graph conversion live in
`ui/src/KnowledgeGraphView.tsx`.
