// Helpers for the adjustment suites (SPEC-IMG-001 T-13, T-14, T-21, T-26): the panel's
// controls by name, a design made "From image…", the version 1 fixture with a stack on its
// image, and opening a file from the home screen. They need no test hooks, so they work on
// the production build too.
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { writeZip, zipEntries } from "./designs";
import { expect, type Page } from "./fixtures";

export const panel = (page: Page) => page.getByRole("complementary", { name: "Properties" });
/** The number field of the parameter named `name`. */
export const field = (page: Page, name: string) =>
  panel(page).getByRole("spinbutton", { name, exact: true });
/** The slider of the parameter named `name`. */
export const rangeOf = (page: Page, name: string) =>
  panel(page).getByRole("slider", { name, exact: true });
/** The visible track of the slider named `name`. */
export const trackOf = (page: Page, name: string) =>
  panel(page)
    .locator("[class*=track]")
    .filter({ has: page.getByRole("slider", { name, exact: true }) });
export const layerRow = (page: Page, name: RegExp) =>
  page.getByRole("treegrid", { name: "Layers" }).getByRole("row", { name });
/** The editor's announcements (SPEC-EDT-005's action announcement). */
export const announcements = (page: Page) =>
  page.getByRole("main", { name: "Canvas" }).locator("[aria-live=polite]");

/** A new design "From image…" with `png` named `name`, its image selected in the layers. */
export async function fromImage(page: Page, name: string, png: Buffer): Promise<void> {
  await page.goto("/");
  await page.getByRole("main").getByRole("button", { name: "New design" }).click();
  const dialog = page.getByRole("dialog", { name: "New design" });
  const chooser = page.waitForEvent("filechooser");
  await dialog.getByRole("button", { name: "From image…" }).click();
  await (await chooser).setFiles({ name: `${name}.png`, mimeType: "image/png", buffer: png });
  await expect(page.getByRole("heading", { level: 1, name })).toBeVisible();
  await expect(page.getByTestId("save-status")).not.toBeEmpty();
  await layerRow(page, new RegExp(`^${name}, image`)).click();
  await expect(rangeOf(page, "Exposure")).toBeVisible();
}

/** The version 1 fixture the CLI's tests write (SPEC-ENG-004 T-5). */
export const FIXTURE = fileURLToPath(
  new URL("../../../tests/fixtures/format/v1/all-kinds.chromavel", import.meta.url),
);
/** The fixture's image node, named "Gradient". */
export const FIXTURE_IMAGE = "00000000000000000000000000000014";

/** The fixture with `stack` as its image's adjustments. */
export async function fixtureWith(stack: unknown[]): Promise<Buffer> {
  const entries = zipEntries(await readFile(FIXTURE));
  const document = JSON.parse(entries.get("document.json")?.toString("utf8") ?? "{}") as unknown;
  let found = false as boolean;
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) {
      value.forEach(visit);
    } else if (value !== null && typeof value === "object") {
      const node = value as Record<string, unknown>;
      if (node.id === FIXTURE_IMAGE && node.kind === "image") {
        node.adjustments = stack;
        found = true;
      }
      Object.values(node).forEach(visit);
    }
  };
  visit(document);
  if (!found) throw new Error("no image in the fixture");
  entries.set("document.json", Buffer.from(JSON.stringify(document)));
  return writeZip(entries);
}

/** The file input in place of the pickers, as `project-files.spec.ts` does; an init script. */
export function withoutPickers() {
  for (const name of ["showSaveFilePicker", "showOpenFilePicker"]) {
    Object.defineProperty(window, name, { value: undefined, configurable: true });
  }
}

/** Opens `file` from the home screen's "Open file…" and waits for the editor. */
export async function openFile(page: Page, file: { name: string; buffer: Buffer }): Promise<void> {
  await page.goto("/");
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("main").getByRole("button", { name: "Open file…" }).click();
  await (
    await chooser
  ).setFiles({ name: file.name, mimeType: "application/octet-stream", buffer: file.buffer });
  await expect(page).toHaveURL(/\/edit\/[0-9a-f-]{36}$/);
  await expect(page.getByTestId("save-status")).not.toBeEmpty();
}
