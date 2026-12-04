// H-081 (Lumi spec/13 section 4.1, R-13.29–R-13.34; operator 2026-10-31): commands entered in Lumi's composer. This is
// Sounding's one registry: "/help", the list typed "/" opens and the unknown-command answer read it and nothing else
// (R-13.30). Canonical names from the spec, Spanish aliases Sounding's own (R-13.31). No usage takes a secret (R-13.32):
// "/setup" opens the key form, it never reads a key from the composer.
// The App host handles repository, organization and worktree commands; this module keeps their composer discovery
// and parsing in Lumi. Not registered, because Sounding has nothing behind them yet (a command the list shows must run): "/stop" (a
// question to the platform cannot be cancelled) and "/debug" (no diagnostic mode); the modes "/assisted" and "/auto"
// do not apply (Sounding's turns have no modes).

export type Command = { name: string; aliases: string[]; line: string; usage: string };

export const COMMANDS: Command[] = [
  { name: "help", aliases: ["ayuda"], line: "Lista los comandos; /help <comando> muestra uno.", usage: "/help [comando]" },
  { name: "new", aliases: ["nueva"], line: "Empieza una conversación nueva, como «Nueva conversación».", usage: "/new" },
  { name: "setup", aliases: ["configurar"], line: "Muestra el formulario de la clave de plataforma.", usage: "/setup" },
  { name: "doctor", aliases: ["diagnostico", "diagnóstico"], line: "Comprueba la conexión con la plataforma; si falla, muestra un diagnóstico para copiar. No envía la clave.", usage: "/doctor" },
  { name: "repos", aliases: [], line: "Muestra los repositorios indexados.", usage: "/repos" },
  { name: "repo", aliases: [], line: "Consulta, actualiza o busca en un repositorio indexado.", usage: "/repo <index destination|refresh|status|history|files|diff|search> …" },
  { name: "org", aliases: ["organizacion", "organización"], line: "Agrega e indexa los repositorios públicos de una organización GitHub.", usage: "/org add <nombre|https://github.com/<org>>" },
  { name: "organize", aliases: [], line: "Abre duplicados, plan o estado de organización.", usage: "/organize <duplicates|plan|status>" },
  { name: "worktrees", aliases: [], line: "Lista los worktrees de un repositorio.", usage: "/worktrees <repo>" },
  { name: "worktree", aliases: [], line: "Crea o quita un worktree respetando las reglas de seguridad.", usage: "/worktree <create|remove> …" },
  { name: "links", aliases: ["agents", "vinculos", "vínculos", "agentes"], line: "Lista las instancias de Lumi de este equipo y los agentes vinculados: si están activos, emparejados o esperando emparejarse.", usage: "/links" },
];

export function findCommand(word: string): Command | null {
  const w = word.toLowerCase().replace(/^\//, "");
  return COMMANDS.find((c) => c.name === w || c.aliases.includes(w)) ?? null;
}

/** The list's rows for what follows "/" (a prefix of a name or an alias), in registry order (R-13.33). */
export function filterCommands(prefix: string): Command[] {
  const p = prefix.toLowerCase().replace(/^\//, "");
  return COMMANDS.filter((c) => c.name.startsWith(p) || c.aliases.some((a) => a.startsWith(p)));
}

/** A row of a command's answer; `block` is text shown whole in a box the person can copy (the /doctor diagnosis). */
export type NoteRow = { command: string; line: string; block?: string };

/** What "/help" answers: every command, or one command's usage and aliases; null for a name nobody registered. */
export function helpRows(name?: string): NoteRow[] | null {
  const one = name ? findCommand(name) : null;
  if (name && !one) return null;
  const show = (c: Command): NoteRow => ({
    command: one ? c.usage : `/${c.name}`,
    line: c.line + (c.aliases.length ? ` También: ${c.aliases.map((a) => `/${a}`).join(", ")}.` : ""),
  });
  return one ? [show(one)] : COMMANDS.map(show);
}

export function unknownCommandWords(name: string): string {
  return `Comando desconocido: /${name} · /help lista los comandos`;
}

export type Parsed = { kind: "send"; text: string } | { kind: "action"; name: string; args: string } | { kind: "unknown"; name: string };

/** R-13.29: a registered "/name" first is a command and never reaches the model; an unregistered one is answered
 *  here; "//" sends the rest with one "/" removed. */
export function parseCommand(text: string): Parsed {
  const rest = text.trim();
  if (rest.startsWith("//")) return { kind: "send", text: rest.slice(1) };
  const m = /^\/(\S+)(?=\s|$)\s*/.exec(rest);
  if (!m) return { kind: "send", text: rest };
  const cmd = findCommand(m[1]);
  if (!cmd) return { kind: "unknown", name: m[1] };
  return { kind: "action", name: cmd.name, args: rest.slice(m[0].length).trim() };
}

/** The list's state for a composer value: the matching commands while the value is only "/" and a word. */
export function listFor(value: string): Command[] {
  const m = /^\/([^\s/]*)$/.exec(value);
  return m ? filterCommands(m[1]) : [];
}
