// Tests for the Markdown link and anchor check (T-0017, M1.2).
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { describe, expect, test } from "vitest";

import { checkLinks, extractAnchors, extractLinks, markdownFiles, slugify } from "./doc-links.ts";

describe("slugify follows GitHub's heading anchors", () => {
  test.each([
    [
      "M1.2 — Continuous integration and quality gates",
      "m12--continuous-integration-and-quality-gates",
    ],
    ["ADR-019: MIT license for the whole project", "adr-019-mit-license-for-the-whole-project"],
    ["Phase 1 — [Foundation](phase-01-foundation.md)", "phase-1--foundation"],
    ["The `Host` trait", "the-host-trait"],
    ["**Bold** and _emphasis_", "bold-and-emphasis"],
    ["snake_case stays", "snake_case-stays"],
    ["Ünïcode wörds", "ünïcode-wörds"],
  ])("%s", (heading, anchor) => {
    expect(slugify(heading)).toBe(anchor);
  });
});

test("duplicate headings get numbered anchors, and HTML ids count", () => {
  const anchors = extractAnchors(
    '# Notes\n## Notes\n## Notes ##\n<a id="custom"></a>\n```\n# not a heading\n```\n',
  );
  expect([...anchors].sort()).toEqual(["custom", "notes", "notes-1", "notes-2"]);
});

test("links inside code are ignored; inline, image and reference links are found", () => {
  const links = extractLinks(
    [
      '[a](a.md) ![img](i.png "title") `[no](code.md)`',
      "```",
      "[no](fenced.md)",
      "```",
      "[ref]: ref.md#x",
    ].join("\n"),
  );
  expect(links).toEqual([
    { target: "a.md", line: 1 },
    { target: "i.png", line: 1 },
    { target: "ref.md#x", line: 5 },
  ]);
});

describe("checkLinks", () => {
  const root = mkdtempSync(join(tmpdir(), "doc-links-"));
  mkdirSync(join(root, "docs", "sub"), { recursive: true });
  writeFileSync(join(root, "docs", "sub", "target.md"), "# Target heading\n");
  writeFileSync(join(root, "image.png"), "");
  writeFileSync(
    join(root, "docs", "index.md"),
    [
      "# Index",
      "[ok](sub/target.md) [ok](sub/target.md#target-heading) [ok](#index) [ok](sub/) [ok](../image.png)",
      "[external](https://example.com/missing.md) [mail](mailto:someone@example.com)",
      "[missing file](sub/missing.md)",
      "[missing anchor](sub/target.md#nope)",
      "[missing local anchor](#nope)",
    ].join("\n"),
  );

  test("reports only the broken links, with file, line and reason", () => {
    expect(checkLinks(markdownFiles([join(root, "docs")]), root)).toEqual([
      {
        file: join("docs", "index.md"),
        line: 4,
        target: "sub/missing.md",
        reason: "file not found",
      },
      {
        file: join("docs", "index.md"),
        line: 5,
        target: "sub/target.md#nope",
        reason: "anchor not found",
      },
      { file: join("docs", "index.md"), line: 6, target: "#nope", reason: "anchor not found" },
    ]);
  });
});
