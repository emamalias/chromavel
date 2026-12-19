// @vitest-environment jsdom
// SPEC-EDT-009 T-16, the new-design dialog: every preset of the data file under its
// category with its name and size, and a preset added by the test without a change to the
// component; choosing fills the fields; editing selects "Custom"; 0, 16,385, 1.5 and text
// are invalid and disable "Create"; "Create" sends the parameters; a failure stays in the
// dialog; "From image…" with a mock import: the artboard size, the clamp above 16,384, the
// name from the file, and the image handed over for `ImportImage`.

import {
  type HostReply,
  type NewDocumentParams,
  type ProjectRecord,
  ProjectRequestError,
} from "@chromavel/engine-client";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import {
  type JobRunner,
  nameFromFile,
  type PresetCatalog,
  PRESETS,
  sizeForImage,
  takeImage,
} from "../../editor/new-design";
import { failureMessage } from "../../editor/place-images";
import { messageOr, projectErrorMessage } from "../../i18n/messages";
import { NewDesignDialog } from "./NewDesignDialog";

const ID = "00000000-0000-4000-8000-0000000000aa";

function fakeProjects(fail?: string) {
  return {
    create: vi.fn((params: NewDocumentParams) =>
      fail === undefined
        ? Promise.resolve({ id: ID, name: params.name } as ProjectRecord)
        : Promise.reject(new ProjectRequestError({ code: fail })),
    ),
  };
}

function imported(width: number, height: number): HostReply {
  return {
    type: "Imported",
    asset: {
      hash: "h",
      mediaType: "image/png",
      byteLength: 3,
      image: { width, height, has_alpha: false, orientation: 1 },
      animated: false,
      cmyk: false,
    },
    image: { width: 1, height: 1, pixels: new Uint8Array(4) },
  } as unknown as HostReply;
}

function open(
  options: {
    projects?: ReturnType<typeof fakeProjects>;
    presets?: PresetCatalog;
    run?: JobRunner;
    file?: File;
  } = {},
) {
  const projects = options.projects ?? fakeProjects();
  const onCreated = vi.fn();
  const close = vi.fn();
  render(
    <NewDesignDialog
      projects={projects}
      run={options.run ?? null}
      close={close}
      onCreated={onCreated}
      {...(options.presets !== undefined && { presets: options.presets })}
      pickImage={() => Promise.resolve(options.file ?? null)}
    />,
  );
  return { projects, onCreated, close, user: userEvent.setup() };
}

const field = (name: string) => screen.getByRole<HTMLInputElement>("spinbutton", { name });
const nameField = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Name" });
const create = () => screen.getByRole("button", { name: "Create" });
const selected = () =>
  screen
    .getAllByRole("option")
    .filter((option) => option.getAttribute("aria-selected") === "true")
    .map((option) => option.textContent);

test("every preset is listed under its category with its name and size; an added one too", () => {
  const presets: PresetCatalog = {
    ...PRESETS,
    presets: [
      ...PRESETS.presets,
      { id: "test-banner", category: "screen", width: 728, height: 90 },
    ],
  };
  open({ presets });
  expect(PRESETS.presets).toHaveLength(10);
  const number = new Intl.NumberFormat();
  for (const category of presets.categories) {
    const title = messageOr(`preset.category.${category}`, "");
    expect(title).not.toBe("");
    const group = screen.getByRole("group", { name: title });
    const expected = presets.presets
      .filter((preset) => preset.category === category)
      .map(
        (preset) =>
          messageOr(`preset.${preset.id}`, preset.id) +
          `${number.format(preset.width)} × ${number.format(preset.height)} px`,
      );
    expect(
      within(group)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toEqual(expected);
  }
  expect(screen.getByRole("dialog", { name: "New design" })).toBeTruthy();
  expect(nameField().value).toBe("Untitled design");
});

test("Presentation is chosen first; choosing fills the fields; editing selects Custom", async () => {
  const { user } = open();
  expect(selected()).toEqual(["Presentation1,920 × 1,080 px"]);
  expect(field("Width").value).toBe("1920 px");
  expect(field("Height").value).toBe("1080 px");

  await user.click(screen.getByRole("option", { name: /Square post/ }));
  expect(selected()).toEqual(["Square post1,080 × 1,080 px"]);
  expect(field("Width").value).toBe("1080 px");
  expect(field("Height").value).toBe("1080 px");

  await user.clear(field("Height"));
  await user.type(field("Height"), "500{Enter}");
  expect(selected()).toEqual(["Custom1,080 × 500 px"]);
  expect(create().hasAttribute("disabled")).toBe(false);
});

test("0, 16,385, 1.5 and text are invalid and disable Create", async () => {
  const { user } = open();
  for (const text of ["0", "16385", "1.5", "wide"]) {
    await user.clear(field("Width"));
    await user.type(field("Width"), `${text}{Enter}`);
    expect(create().hasAttribute("disabled"), text).toBe(true);
    expect(screen.getAllByText("Enter a whole number from 1 to 16,384").length).toBeGreaterThan(0);
    await user.clear(field("Width"));
    await user.type(field("Width"), "800{Enter}");
    expect(create().hasAttribute("disabled"), `${text}, then 800`).toBe(false);
  }
  await user.clear(nameField());
  expect(create().hasAttribute("disabled")).toBe(true);
});

test("Create sends the parameters with a white background", async () => {
  const { user, projects, onCreated } = open();
  await user.clear(nameField());
  await user.type(nameField(), "Launch");
  await user.click(screen.getByRole("option", { name: /Story/ }));
  await user.click(create());
  await waitFor(() => {
    expect(onCreated).toHaveBeenCalledWith(ID);
  });
  expect(projects.create).toHaveBeenCalledWith({
    name: "Launch",
    pageName: "Page 1",
    artboardName: "Artboard",
    artboardSize: [1080, 1920],
    background: { type: "solid", color: [1, 1, 1, 1] },
  });
  expect(takeImage(ID)).toBeNull();
});

test("a failure is shown in the dialog, which stays open", async () => {
  const { user, onCreated, close } = open({ projects: fakeProjects("project.storage_full") });
  await user.click(create());
  await waitFor(() => {
    expect(screen.getByRole("alert").textContent).toBe(projectErrorMessage("project.storage_full"));
  });
  expect(onCreated).not.toHaveBeenCalled();
  expect(close).not.toHaveBeenCalled();
  expect(create().hasAttribute("disabled")).toBe(false);
});

test("From image: the image's size, the name from the file, and the image handed over", async () => {
  const run = vi.fn<JobRunner>(() => Promise.resolve(imported(1600, 900)));
  const file = new File([new Uint8Array([1, 2, 3])], "Holiday.png", { type: "image/png" });
  const { user, projects, onCreated } = open({ run, file });
  await user.click(screen.getByRole("button", { name: "From image…" }));
  await waitFor(() => {
    expect(onCreated).toHaveBeenCalledWith(ID);
  });
  expect(run.mock.calls[0]?.[0]).toMatchObject({ type: "Job", job: { type: "ImportAsset" } });
  expect(projects.create).toHaveBeenCalledWith(
    expect.objectContaining({ name: "Holiday", artboardSize: [1600, 900] }),
  );
  const image = takeImage(ID);
  expect(image?.name).toBe("Holiday.png");
  expect(Array.from(image?.bytes ?? [])).toEqual([1, 2, 3]);
});

test("From image: a typed name is kept and a side over 16,384 is scaled to the limit", async () => {
  const run = vi.fn<JobRunner>(() => Promise.resolve(imported(40000, 10001)));
  const file = new File([new Uint8Array([1])], "huge.jpg", { type: "image/jpeg" });
  const { user, projects, onCreated } = open({ run, file });
  await user.clear(nameField());
  await user.type(nameField(), "Panorama");
  await user.click(screen.getByRole("button", { name: "From image…" }));
  await waitFor(() => {
    expect(onCreated).toHaveBeenCalled();
  });
  expect(projects.create).toHaveBeenCalledWith(
    expect.objectContaining({ name: "Panorama", artboardSize: [16384, 4096] }),
  );
  takeImage(ID);
});

test("From image: a file that cannot be imported shows its message and creates nothing", async () => {
  const run = vi.fn<JobRunner>(() =>
    Promise.resolve({
      type: "Failed",
      error: { code: "asset.unsupported_format", severity: "error" },
    } as HostReply),
  );
  const file = new File([new Uint8Array([1])], "notes.txt");
  const { user, projects } = open({ run, file });
  await user.click(screen.getByRole("button", { name: "From image…" }));
  await waitFor(() => {
    expect(screen.getByRole("alert").textContent).toBe(
      failureMessage("asset.unsupported_format", "notes.txt"),
    );
  });
  expect(projects.create).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog")).toBeTruthy();
});

test("the artboard of an image and the name of a file", () => {
  expect(sizeForImage(1600, 900)).toEqual([1600, 900]);
  expect(sizeForImage(16384, 16384)).toEqual([16384, 16384]);
  expect(sizeForImage(20000, 30000)).toEqual([10923, 16384]);
  expect(sizeForImage(100000, 1)).toEqual([16384, 1]);
  expect(nameFromFile("Holiday.photo.png")).toBe("Holiday.photo");
  expect(nameFromFile(".png")).toBe(".png");
  expect(nameFromFile("scan")).toBe("scan");
});
