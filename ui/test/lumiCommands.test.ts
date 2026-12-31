// H-081 (Lumi spec/13 section 4.1): Sounding's command registry, with Node's own test runner (no new dependency):
//   node --test test/lumiCommands.test.ts
// Pure functions only; the composer in the real window stays UNPROVEN here.
import { test } from "node:test";
import assert from "node:assert/strict";
import { COMMANDS, filterCommands, findCommand, helpRows, listFor, parseCommand, unknownCommandWords } from "../src/lumiCommands.ts";

test("R-13.29: a registered command never becomes a question, an unknown one is answered, // escapes", () => {
  assert.deepEqual(parseCommand("/help"), { kind: "action", name: "help", args: "" });
  assert.deepEqual(parseCommand("  /AYUDA setup "), { kind: "action", name: "help", args: "setup" });
  assert.deepEqual(parseCommand("/nueva"), { kind: "action", name: "new", args: "" });
  assert.deepEqual(parseCommand("/configurar"), { kind: "action", name: "setup", args: "" });
  assert.deepEqual(parseCommand("/repo status sounding"), { kind: "action", name: "repo", args: "status sounding" });
  assert.deepEqual(parseCommand("/worktree create sounding task"), { kind: "action", name: "worktree", args: "create sounding task" });
  assert.deepEqual(parseCommand("/autor del libro"), { kind: "unknown", name: "autor" });
  assert.deepEqual(parseCommand("//src/main.rs falla"), { kind: "send", text: "/src/main.rs falla" });
  assert.deepEqual(parseCommand("explica /help"), { kind: "send", text: "explica /help" });
  assert.equal(unknownCommandWords("x"), "Comando desconocido: /x · /help lista los comandos");
});

test("R-13.30: /help lists exactly the registry, and every listed command parses as a command", () => {
  const rows = helpRows();
  assert.ok(rows);
  assert.deepEqual(rows.map((r) => r.command), COMMANDS.map((c) => `/${c.name}`));
  for (const r of rows) assert.notEqual(parseCommand(r.command).kind, "unknown");
  assert.deepEqual(helpRows("nueva"), [{ command: "/new", line: "Empieza una conversación nueva, como «Nueva conversación». También: /nueva." }]);
  assert.equal(helpRows("nada"), null);
});

test("no name or alias twice; no usage asks for a secret (R-13.32)", () => {
  const all = COMMANDS.flatMap((c) => [c.name, ...c.aliases]);
  assert.equal(new Set(all).size, all.length);
  for (const c of COMMANDS) assert.doesNotMatch(c.usage + " " + c.line.replace("clave de plataforma", ""), /pin|contraseña|password|token|código/i);
  assert.equal(findCommand("/HELP")?.name, "help");
  assert.equal(findCommand("nope"), null);
});

test("R-13.33: the list follows a lone /word and closes on anything else", () => {
  assert.deepEqual(listFor("/").map((c) => c.name), ["help", "new", "setup", "doctor", "repos", "repo", "org", "organize", "worktrees", "worktree", "links"]);
  assert.deepEqual(listFor("/con").map((c) => c.name), ["setup"]);
  assert.deepEqual(listFor("/help ").map((c) => c.name), []);
  assert.deepEqual(listFor("hola").map((c) => c.name), []);
  assert.deepEqual(listFor("//").map((c) => c.name), []);
  assert.deepEqual(filterCommands("zz"), []);
});
