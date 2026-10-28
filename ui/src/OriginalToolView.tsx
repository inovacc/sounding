// The original CodeGraph and Graphify interfaces, unchanged, inside the Conocimiento tab. Each tool runs from its
// vendored source (ui/vendor/codegraph, ui/vendor/graphify) over a copy of the repository's HEAD and serves its own UI
// on loopback; this view only frames it. Which repository the tool reads is not wired to Sounding's selection yet.
import { useState } from "react";

export const ORIGINAL_TOOLS = {
  codegraph: { title: "CodeGraph", url: "http://127.0.0.1:5180/" },
  graphify: { title: "Graphify", url: "http://127.0.0.1:5181/graph.html" },
} as const;

export function OriginalToolView({ tool }: { tool: keyof typeof ORIGINAL_TOOLS }) {
  const { title, url } = ORIGINAL_TOOLS[tool];
  const [reload, setReload] = useState(0);
  return (
    <div className="original-tool">
      <div className="original-tool-bar t-body-sm muted">
        <span>
          {title} original · {url}
        </span>
        <button type="button" className="t-button" onClick={() => setReload((n) => n + 1)}>
          Recargar
        </button>
      </div>
      <iframe key={reload} title={title} src={url} className="original-tool-frame" />
    </div>
  );
}
