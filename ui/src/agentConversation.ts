// An agent session is a conversation inside Lumi's main message list, not a section of its own (Lumi spec 13
// section 4, "Messages" row; operator, 2026-11-12: "deberían ser como dos personas conversando"). The agent's
// messages are its bubbles, Lumi's replies are Lumi's, work is the activity lane, grants and pairing stay host-surface
// cards in the flow, and what the person types while the session works is their bubble in the same list.
// Pure functions: the list is Lumi's own state, this only decides what enters it and who each item belongs to.
import type { AgentStep } from "./AgentSession.tsx";
import type { LumiTurn } from "./api.ts";

export type Item = LumiTurn | { role: "activity"; content: string; at: number } | { role: "agent_step"; step: AgentStep; at: number };
export type Party = "agent" | "lumi" | "person" | "activity" | "host";

/** Adds durable identities to legacy human/Lumi messages when a saved conversation is loaded. */
export function ensureMessageIds(items: Item[], conversationId: string): Item[] {
  let changed = false;
  const migrated = items.map((item, index) => {
    if (item.role !== "user" && item.role !== "assistant") return item;
    if (typeof item.id === "string" && item.id.trim()) return item;
    changed = true;
    return { ...item, id: `legacy-${conversationId}-${index}` };
  });
  return changed ? migrated : items;
}

/** Who an item of the list belongs to. */
export function partyOf(item: Item): Party {
  if (!("step" in item)) return item.role === "user" ? "person" : item.role === "assistant" ? "lumi" : "activity";
  switch (item.step.kind) {
    case "session_message":
      return "agent";
    case "session_reply":
      return "lumi";
    case "session_work":
    case "session_status":
    case "call":
    case "result":
      return "activity";
    default:
      return "host";
  }
}

/** Puts the steps not yet seen at the end of the list, in arrival order. An empty `steps` (the person cleared the
 * session) takes the session's items out and forgets what was seen. */
export function addAgentSteps(items: Item[], steps: AgentStep[], seen: Set<AgentStep>): Item[] {
  if (steps.length === 0) {
    if (seen.size === 0) return items;
    seen.clear();
    return items.filter((i) => i.role !== "agent_step");
  }
  const fresh = steps.filter((s) => !seen.has(s));
  if (fresh.length === 0) return items;
  for (const s of fresh) seen.add(s);
  const now = Date.now();
  return [...items, ...fresh.map((step): Item => ({ role: "agent_step", step, at: now }))];
}

/** The person's message typed into a running agent session: their bubble in the same list. */
export function addPersonNote(items: Item[], session: string, name: string, text: string, _at = Date.now()): Item[] {
  return [...items, { id: crypto.randomUUID(), role: "user", content: text, session, via: name }];
}

/** The session Lumi is working for right now (a work step with no reply or error after it), if any. */
export function sessionWorking(steps: AgentStep[]): { session: string; name: string } | null {
  const open = new Map<string, string>();
  for (const s of steps) {
    if (s.kind === "session_work") open.set(s.session, s.agent);
    else if (s.kind === "session_reply" || s.kind === "session_error") open.delete(s.session);
  }
  const last = [...open.entries()].at(-1);
  return last ? { session: last[0], name: last[1] } : null;
}

/** What goes to the platform model: the person's and Lumi's own turns. An agent's text and a note written into a
 * session never do; the session reads its notes through the host (`session_interject`). */
export function forPlatformAsk(items: Item[]): LumiTurn[] {
  return items.filter((i): i is LumiTurn => "content" in i && (i.role === "user" || i.role === "assistant") && i.session === undefined);
}
