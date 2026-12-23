import { test } from "node:test";
import assert from "node:assert/strict";
import { canonicalRank, splitCanonical, type CanonicalFolders, type Homes } from "../src/canonicalRepo.ts";

const noHomes: Homes = new Map();
const only = (repositories: string | null, workspace: string | null = null): CanonicalFolders => ({ repositories, workspace });

test("a folder one level or three levels deep holds its <org>\\<repo> folders", () => {
  assert.equal(canonicalRank("E:\\code\\acme\\tool", only("E:\\code"), noHomes), 1);
  assert.equal(canonicalRank("E:\\a\\b\\code\\acme\\tool", only("E:\\a\\b\\code"), noHomes), 1);
});

test("case, slashes and trailing separators do not matter", () => {
  assert.equal(canonicalRank("e:\\a\\Code\\acme\\tool", only("E:/A/code/"), noHomes), 1);
  assert.equal(canonicalRank("E:/a/code/acme/tool/", only("e:\\a\\code\\\\"), noHomes), 1);
});

test("an _ folder, the worktrees folder and anything deeper than <org>\\<repo> are not canonical", () => {
  const folders = only("E:\\code", "E:\\work");
  assert.equal(canonicalRank("E:\\code\\_origen\\tool", folders, noHomes), null);
  assert.equal(canonicalRank("E:\\work\\worktrees\\acme_tool_x", folders, noHomes), null);
  assert.equal(canonicalRank("E:\\code\\acme\\tool\\vendor", folders, noHomes), null);
  assert.equal(canonicalRank("E:\\code\\tool", folders, noHomes), null);
});

test("an organization with its own home is canonical there, and only that organization", () => {
  const homes: Homes = new Map([["acme", "f:\\own\\area"]]);
  assert.equal(canonicalRank("F:\\own\\area\\Acme\\tool", only(null), homes), 1);
  assert.equal(canonicalRank("F:\\own\\area\\other\\tool", only(null), homes), null);
});

test("with no folder saved nothing is canonical", () => {
  assert.equal(canonicalRank("D:\\repos\\acme\\tool", only(null), noHomes), null);
  assert.equal(canonicalRank("D:\\repos\\acme\\tool", only(""), noHomes), null);
});

test("the copy in use is the entry, and the one in the folder of every repository goes under it", () => {
  const folders = only("E:\\code", "E:\\work");
  const rows = ["E:\\code\\acme\\tool", "E:\\work\\acme\\tool", "E:\\code\\acme\\alone", "E:\\tmp\\tool"];
  const split = splitCanonical(rows, (r) => canonicalRank(r, folders, noHomes), (r) => r.split("\\").pop() ?? null);
  assert.deepEqual(split.canon, ["E:\\work\\acme\\tool", "E:\\code\\acme\\alone"]);
  assert.deepEqual(split.others, ["E:\\code\\acme\\tool", "E:\\tmp\\tool"]);
});
