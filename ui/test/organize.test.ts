// Organizar: the pure part of the suggestion, with Node's own test runner (no new dependency):
//   node --test test/organize.test.ts
// The window itself stays UNPROVEN here.
import { test } from "node:test";
import assert from "node:assert/strict";
import { projectsUnder, suggestionText, verdictLabel, type DuplicatesReport } from "../src/organize.ts";

const report: DuplicatesReport = {
  generated_at: "2026-11-12T00:00:00Z",
  projects: [
    { key: "github:inovacc/omni", org: "inovacc", repo: "omni", canonical: "B:\\projects\\omni", canonical_head: null, canonical_dirty: 0, canonical_stashes: 0,
      copies: [{ root: "B:\\others\\Shared Drive_2\\laptop\\projects\\omni", slug: "x", head: null, branches: [], stashes: 1, dirty: 0, verdict: "aporta", reasons: ["1 stash"] }] },
    { key: "github:a/b", org: "a", repo: "b", canonical: "C:\\x\\b", canonical_head: null, canonical_dirty: 0, canonical_stashes: 0,
      copies: [{ root: "C:\\y\\b", slug: "y", head: null, branches: [], stashes: 0, dirty: 0, verdict: "redundante", reasons: [] }] },
  ],
  nested: [],
  possible_forks: [],
  unclassified: [],
};

test("projectsUnder keeps the projects with a copy inside the folder, whatever the slashes and case", () => {
  assert.deepEqual(projectsUnder(report, "b:/OTHERS/shared drive_2/laptop/projects").map((p) => p.repo), ["omni"]);
  assert.deepEqual(projectsUnder(report, "B:\\others\\Shared Drive_2\\laptop\\projects\\").map((p) => p.repo), ["omni"]);
  assert.deepEqual(projectsUnder(report, "B:\\oth").map((p) => p.repo), []);
});

test("suggestionText speaks in Spanish and agrees in number", () => {
  assert.equal(suggestionText(1, "B:\\p"), "Encontré 1 proyecto con copias repetidas en B:\\p");
  assert.equal(suggestionText(3, "B:\\p"), "Encontré 3 proyectos con copias repetidas en B:\\p");
});

test("verdictLabel", () => {
  assert.equal(verdictLabel("aporta"), "aporta");
});
