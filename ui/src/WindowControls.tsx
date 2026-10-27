// Minimize, maximize/restore and close for the frameless window: component
// "Hubblr/Window controls" (IG1gDRsAOOHHhyanW2ObUj, node 240:70102), 46x44
// buttons with 10x10 one-pixel strokes; path data copied from its variants.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";

const glyph = (body: string[]) => (
  <svg width="10" height="10" viewBox="-0.5 -0.5 11 11" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
    {body.map((d) => (
      <path key={d} d={d} />
    ))}
  </svg>
);

const MINIMIZE = ["M 0 5 L 10 5"];
const MAXIMIZE = ["M 0 0 L 10 0 L 10 10 L 0 10 Z"];
const RESTORE = ["M 0 2.22 L 7.78 2.22 L 7.78 10 L 0 10 Z", "M 2.22 0 L 10 0 L 10 7.78"];
const CLOSE = ["M 10 0 L 0 10", "M 0 0 L 10 10"];

export function WindowControls() {
  const win = getCurrentWindow();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    const sync = () => win.isMaximized().then(setMaximized, () => {});
    sync();
    win.onResized(sync).then((u) => (unlisten = u), () => {});
    return () => unlisten?.();
  }, [win]);

  return (
    <div className="window-controls">
      <button type="button" aria-label="Minimizar" onClick={() => win.minimize()}>
        {glyph(MINIMIZE)}
      </button>
      <button type="button" aria-label={maximized ? "Restaurar" : "Maximizar"} onClick={() => win.toggleMaximize()}>
        {glyph(maximized ? RESTORE : MAXIMIZE)}
      </button>
      <button type="button" className="close" aria-label="Cerrar" onClick={() => win.close()}>
        {glyph(CLOSE)}
      </button>
    </div>
  );
}
