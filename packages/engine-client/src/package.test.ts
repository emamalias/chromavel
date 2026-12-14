import { expect, test } from "vitest";

import manifest from "../package.json" with { type: "json" };

test("workspace package is named @chromavel/engine-client", () => {
  expect(manifest.name).toBe("@chromavel/engine-client");
});
