import { test } from "node:test";
import assert from "node:assert/strict";
import { resolveCodeLanguage } from "../src/codeLanguage.ts";

test("normalizes loaded language aliases", () => {
  assert.deepEqual(resolveCodeLanguage("TS"), { label: "ts", language: "typescript" });
  assert.deepEqual(resolveCodeLanguage("yml"), { label: "yml", language: "yaml" });
  assert.deepEqual(resolveCodeLanguage("xml"), { label: "xml", language: "markup" });
});

test("unknown languages degrade to plain text without crashing the renderer", () => {
  assert.deepEqual(resolveCodeLanguage("terraform"), { label: "terraform", language: "plain" });
  assert.deepEqual(resolveCodeLanguage(""), { label: "plain", language: "plain" });
});
