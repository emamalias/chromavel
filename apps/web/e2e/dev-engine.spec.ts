// SPEC-ENG-003 section 8, "Development panel (M2.3)": `/dev/engine` in the test-hooks build
// shows the stores, exercises the commands through the worker, shows a rejected command's
// catalog message, and lists the bridge messages with their timings.
import { expect, test } from "./fixtures";

test("the engine panel exercises commands and inspects the bridge", async ({ page }) => {
  await page.goto("/dev/engine");
  await expect(page.getByRole("heading", { level: 1, name: "Engine" })).toBeVisible();
  await expect(page.getByText("No document is open.")).toBeVisible();

  const commands = page.getByRole("toolbar", { name: "Commands" });
  await commands.getByRole("button", { name: "New document" }).click();
  const layers = page.getByRole("list", { name: "Layers" });
  await expect(layers.getByRole("button", { name: "Artboard 1 (artboard)" })).toBeVisible();
  await expect(page.getByText("Untitled", { exact: true })).toBeVisible();

  await commands.getByRole("button", { name: "Insert ellipse" }).click();
  const ellipse = layers.getByRole("button", { name: "Ellipse 1 (shape)" });
  await expect(ellipse).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByText("1 layer selected")).toBeVisible();
  await expect(page.getByText("Bounds: 0, 0, 120 × 80")).toBeVisible();

  await commands.getByRole("button", { name: "Duplicate" }).click();
  await expect(layers.getByRole("button", { name: "Ellipse 1 (shape)" })).toHaveCount(2);

  // A rejected command shows its catalog message.
  await commands.getByRole("button", { name: "Ungroup" }).click();
  await expect(page.getByText("Only groups can be ungrouped.")).toBeVisible();

  const history = page.getByRole("toolbar", { name: "History" });
  await history.getByRole("button", { name: "Undo Duplicate layer" }).click();
  await expect(layers.getByRole("button", { name: "Ellipse 1 (shape)" })).toHaveCount(1);
  await expect(history.getByRole("button", { name: "Redo Duplicate layer" })).toBeEnabled();

  // Selecting through the layer list; the selection toggles.
  await ellipse.click();
  await expect(page.getByText("Nothing selected")).toBeVisible();

  const inspector = page.getByRole("table");
  await expect(inspector.getByRole("row").filter({ hasText: "InsertNode" })).toHaveCount(1);
  const result = inspector
    .getByRole("row")
    .filter({ hasText: "command.not_a_group" })
    .getByRole("cell")
    .last();
  await expect(result).toHaveText(/^\d+\.\d ms$/);
});
