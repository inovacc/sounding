import { test } from "node:test";
import assert from "node:assert/strict";
import { formatJsonBlock } from "../src/jsonCode.ts";

test("formatJsonBlock keeps the original JSON source beside its formatted presentation", () => {
  const source = "{\n  \"count\":1,\"name\":\"sample\"\n}\n";
  assert.deepEqual(formatJsonBlock(source), {
    code: '{\n  "count": 1,\n  "name": "sample"\n}',
    source,
  });
});

test("formatJsonBlock declines invalid or non-JSON input", () => {
  assert.equal(formatJsonBlock("{not json}"), null);
  assert.equal(formatJsonBlock("plain text"), null);
});
