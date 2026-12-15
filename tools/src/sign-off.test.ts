// Tests for the DCO sign-off check (T-0018, ADR-021, M1.2).
import { expect, test } from "vitest";

import { parseLog, unsignedCommits } from "./sign-off.ts";

const commit = (message: string, authorEmail = "dev@example.com") => ({
  sha: "abc",
  authorEmail,
  message,
});

test("a sign-off by the author passes, case-insensitively", () => {
  expect(unsignedCommits([commit("feat: x\n\nSigned-off-by: Dev <Dev@Example.com>\n")])).toEqual(
    [],
  );
});

test("a missing sign-off fails", () => {
  expect(unsignedCommits([commit("feat: x\n")])).toHaveLength(1);
});

test("a sign-off by someone other than the author fails", () => {
  expect(
    unsignedCommits([commit("feat: x\n\nSigned-off-by: Other <other@example.com>\n")]),
  ).toHaveLength(1);
});

test("the sign-off must be a trailer line, not a mention in the text", () => {
  expect(
    unsignedCommits([commit("feat: x mentions Signed-off-by: Dev <dev@example.com> inline\n")]),
  ).toHaveLength(1);
});

test("git log output is parsed into commits", () => {
  const log =
    "a1\x00one@example.com\x00feat: one\n\nbody\n\x1e\nb2\x00two@example.com\x00fix: two\n\x1e\n";
  expect(parseLog(log)).toEqual([
    { sha: "a1", authorEmail: "one@example.com", message: "feat: one\n\nbody\n" },
    { sha: "b2", authorEmail: "two@example.com", message: "fix: two\n" },
  ]);
});
