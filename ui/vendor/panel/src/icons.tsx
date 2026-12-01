/**
 * The icons of the company set that the panel draws (`spec/13` section 2, section 8): the agent mark, history, collapse
 * (two chevrons toward the edge) and close, camera, microphone, and the status glyphs. Every stroke and fill is `currentColor`, so colour follows `content/text`
 * (R-13.8); the host colours the agent mark with its accent.
 */
import type { SVGProps } from "react";

const base = { width: 16, height: 16, viewBox: "0 0 16 16", fill: "none", "aria-hidden": true, focusable: false } as const;

export const AgentIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <path
      fill="currentColor"
      d="M14.25 1C14.45 1 14.64 1.08 14.78 1.22 14.92 1.36 15 1.55 15 1.75V8.5C15 8.52 15 8.55 15 8.57 14.98 9.32 14.77 10.06 14.39 10.71 14.01 11.37 13.47 11.91 12.82 12.3L8.54 14.85 8.42 14.91C8.27 14.97 8.11 15 7.96 14.99 7.8 14.98 7.65 14.93 7.51 14.85L3.19 12.3C2.57 11.93 2.04 11.41 1.66 10.79 1.28 10.17 1.06 9.47 1.01 8.75L1 8.58C1 8.55 1 8.53 1 8.5V1.75C1 1.55 1.08 1.36 1.22 1.22 1.36 1.08 1.55 1 1.75 1 1.95 1 2.14 1.08 2.28 1.22 2.42 1.36 2.5 1.55 2.5 1.75V5.12C3.26 4.45 4.22 4.06 5.23 4L5.46 4H10.54L10.77 4C11.78 4.05 12.74 4.45 13.5 5.13V1.75C13.5 1.55 13.58 1.36 13.72 1.22 13.86 1.08 14.05 1 14.25 1ZM5.46 5.5C4.81 5.5 4.18 5.71 3.66 6.11 3.15 6.5 2.78 7.05 2.61 7.68 2.44 8.3 2.47 8.97 2.72 9.57 2.96 10.17 3.4 10.67 3.95 11L8.02 13.41 12.05 11.01C12.61 10.68 13.04 10.17 13.29 9.57 13.53 8.97 13.57 8.3 13.39 7.68 13.22 7.05 12.85 6.5 12.33 6.11 11.82 5.71 11.19 5.5 10.54 5.5H5.46ZM10.75 7.5C10.95 7.5 11.14 7.58 11.28 7.72 11.42 7.86 11.5 8.05 11.5 8.25 11.5 8.45 11.42 8.64 11.28 8.78 11.14 8.92 10.95 9 10.75 9H5.25C5.05 9 4.86 8.92 4.72 8.78 4.58 8.64 4.5 8.45 4.5 8.25 4.5 8.05 4.58 7.86 4.72 7.72 4.86 7.58 5.05 7.5 5.25 7.5H10.75Z"
    />
  </svg>
);

export const CloseIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <path stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" d="M4 4l8 8M12 4l-8 8" />
  </svg>
);

/**
 * `Icon/collapse-right` (R-13.35): an arrow toward a bar that stands for the window edge the panel folds into; collapse,
 * not close. Drawn from the rule's words in the 16 px box of the other icons; the Figma vector was not copied. The
 * panel draws it itself, so no host places a glyph of its own inside the panel's button.
 */
export const CollapseIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p} className="lumi-icon-collapse-right">
    <path stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" d="M2.5 8h7.5M7 5l3 3-3 3M13 3.5v9" />
  </svg>
);

export const HistoryIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <path stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" d="M2 3v3h3M2.6 6A6 6 0 1 1 2 8.5M8 4.5V8l2.2 2.2" />
  </svg>
);

export const CameraIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <path stroke="currentColor" strokeWidth="1.5" d="M2 5.5C2 4.7 2.7 4 3.5 4H5.3L6.3 2.5H9.7L10.7 4H12.5C13.3 4 14 4.7 14 5.5V11.5C14 12.3 13.3 13 12.5 13H3.5C2.7 13 2 12.3 2 11.5V5.5Z" />
    <circle cx="8" cy="8.5" r="2.5" stroke="currentColor" strokeWidth="1.5" />
  </svg>
);

export const MicrophoneIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <rect x="5.5" y="1.5" width="5" height="8" rx="2.5" stroke="currentColor" strokeWidth="1.5" />
    <path stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" d="M3 7.5a5 5 0 0 0 10 0M8 12.5v2M6 14.5h4" />
  </svg>
);

export const RobotIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <rect x="2.5" y="5" width="11" height="8" rx="2" stroke="currentColor" strokeWidth="1.5" />
    <path stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" d="M8 2.5V5" />
    <circle cx="6" cy="9" r="0.9" fill="currentColor" />
    <circle cx="10" cy="9" r="0.9" fill="currentColor" />
  </svg>
);

export const CheckIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <circle cx="8" cy="8" r="6.5" fill="currentColor" />
    <path stroke="var(--lumi-surface-panel)" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" d="M5 8.2l2 2 4-4.2" />
  </svg>
);

export const CrossIcon = (p: SVGProps<SVGSVGElement>) => (
  <svg {...base} {...p}>
    <circle cx="8" cy="8" r="6.5" fill="currentColor" />
    <path stroke="var(--lumi-surface-panel)" strokeWidth="1.8" strokeLinecap="round" d="M5.2 8h5.6" />
  </svg>
);
