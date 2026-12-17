// SPEC-EDT-004 in the browser, against the test-hooks build. T-12: each creation tool from
// the rail or its shortcut draws on the canvas through the engine; the new node is selected
// and the select tool is back; Enter places at the canvas center; one undo step each. T-14:
// keyboard-only creation with the shortcuts, Enter and the tool lock, and axe on the editor
// with a creation tool active.
import { expect, type Page, test } from "./fixtures";
import { expectNoAxeViolations } from "./shell";

interface Row {
  id: string;
  name: string;
  kind: string;
}

async function open(page: Page): Promise<{ x: number; y: number }> {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/edit/new");
  await page.waitForFunction(() => {
    const viewport = window.chromavelTestHooks?.viewport();
    return viewport !== undefined && viewport.canvasSize[0] > 0 && viewport.zoom !== 1;
  });
  const box = await page.getByRole("application", { name: "Canvas" }).boundingBox();
  if (box === null) throw new Error("no canvas");
  // The canvas center, inside the new design's artboard.
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function rows(page: Page): Promise<Row[]> {
  return page.evaluate(() =>
    (window.chromavelTestHooks?.stores().LayerTree ?? []).map((row) => ({
      id: row.id,
      name: row.name,
      kind: row.kind,
    })),
  );
}

async function selected(page: Page): Promise<string[]> {
  return page.evaluate(() => window.chromavelTestHooks?.stores().Selection.ids ?? []);
}

/** The name of the single selected node, or "" while not exactly one node is selected; poll it. */
async function selectedName(page: Page): Promise<string> {
  const ids = await selected(page);
  if (ids.length !== 1) return "";
  const [id] = ids;
  return (await rows(page)).find((row) => row.id === id)?.name ?? "";
}

async function drag(page: Page, from: [number, number], to: [number, number]): Promise<void> {
  await page.mouse.move(from[0], from[1]);
  await page.mouse.down();
  await page.mouse.move(to[0], to[1], { steps: 6 });
  await page.mouse.up();
}

test("t12 each creation tool draws, selects the new node and returns to select", async ({
  page,
}) => {
  const { x, y } = await open(page);
  const rail = page.getByRole("toolbar", { name: "Tools" });
  const select = rail.getByRole("button", { name: "Select" });
  const tools: [string, string][] = [
    ["Rectangle", "r"],
    ["Ellipse", "o"],
    ["Line", "l"],
    ["Polygon", "y"],
    ["Star", "Shift+Y"],
    ["Text", "t"],
  ];
  let count = (await rows(page)).length;
  for (const [index, [name, key]] of tools.entries()) {
    // Alternately from the rail and by the shortcut.
    if (index % 2 === 0) await rail.getByRole("button", { name, exact: true }).click();
    else {
      await page.getByRole("application", { name: "Canvas" }).focus();
      await page.keyboard.press(key);
    }
    await expect(rail.getByRole("button", { name, exact: true })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    const offset = index * 12 - 30;
    await drag(page, [x - 60 + offset, y - 60 + offset], [x + offset, y + offset]);
    await expect.poll(() => selectedName(page)).toBe(`${name} 1`);
    await expect(select).toHaveAttribute("aria-pressed", "true");
    count += 1;
    await expect.poll(async () => (await rows(page)).length).toBe(count);
  }

  // Enter places at the canvas center; Undo removes it in one step.
  await page.getByRole("application", { name: "Canvas" }).focus();
  await page.keyboard.press("r");
  await page.keyboard.press("Enter");
  await expect.poll(() => selectedName(page)).toBe("Rectangle 2");
  await expect.poll(async () => (await rows(page)).length).toBe(count + 1);
  await page.evaluate(() => window.chromavelTestHooks?.dispatch({ type: "Undo" }));
  await expect.poll(async () => (await rows(page)).length).toBe(count);
  await expect.poll(() => selectedName(page)).toBe("Text 1");
});

test("t14 keyboard-only creation with the tool lock, and axe with a creation tool", async ({
  page,
  browserName,
}) => {
  await open(page);
  const rail = page.getByRole("toolbar", { name: "Tools" });
  const canvas = page.getByRole("application", { name: "Canvas" });
  const lock = rail.getByRole("button", { name: "Keep tool active" });
  const before = (await rows(page)).length;

  // The lock by keyboard: focus it in the rail and press Space.
  await lock.focus();
  await page.keyboard.press("Space");
  await expect(lock).toHaveAttribute("aria-pressed", "true");

  await canvas.focus();
  await page.keyboard.press("o");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await rows(page)).length).toBe(before + 2);
  const ellipse = rail.getByRole("button", { name: "Ellipse", exact: true });
  await expect(ellipse).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => selectedName(page)).toBe("Ellipse 2");

  // A full axe run on the editor crashes Firefox's content process (TD-28).
  if (browserName !== "firefox") {
    await expectNoAxeViolations(page, "editor with a creation tool");
  }

  // Escape returns to select; without the lock, the tool returns after one creation.
  await canvas.focus();
  await page.keyboard.press("Escape");
  await expect(rail.getByRole("button", { name: "Select" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await lock.focus();
  await page.keyboard.press("Space");
  await expect(lock).toHaveAttribute("aria-pressed", "false");
  await canvas.focus();
  await page.keyboard.press("t");
  await page.keyboard.press("Enter");
  await expect.poll(() => selectedName(page)).toBe("Text 1");
  await expect(rail.getByRole("button", { name: "Select" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});
