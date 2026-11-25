// An agent session is a conversation in Lumi's main message list (Lumi spec 13 section 4, "Messages" row;
// operator, 2026-11-12), with Node's own test runner:
//   node --test test/agentConversation.test.ts
// Pure functions only; the window itself stays UNPROVEN here.
import { test } from "node:test";
import assert from "node:assert/strict";
import type { AgentStep } from "../src/AgentSession.tsx";
import { addAgentSteps, addPersonNote, ensureMessageIds, forPlatformAsk, partyOf, sessionWorking, type Item } from "../src/agentConversation.ts";

const step = (s: Partial<AgentStep> & Pick<AgentStep, "kind">): AgentStep => ({ session: "s1", agent: "sounding", ...s });

test("an agent session's message lands in the main list as the agent's bubble with its verified name", () => {
  const seen = new Set<AgentStep>();
  const message = step({ kind: "session_message", text: "revisa el último commit", message: "m1", granted: true });
  const list = addAgentSteps([], [message], seen);
  assert.equal(list.length, 1);
  assert.equal(partyOf(list[0]), "agent");
  assert.equal(list[0].role, "agent_step");
  // The same step is never added twice, however often the window re-renders.
  assert.equal(addAgentSteps(list, [message], seen).length, 1);
});

test("Lumi's reply to the session is Lumi's bubble in the same list, and work is activity, not a bubble", () => {
  const seen = new Set<AgentStep>();
  const list = addAgentSteps(
    [],
    [
      step({ kind: "session_message", text: "pregunta", message: "m1", granted: true }),
      step({ kind: "session_work", label: "Lumi responde la pregunta" }),
      step({ kind: "session_reply", text: "respuesta", bytes: 9 }),
    ],
    seen,
  );
  assert.deepEqual(list.map(partyOf), ["agent", "activity", "lumi"]);
});

test("grants and pairing stay host-surface cards, never bubbles", () => {
  const seen = new Set<AgentStep>();
  const list = addAgentSteps(
    [],
    [
      step({ kind: "pair", pairing: "p1", code: "12345678" }),
      step({ kind: "scope_request", request: "r1", scope: "history.read" }),
      step({ kind: "session_granted", until: 1 }),
    ],
    seen,
  );
  assert.deepEqual(list.map(partyOf), ["host", "host", "host"]);
});

test("a person message typed during the session is in the same list, after the agent's, as the person's bubble", () => {
  const seen = new Set<AgentStep>();
  const withAgent = addAgentSteps([], [step({ kind: "session_message", text: "haz X", message: "m1", granted: true })], seen);
  const list = addPersonNote(withAgent, "s1", "sounding", "ojo con el módulo Y", 5);
  assert.deepEqual(list.map(partyOf), ["agent", "person"]);
  const person = list[1] as Extract<Item, { role: "user" }>;
  assert.equal(person.content, "ojo con el módulo Y");
  assert.equal(person.session, "s1");
});

test("legacy message ids are assigned deterministically and existing ids survive reload migration", () => {
  const legacy: Item[] = [
    { role: "user", content: "hola" },
    { role: "assistant", content: "respuesta" },
  ];
  const migrated = ensureMessageIds(legacy, "conversation-1");
  assert.deepEqual(migrated.map((item) => "id" in item ? item.id : null), [
    "legacy-conversation-1-0",
    "legacy-conversation-1-1",
  ]);

  const reloaded = ensureMessageIds(migrated, "conversation-1");
  assert.deepEqual(reloaded.map((item) => "id" in item ? item.id : null), [
    "legacy-conversation-1-0",
    "legacy-conversation-1-1",
  ]);
});

test("while the session is working the person writes into it; before and after, the ordinary chat answers", () => {
  const message = step({ kind: "session_message", text: "haz X", message: "m1", granted: true });
  const work = step({ kind: "session_work", label: "Lumi responde la pregunta" });
  assert.equal(sessionWorking([]), null);
  assert.deepEqual(sessionWorking([message, work]), { session: "s1", name: "sounding" });
  assert.equal(sessionWorking([message, work, step({ kind: "session_reply", text: "ok" })]), null);
  assert.equal(sessionWorking([message, work, step({ kind: "session_error", message: "x" })]), null);
});

test("what goes to the platform model is the person's and Lumi's own turns, never an agent's text or a session note", () => {
  const seen = new Set<AgentStep>();
  let list: Item[] = [{ role: "user", content: "hola" }, { role: "assistant", content: "hola, ¿qué necesitas?" }];
  list = addAgentSteps(list, [step({ kind: "session_message", text: "texto del agente", message: "m1", granted: true })], seen);
  list = addPersonNote(list, "s1", "sounding", "nota para la sesión", 5);
  assert.deepEqual(
    forPlatformAsk(list).map((t) => t.content),
    ["hola", "hola, ¿qué necesitas?"],
  );
});

test("clearing the session removes its steps from the list and lets later steps in", () => {
  const seen = new Set<AgentStep>();
  const m = step({ kind: "session_message", text: "a", message: "m1", granted: true });
  let list = addAgentSteps([{ role: "user", content: "hola" }], [m], seen);
  list = addAgentSteps(list, [], seen);
  assert.deepEqual(list.map(partyOf), ["person"]);
  const again = step({ kind: "session_message", text: "b", message: "m2", granted: true });
  assert.deepEqual(addAgentSteps(list, [again], seen).map(partyOf), ["person", "agent"]);
});
