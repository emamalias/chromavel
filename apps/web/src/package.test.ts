import { expect, test } from "vitest";

import manifest from "../package.json" with { type: "json" };

test("workspace package is named @chromavel/web", () => {
  expect(manifest.name).toBe("@chromavel/web");
});
