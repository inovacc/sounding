import { test } from "node:test";
import assert from "node:assert/strict";
import { setGroupsCollapsed } from "../src/repoGroupState.ts";

test("collapse and expand all updates every visible-view group and preserves unrelated state", () => {
  const initial = { "repo:one": false, "github:team": true, unrelated: false };
  const keys = ["repo:one", "repo:two", "github:team", "canon:pending"];

  assert.deepEqual(setGroupsCollapsed(initial, keys, true), {
    "repo:one": true,
    "repo:two": true,
    "github:team": true,
    "canon:pending": true,
    unrelated: false,
  });
  assert.deepEqual(setGroupsCollapsed(initial, keys, false), {
    "repo:one": false,
    "repo:two": false,
    "github:team": false,
    "canon:pending": false,
    unrelated: false,
  });
});
