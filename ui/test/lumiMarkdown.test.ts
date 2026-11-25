import { test } from "node:test";
import assert from "node:assert/strict";
import { isLocalMarkdownImageSource } from "../src/markdownSecurity.ts";

test("markdown image policy excludes remote and network-path resources", () => {
  assert.equal(isLocalMarkdownImageSource("https://example.com/image.png"), false);
  assert.equal(isLocalMarkdownImageSource("//example.com/image.png"), false);
  assert.equal(isLocalMarkdownImageSource("javascript:alert(1)"), false);
});

test("markdown image policy permits bounded local and inline raster resources", () => {
  assert.equal(isLocalMarkdownImageSource("./images/diagram.png"), true);
  assert.equal(isLocalMarkdownImageSource("/assets/diagram.png"), true);
  assert.equal(isLocalMarkdownImageSource("data:image/png;base64,AAAA"), true);
  assert.equal(isLocalMarkdownImageSource(`data:image/png;base64,${"A".repeat(2_000_000)}`), false);
});
