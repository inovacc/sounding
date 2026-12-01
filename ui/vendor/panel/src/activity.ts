/**
 * The activity lane's steps, folded from progress events and from the person's own presses and nothing else
 * (`spec/22` R-22.4, R-22.10, R-22.22; `spec/13` section 7, R-13.22; L28). No timer appends a step: twenty seconds with no
 * event draw nothing new (R-22.46). A step carries a kind, a tool id and a status, never a prompt, an argument or a result
 * (R-22.5).
 */
import type { ProgressEvent } from "./host";

/** `Lumi/Activity step` kinds a C0 host reaches (`spec/13` section 2): asking, thinking, tool, plus the stop kinds of 2026-10-23. */
export type StepKind = "asking" | "thinking" | "tool" | "stopping" | "control" | "error";
export type StepStatus = "running" | "ok" | "failed";

export interface Step {
  id: number;
  kind: StepKind;
  tool: string | null;
  status: StepStatus;
  /** For `error`: the code the turn ended with. */
  code?: string;
}

/** At most 40 steps are drawn (`spec/13` section 4, "Activity lane"). */
export const MAX_STEPS = 40;

let nextId = 1;

function push(steps: Step[], step: Omit<Step, "id">): Step[] {
  return [...steps, { ...step, id: nextId++ }].slice(-MAX_STEPS);
}

function settle(steps: Step[]): Step[] {
  return steps.map((s) => (s.status === "running" && s.kind !== "stopping" ? { ...s, status: "ok" } : s));
}

/** A question left the panel: the lane starts with the step "asking" (R-22.18). */
export function begin(): Step[] {
  return push([], { kind: "asking", tool: null, status: "running" });
}

/** Folds one progress event into the lane (R-22.22): one step appended or one running step changed. */
export function fold(steps: Step[], event: ProgressEvent): Step[] {
  if (event.phase === "thinking") return push(settle(steps), { kind: "thinking", tool: null, status: "running" });
  if (event.phase === "tool_start" && event.tool) return push(settle(steps), { kind: "tool", tool: event.tool, status: "running" });
  if (event.phase === "tool_done" && event.tool) {
    const status: StepStatus = event.ok ? "ok" : "failed";
    let done = false;
    const next = [...steps].reverse().map((s) => {
      if (!done && s.kind === "tool" && s.tool === event.tool && s.status === "running") {
        done = true;
        return { ...s, status };
      }
      return s;
    });
    return next.reverse();
  }
  return steps;
}

/** The person pressed "Parar": a `control` step (ok) and the declared step `stopping` (running) (`spec/22` R-22.50, R-22.51). */
export function pressStop(steps: Step[]): Step[] {
  return push(push(settle(steps), { kind: "control", tool: null, status: "ok" }), { kind: "stopping", tool: null, status: "running" });
}

/** The turn ended stopped: `stopping` becomes ok (R-22.50). */
export function endStopped(steps: Step[]): Step[] {
  return steps.map((s) => (s.status === "running" ? { ...s, status: "ok" } : s));
}

/** The turn ended with a failure code: what ran is settled and an `error` step shows the code (`spec/13` section 2). */
export function endFailed(steps: Step[], code: string): Step[] {
  return push(settle(steps), { kind: "error", tool: null, status: "failed", code });
}

/** The tool steps of a finished lane, the traces kept under the answer (`spec/13` section 4, "Messages"). */
export function traces(steps: Step[]): { tool: string; ok: boolean }[] {
  return steps.filter((s) => s.kind === "tool" && s.tool).map((s) => ({ tool: s.tool as string, ok: s.status !== "failed" }));
}
