/**
 * The one interface through which the panel talks to its host (seam 4, "the window", `blueprints/README.md`; `spec/10`
 * sections 4.2 to 4.5, R-10.16, R-10.17). A host fills it once; the panel never reaches a platform, a store or a
 * credential itself (L10: only the progress event crosses, content-free).
 */

import type { LumiContentBlock } from "./contentContracts";

/** The progress event in its exact shape, `{phase, tool, ok}` and nothing else (`spec/10` section 5.6, R-10.35, L10). */
export interface ProgressEvent {
  phase: "thinking" | "tool_start" | "tool_done";
  /** The tool's id for the two tool phases, else `null`. */
  tool: string | null;
  /** Whether the tool succeeded; meaningful for `tool_done`. */
  ok: boolean;
}

/** What a send answers: the one full answer, or the code the turn ended with (`spec/02` section 4). */
export type TurnAnswer = { kind: "text"; text: string; content_blocks?: LumiContentBlock[] } | { kind: "failure"; code: string };

/** An app or agent the host allows Lumi's composer to name; the id is stable within that host. */
export interface HostMention { kind: "app" | "agent"; id: string; label: string; available: boolean }

/** The code of a turn the person stopped (`spec/02` section 4.6, `host.cancelled`). */
export const CANCELLED_CODE = "host.cancelled";

/** What the host can do for the panel; a control the host cannot serve is drawn disabled with its reason (R-13.7, R-13.11). */
export interface HostCapabilities {
  /** The host can stop the running turn (R-13.7 "Parar"; `spec/02` section 4.6). */
  stop: boolean;
  /** The host can grab its own window and annotate it (R-13.11). */
  capture: boolean;
  /** The host can record and transcribe speech (R-13.11). */
  voice: boolean;
}

/** What the host knows about the engine, never a secret value: only whether it is ready to answer. */
export interface HostStatus {
  /** A platform credential is stored. */
  credential: boolean;
  /** The platform's inference route is configured. */
  route: boolean;
}

/** A command the host adds to the registry (spec/13 R-13.30, R-13.31). It never takes a core name or alias; it takes no credential (R-13.32). */
export interface HostCommand {
  /** The name after the slash, without it. */
  name: string;
  /** Aliases, for example in the host's language; may be empty. */
  aliases: string[];
  /** One line saying what it does; shown by /help and in the list. */
  line: string;
  /** The usage, for example `/doctor [area]`; names no credential, key or code. */
  usage: string;
  /** `action` acts and sends nothing; `mode` sets how the message after it runs. */
  kind: "action" | "mode";
  /** Runs the command with the text after its name (trimmed, maybe empty). A returned string is shown as a local notice, marked as not from the AI, and never sent. */
  run(args: string): Promise<string | void>;
}

/**
 * A note of the app the host hands the panel outside a command's answer (PROPOSED, `spec/26` section 22.5, Q-26.26; the
 * form of R-13.34; flag `q-26-26`). It is drawn marked as not from the AI, never sent, stored nowhere and cleared by a new conversation.
 */
export interface HostNote {
  /** The host's id for the note; a later note with the same id takes its place. */
  id: string;
  /** Plain text, drawn as written and never as Markdown: it may be words the host did not write (a transcript). */
  text: string;
  /** The host's words for where the note came from and that it was not sent, drawn after the fixed mark. */
  mark?: string;
  /** A picture the host already holds, as a `data:image/png` or `data:image/jpeg` base64 URL or a `blob:` URL; any other source is not drawn. */
  image?: { src: string; alt: string };
}

/** What the host tells the panel about its notes (PROPOSED, `spec/26` section 22.5, Q-26.26): show one, or take one away by its id. */
export type NoteEvent = { kind: "show"; note: HostNote } | { kind: "remove"; id: string };

/** The host side of the panel. */
export interface PanelHost {
  /** Runs one turn and resolves with its answer or failure code; progress arrives through {@link PanelHost.onProgress}. */
  send(text: string, mentions?: HostMention[]): Promise<TurnAnswer>;
  /** The host-declared catalogue offered for `@app/<id>` and `@agent/<id>` (PROPOSED, spec/26 section 26.4). */
  mentions?(): Promise<HostMention[]>;
  /** Reads whether the engine is ready. */
  status(): Promise<HostStatus>;
  /** Subscribes to progress events; returns the unsubscribe function. */
  onProgress(listener: (event: ProgressEvent) => void): () => void;
  /** Subscribes to the host's notes of the app (PROPOSED, `spec/26` section 22.5, Q-26.26; form of R-13.34); returns the unsubscribe function. Read only when the flag `q-26-26` is on. */
  onNote?(listener: (event: NoteEvent) => void): () => void;
  /** Stops the running turn at its next stop point; the turn then ends with {@link CANCELLED_CODE}. Absent when `capabilities.stop` is false. */
  stop?(): Promise<void>;
  /** What the host can do. */
  capabilities: HostCapabilities;
  /**
   * Called when the person collapses or reopens the panel. Closed, Lumi takes no width (R-13.3): the column gives all
   * of it back to the content, and the tab floats over the window's right edge. A host whose content is native resizes
   * that content to the window's edge here and shows the tab in its surface above it; a host whose content is its own
   * page needs nothing, when the panel's column is sized by its content.
   */
  setCollapsed?(collapsed: boolean): void;
  /** Opens the host surface where the app is configured (/setup, R-13.31). Absent: /setup answers that the app has none. */
  openSetup?(): void | Promise<void>;
  /** Switches the full diagnostics view for the next turns (/debug, R-13.31). Absent: /debug says the diagnostics view is not available. */
  setDebug?(on: boolean): void;
  /** The host's own commands, added to the one registry (R-13.30). */
  commands?: HostCommand[];
  /** Aliases in the host's language for core commands, by canonical name, for example `{ new: ["nova"] }`. */
  commandAliases?: Partial<Record<"help" | "new" | "stop" | "setup" | "debug", string[]>>;
}
