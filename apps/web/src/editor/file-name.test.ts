// SPEC-EXP-001 T-12, the suggested names of exports (FR-11): ordinary, empty, long and
// forbidden-character design names; the scale suffix in its shortest decimal form; both
// extensions; the suffix and the extension after the 100-character cut.
import { expect, test } from "vitest";

import { exportFileName, FILE_NAME_LIMIT, projectFileName } from "./file-name";

const UNTITLED = "Untitled design";

test("SPEC-EXP-001 t12 the design's name, the scale's suffix and the extension", () => {
  expect(exportFileName("Poster", 1, "png", UNTITLED)).toBe("Poster.png");
  expect(exportFileName("Poster", 2, "png", UNTITLED)).toBe("Poster@2x.png");
  expect(exportFileName("Poster", 0.5, "jpg", UNTITLED)).toBe("Poster@0.5x.jpg");
  expect(exportFileName("Poster", 1.25, "png", UNTITLED)).toBe("Poster@1.25x.png");
  expect(exportFileName("Poster", 1.5, "jpg", UNTITLED)).toBe("Poster@1.5x.jpg");
  expect(exportFileName("Poster", 4, "jpg", UNTITLED)).toBe("Poster@4x.jpg");
});

test("SPEC-EXP-001 t12 empty and forbidden-character names follow the project file's rule", () => {
  expect(exportFileName("", 2, "png", UNTITLED)).toBe("Untitled design@2x.png");
  expect(exportFileName("   ", 1, "png", UNTITLED)).toBe("Untitled design.png");
  expect(exportFileName('a/b\\c:d*e?f"g<h>i|j', 1, "png", UNTITLED)).toBe(
    "a-b-c-d-e-f-g-h-i-j.png",
  );
  expect(exportFileName("tab\there", 3, "jpg", UNTITLED)).toBe("tab-here@3x.jpg");
  // The same name as "Save to file…" before the dot.
  expect(projectFileName('a/b"c', UNTITLED)).toBe("a-b-c.chromavel");
});

test("SPEC-EXP-001 t12 the suffix and the extension survive the 100-character cut", () => {
  const long = "x".repeat(150);
  const name = exportFileName(long, 2, "png", UNTITLED);
  expect(name).toBe(`${"x".repeat(FILE_NAME_LIMIT)}@2x.png`);
  // Graphemes are not split: 101 flags give 100.
  const flags = "🇫🇷".repeat(101);
  expect(exportFileName(flags, 0.5, "jpg", UNTITLED)).toBe(`${"🇫🇷".repeat(100)}@0.5x.jpg`);
});
