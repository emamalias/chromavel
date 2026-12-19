// @vitest-environment jsdom
// SPEC-EDT-009 T-15, the home screen with a mock client: loading, empty, and a list in order
// with names, relative times and placeholders; the card menu's items; rename with
// validation; delete with its confirmation and hint, and the collection after it;
// duplicate; a locked project refuses with its message (FR-41) while download still works;
// the notes of FR-11, FR-44 and FR-46 with their counts and the storage in use; a `changed`
// message reloads; dropped files are imported and others refused. Also the rules of
// `home-actions` (names, copies, relative times, persistence).

import type { ProjectRecord } from "@chromavel/engine-client";
import { toastQueue } from "@chromavel/ui";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { StartScreen } from "../../app/screens/StartScreen";
import { ServicesContext } from "../../app/services";
import { registerAppCommands } from "../../commands/app-commands";
import type { LockManagerLike } from "../../editor/project-lock";
import { testServices } from "../../test/services";
import { copyName, relativeTime, requestPersistence, validName } from "./home-actions";
import { ProjectGrid } from "./ProjectGrid";

const navigate = vi.fn();
vi.mock("@tanstack/react-router", () => ({ useNavigate: () => navigate }));

const NOW = new Date("2026-12-20T12:00:00Z");

function record(overrides: Partial<ProjectRecord>): ProjectRecord {
  return {
    id: "00000000-0000-4000-8000-000000000001",
    name: "Poster",
    created: "2026-12-01T10:00:00Z",
    modified: "2026-12-20T11:00:00Z",
    size: 100,
    artboard: [1920, 1080],
    formatVersion: 1,
    documentId: "d1",
    assets: [],
    thumbnail: null,
    thumbnailAt: null,
    saveSeq: 1,
    exported: false,
    ...overrides,
  };
}

const POSTER = record({ thumbnail: new Blob(["png"]), thumbnailAt: "2026-12-20T11:00:00Z" });
const FLYER = record({
  id: "00000000-0000-4000-8000-000000000002",
  name: "Flyer",
  modified: "2026-12-18T12:00:00Z",
  artboard: [1080, 1920],
  exported: true,
});

function fakeProjects(initial: ProjectRecord[]) {
  let records = initial;
  const listeners = new Set<(id: string) => void>();
  let release: () => void = () => undefined;
  const fake = {
    setRecords(next: ProjectRecord[]) {
      records = next;
    },
    changed(id: string) {
      for (const listener of listeners) listener(id);
    },
    /** Holds the next `list` until `finish()`. */
    hold() {
      const held = new Promise<void>((done) => {
        release = done;
      });
      fake.list.mockImplementationOnce(async () => {
        await held;
        return records;
      });
    },
    finish() {
      release();
    },
    list: vi.fn(() => Promise.resolve(records)),
    onChanged: vi.fn((listener: (id: string) => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    }),
    estimate: vi.fn(() =>
      Promise.resolve({ usage: 5_000_000, quota: 2_000_000_000, persisted: false }),
    ),
    rename: vi.fn((id: string, name: string) => Promise.resolve(record({ id, name }))),
    duplicate: vi.fn((_id: string, name: string) => Promise.resolve(record({ id: "copy", name }))),
    delete: vi.fn(() => Promise.resolve()),
    pack: vi.fn(() => Promise.resolve({ file: new Uint8Array([1]), missing: 0 })),
    collect: vi.fn(() => Promise.resolve({ assets: 0, directories: 0 })),
    import: vi.fn((name: string) =>
      Promise.resolve({
        record: record({ id: "imported", name }),
        report: {
          sourceVersion: 1,
          migrations: [],
          missingAssets: [],
          damagedAssets: [],
          clean: true,
        },
      }),
    ),
  };
  return fake;
}

type FakeProjects = ReturnType<typeof fakeProjects>;

function home(projects: FakeProjects | null) {
  const services = { ...testServices(), projects: projects as never };
  registerAppCommands(services.commands);
  const user = userEvent.setup();
  render(
    <ServicesContext value={services}>
      <StartScreen />
    </ServicesContext>,
  );
  return { user, services };
}

function toastTitles(): string[] {
  return toastQueue.visibleToasts.map((toast) => (toast.content as { title: string }).title);
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
  URL.createObjectURL = vi.fn(() => "blob:thumbnail");
  URL.revokeObjectURL = vi.fn();
  navigate.mockReset();
});

afterEach(() => {
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
  vi.useRealTimers();
});

test("SPEC-EDT-009 t15 loading, then the designs in order with times and placeholders", async () => {
  const projects = fakeProjects([POSTER, FLYER]);
  projects.hold();
  home(projects);
  expect(screen.getByRole("heading", { level: 2, name: "Your designs" })).toBeTruthy();
  // The status bar is the screen's status; the loading line is plain text.
  expect(screen.getByText("Loading your designs…")).toBeTruthy();
  act(() => {
    projects.finish();
  });
  const list = await screen.findByRole("list", { name: "Designs" });
  const cards = within(list).getAllByRole("listitem");
  expect(cards.map((card) => within(card).getByRole("link").textContent)).toEqual([
    "PosterEdited 1 hour ago",
    "FlyerEdited 2 days ago",
  ]);
  const [poster, flyer] = cards;
  // The thumbnail is decorative; a design without one has an empty placeholder in its shape.
  expect(poster?.querySelector("img")?.getAttribute("src")).toBe("blob:thumbnail");
  expect(poster?.querySelector("img")?.getAttribute("alt")).toBe("");
  expect(flyer?.querySelector("img")).toBeNull();
  const time = flyer?.querySelector("time");
  expect(time?.getAttribute("datetime")).toBe(FLYER.modified);
  expect(time?.getAttribute("title")).toMatch(/2026/);
  expect(poster?.querySelector("a")?.getAttribute("href")).toBe(`/edit/${POSTER.id}`);
  // The idle collection of FR-61 runs once the list is shown (after 1 s without
  // `requestIdleCallback`, as in jsdom).
  await waitFor(
    () => {
      expect(projects.collect).toHaveBeenCalled();
    },
    { timeout: 3000 },
  );
});

test("SPEC-EDT-009 t15 a card opens its design; a change reloads; the empty state", async () => {
  const projects = fakeProjects([POSTER]);
  const { user } = home(projects);
  await user.click(await screen.findByRole("link", { name: /Poster/ }));
  expect(navigate).toHaveBeenCalledWith({
    to: "/edit/$projectId",
    params: { projectId: POSTER.id },
  });

  projects.setRecords([]);
  act(() => {
    projects.changed(POSTER.id);
  });
  expect(await screen.findByRole("heading", { level: 3, name: "No designs yet" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "New design" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Open file…" })).toBeTruthy();
});

test("SPEC-EDT-009 t15 without storage the screen says so and both actions are disabled", () => {
  home(null);
  expect(screen.getByRole("alert").textContent).toContain(
    "Designs can't be stored in this browser window.",
  );
  expect(screen.getByRole("button", { name: "New design" }).hasAttribute("disabled")).toBe(true);
  expect(screen.getByRole("button", { name: "Open file…" }).hasAttribute("disabled")).toBe(true);
});

test("SPEC-EDT-009 t15 the notes: not a backup, the storage in use, nearly full", async () => {
  const projects = fakeProjects([POSTER, FLYER, record({ id: "c", name: "Card" })]);
  home(projects);
  expect(
    await screen.findByText(
      "2 designs are stored only in this browser, which may clear them. Download a copy of what you want to keep.",
    ),
  ).toBeTruthy();
  expect(screen.getByText("Storage in use: 5 MB of 2 GB")).toBeTruthy();
  expect(screen.queryByText(/almost full/)).toBeNull();

  projects.estimate.mockResolvedValue({
    usage: 1_900_000_000,
    quota: 2_000_000_000,
    persisted: true,
  });
  act(() => {
    projects.changed("c");
  });
  expect(await screen.findByText(/Browser storage is almost full/)).toBeTruthy();
  // Persistent storage: the note of FR-46 goes.
  expect(screen.queryByText(/stored only in this browser/)).toBeNull();
});

test("SPEC-EDT-009 t15 the card menu: its items, rename with validation, duplicate", async () => {
  const projects = fakeProjects([POSTER]);
  const { user } = home(projects);
  await user.click(await screen.findByRole("button", { name: "Actions for Poster" }));
  const menu = screen.getByRole("menu");
  expect(
    within(menu)
      .getAllByRole("menuitem")
      .map((item) => item.textContent),
  ).toEqual(["Open", "Rename", "Duplicate", "Download", "Delete"]);
  await user.click(within(menu).getByRole("menuitem", { name: "Rename" }));
  const dialog = screen.getByRole("dialog", { name: "Rename design" });
  const field = within(dialog).getByRole("textbox", { name: "Design name" });
  expect(document.activeElement).toBe(field);
  await user.clear(field);
  await user.keyboard("{Enter}");
  expect(within(dialog).getByRole("alert").textContent).toBe(
    "Enter a name of up to 200 characters.",
  );
  expect(projects.rename).not.toHaveBeenCalled();
  await user.type(field, "  Big poster ");
  await user.keyboard("{Enter}");
  await waitFor(() => {
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  expect(projects.rename).toHaveBeenCalledWith(POSTER.id, "Big poster");
  expect(screen.getByText("Renamed to Big poster")).toBeTruthy();

  await user.click(screen.getByRole("button", { name: "Actions for Poster" }));
  await user.click(screen.getByRole("menuitem", { name: "Duplicate" }));
  await waitFor(() => {
    expect(projects.duplicate).toHaveBeenCalledWith(POSTER.id, "Poster copy");
  });
  expect(await screen.findByText("Duplicated as Poster copy")).toBeTruthy();
});

test("SPEC-EDT-009 t15 delete asks first, with the hint for a design never saved to a file", async () => {
  const projects = fakeProjects([POSTER, FLYER]);
  const { user } = home(projects);
  await user.click(await screen.findByRole("button", { name: "Actions for Poster" }));
  await user.click(screen.getByRole("menuitem", { name: "Delete" }));
  const dialog = screen.getByRole("alertdialog", { name: "Delete “Poster”?" });
  expect(dialog.textContent).toContain("This cannot be undone.");
  expect(dialog.textContent).toContain("download it first");
  // "Cancel" has the initial focus.
  expect(document.activeElement?.textContent).toBe("Cancel");
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(projects.delete).not.toHaveBeenCalled();

  // Flyer was saved to a file: no hint.
  await user.click(screen.getByRole("button", { name: "Actions for Flyer" }));
  await user.click(screen.getByRole("menuitem", { name: "Delete" }));
  const second = screen.getByRole("alertdialog", { name: "Delete “Flyer”?" });
  expect(second.textContent).not.toContain("download it first");
  projects.collect.mockClear();
  await user.click(within(second).getByRole("button", { name: "Delete" }));
  await waitFor(() => {
    expect(projects.delete).toHaveBeenCalledWith(FLYER.id);
  });
  expect(projects.collect).toHaveBeenCalled();
  expect(await screen.findByText("Deleted Flyer")).toBeTruthy();
});

test("SPEC-EDT-009 t15 a design open in another tab refuses changes but downloads", async () => {
  const projects = fakeProjects([POSTER]);
  const held = new Set([`chromavel.project.${POSTER.id}`]);
  const locks: LockManagerLike = {
    request: (name, _options, callback) =>
      Promise.resolve(callback(held.has(name) ? null : { name, mode: "exclusive" })),
  };
  const user = userEvent.setup();
  render(
    <ProjectGrid
      records={[POSTER]}
      thumbnails={new Map()}
      projects={projects}
      locks={locks}
      open={vi.fn()}
      announce={vi.fn()}
      now={NOW}
    />,
  );
  await user.click(screen.getByRole("button", { name: "Actions for Poster" }));
  await user.click(screen.getByRole("menuitem", { name: "Duplicate" }));
  await waitFor(() => {
    expect(toastTitles()).toEqual(["This design is open in another tab."]);
  });
  expect(projects.duplicate).not.toHaveBeenCalled();

  const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
  await user.click(screen.getByRole("button", { name: "Actions for Poster" }));
  await user.click(screen.getByRole("menuitem", { name: "Download" }));
  await waitFor(() => {
    expect(projects.pack).toHaveBeenCalledWith(POSTER.id);
  });
  expect(click).toHaveBeenCalled();
  click.mockRestore();
});

test("SPEC-EDT-009 t15 the context-menu key opens the card's menu", async () => {
  const projects = fakeProjects([POSTER]);
  const { user } = home(projects);
  const link = await screen.findByRole("link", { name: /Poster/ });
  act(() => {
    link.focus();
  });
  await user.keyboard("{Shift>}{F10}{/Shift}");
  expect(await screen.findByRole("menu")).toBeTruthy();
  expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toContain("Rename");
});

test("SPEC-EDT-009 t15 dropped project files are imported; other files are refused", async () => {
  const projects = fakeProjects([POSTER]);
  home(projects);
  await screen.findByRole("list", { name: "Designs" });
  const target = screen.getByRole("main").firstElementChild as HTMLElement;
  const design = new File(["zip"], "Brochure.chromavel");
  const picture = new File(["png"], "photo.png");
  const drop = new Event("drop", { bubbles: true, cancelable: true });
  Object.defineProperty(drop, "dataTransfer", {
    value: { types: ["Files"], files: [design, picture] },
  });
  act(() => {
    target.dispatchEvent(drop);
  });
  expect(drop.defaultPrevented).toBe(true);
  await waitFor(() => {
    expect(projects.import).toHaveBeenCalledWith("Brochure.chromavel", expect.any(Uint8Array));
  });
  expect(toastTitles()).toContain("photo.png is not a .chromavel file.");
  // Exactly one imported: it opens.
  await waitFor(() => {
    expect(navigate).toHaveBeenCalledWith({
      to: "/edit/$projectId",
      params: { projectId: "imported" },
    });
  });
});

test("SPEC-EDT-009 t15 names, copies, relative times and the persistence request", async () => {
  expect(validName("  Poster ")).toBe("Poster");
  expect(validName("   ")).toBeNull();
  expect(validName("é".repeat(200))).toBe("é".repeat(200));
  expect(validName("é".repeat(201))).toBeNull();
  expect(copyName("Poster")).toBe("Poster copy");
  const long = copyName("x".repeat(200));
  expect(Array.from(long)).toHaveLength(200);
  expect(long.endsWith(" copy")).toBe(true);

  expect(relativeTime("2026-12-20T11:59:30Z", NOW)).toBe("now");
  expect(relativeTime("2026-12-20T11:55:00Z", NOW)).toBe("5 minutes ago");
  expect(relativeTime("2026-12-19T12:00:00Z", NOW)).toBe("yesterday");
  expect(relativeTime("2025-12-20T12:00:00Z", NOW)).toBe("last year");

  const storage = {
    persisted: vi.fn(() => Promise.resolve(false)),
    persist: vi.fn(() => new Promise<boolean>(() => undefined)),
  };
  requestPersistence(storage);
  await waitFor(() => {
    expect(storage.persist).toHaveBeenCalledOnce();
  });
  const persisted = { persisted: vi.fn(() => Promise.resolve(true)), persist: vi.fn() };
  requestPersistence(persisted);
  await Promise.resolve();
  await Promise.resolve();
  expect(persisted.persist).not.toHaveBeenCalled();
});
