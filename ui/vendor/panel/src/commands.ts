/**
 * The command registry (`spec/13` section 4.1, R-13.29 to R-13.33). One list; `/help`, the listbox and the unknown-command
 * answer read it and nothing else, so a command shown is a command that runs. Pure: no React, no host call.
 */
import type { HostCommand, PanelHost } from "./host";
import type { Strings } from "./i18n";

/** The core names, in the order `/help` lists them (R-13.31). */
export const CORE_NAMES = ["help", "new", "stop", "setup", "debug"] as const;
export type CoreName = (typeof CORE_NAMES)[number];

export interface Command {
  name: string;
  aliases: string[];
  line: string;
  usage: string;
  kind: "action" | "mode";
  /** The core name when the panel runs it itself; absent for a host command. */
  core?: CoreName;
  run?: HostCommand["run"];
}

export interface Registry {
  commands: Command[];
  /** Host commands refused at build because a name or alias is already taken (R-13.31). */
  rejected: string[];
}

const norm = (s: string) => s.trim().replace(/^\//, "").toLowerCase();

/** Builds the registry: the core commands this host can run, the host's own, never a duplicated name or alias. */
export function buildRegistry(host: PanelHost, t: Strings): Registry {
  const core: Command[] = [
    { name: "help", aliases: [], line: t.cmdHelpLine, usage: t.cmdHelpUsage, kind: "action", core: "help" },
    { name: "new", aliases: [], line: t.cmdNewLine, usage: t.cmdNewUsage, kind: "action", core: "new" },
  ];
  core.push({ name: "stop", aliases: [], line: t.cmdStopLine, usage: t.cmdStopUsage, kind: "action", core: "stop" });
  core.push({ name: "setup", aliases: [], line: t.cmdSetupLine, usage: t.cmdSetupUsage, kind: "action", core: "setup" });
  core.push({ name: "debug", aliases: [], line: t.cmdDebugLine, usage: t.cmdDebugUsage, kind: "mode", core: "debug" });

  const taken = new Set<string>();
  const rejected: string[] = [];
  for (const c of core) {
    c.aliases = ((host.commandAliases as Record<string, string[]> | undefined)?.[c.name] ?? []).map(norm).filter((a) => a && !taken.has(a) && a !== c.name);
    taken.add(c.name);
    c.aliases.forEach((a) => taken.add(a));
  }
  // A name a core command could own on another host stays reserved even when it is absent here.
  const reserved = new Set<string>(CORE_NAMES);
  const commands = [...core];
  for (const h of host.commands ?? []) {
    const name = norm(h.name);
    const aliases = h.aliases.map(norm);
    const names = [name, ...aliases];
    if (!name || names.some((n) => taken.has(n) || reserved.has(n)) || new Set(names).size !== names.length) {
      rejected.push(h.name);
      continue;
    }
    names.forEach((n) => taken.add(n));
    commands.push({ name, aliases, line: h.line, usage: h.usage, kind: h.kind, run: h.run });
  }
  return { commands, rejected };
}

/** The command a name or alias belongs to. */
export function find(reg: Registry, name: string): Command | undefined {
  const n = norm(name);
  return reg.commands.find((c) => c.name === n || c.aliases.includes(n));
}

/** What a composer text is (R-13.29). */
export type Parsed =
  | { type: "text"; text: string }
  | { type: "command"; command: Command; args: string }
  | { type: "unknown"; name: string };

export function parse(reg: Registry, input: string): Parsed {
  const text = input.trim();
  if (text.startsWith("//")) return { type: "text", text: text.slice(1) };
  if (!text.startsWith("/")) return { type: "text", text };
  const m = /^\/(\S*)(?:\s+([\s\S]*))?$/.exec(text);
  if (!m || m[1] === "") return { type: "text", text };
  const command = find(reg, m[1]);
  return command ? { type: "command", command, args: (m[2] ?? "").trim() } : { type: "unknown", name: m[1] };
}

/** The rows of the list for the text after the slash: prefix of a name or an alias, at most 8 (R-13.33). */
export function suggest(reg: Registry, query: string): Command[] {
  const q = norm(query);
  return reg.commands.filter((c) => c.name.startsWith(q) || c.aliases.some((a) => a.startsWith(q))).slice(0, 8);
}
