import { test } from "node:test";
import assert from "node:assert/strict";
import { copyCodeSource } from "../src/codeClipboard.ts";

test("copyCodeSource writes the original source exactly, without presentation markup", async () => {
  const written: string[] = [];
  await copyCodeSource("const answer = 42;\n", { writeText: async (text) => { written.push(text); } });
  assert.deepEqual(written, ["const answer = 42;\n"]);
});
