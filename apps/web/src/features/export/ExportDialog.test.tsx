// @vitest-environment jsdom
// SPEC-EXP-001 T-19 with a mock engine client: the formats from `ListExporters`; each
// option kind drawn with its control and label; an exporter and an option added by the
// test appear without a change to the component; switching format keeps each format's
// values; the presets and the custom field stay in step; every change queries
// `EstimateExport` and updates the summary; an estimate with an error disables "Export"
// and shows its message; the missing-content note; the request sent by "Export"; running,
// closing and reopening, the status bar's entry; success, failure while closed,
// cancellation; `file.export` enabled only with an artboard.
import {
  createViewModelStores,
  type DocumentInfo,
  type EngineClient,
  type EngineError,
  type Exported,
  type ExporterInfo,
  type ExportRequest,
  type QueryResult,
} from "@chromavel/engine-client";
import { toastQueue } from "@chromavel/ui";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";

import { ServicesContext } from "../../app/services";
import { registerAppCommands } from "../../commands/app-commands";
import { testContext, testServices } from "../../test/services";
import type { ExportFileHandle } from "./deliver";
import { ExportDialog } from "./ExportDialog";
import { ExportStatus } from "./ExportStatus";
import { JPEG, PNG } from "./test-exporters";

/** A third exporter with one option of an unknown name (US-7). */
const RAW: ExporterInfo = {
  id: "test.raw",
  mediaType: "application/octet-stream",
  extension: "raw",
  schema: {
    id: "test.raw",
    params: [{ id: "test.raw.flag", kind: { type: "toggle" }, wide: false }],
  },
  defaults: { "test.raw.flag": true },
  alpha: true,
};

const INFO = {
  id: "doc",
  name: "Poster",
  readOnly: false,
  artboards: [{ id: "a1", page: "p1", name: "Artboard", size: [1920, 1080] }],
  missingAssets: [],
  missingFonts: [],
} as unknown as DocumentInfo;

type Estimate = Extract<QueryResult, { type: "ExportEstimate" }>;

function estimateFor(request: ExportRequest): Estimate {
  const size: [number, number] = [Math.ceil(1920 * request.scale), Math.ceil(1080 * request.scale)];
  if (request.scale > 3) {
    return {
      type: "ExportEstimate",
      size,
      bytes: null,
      max_scale: 3,
      error: {
        code: "export.too_large",
        severity: "warning",
        params: {
          width: size[0],
          height: size[1],
          maxSide: 16384,
          maxPixels: 67108864,
          maxScale: 3,
        },
      },
    };
  }
  return { type: "ExportEstimate", size, bytes: 2_100_000 * request.scale, max_scale: 4 };
}

interface Running {
  request: ExportRequest;
  resolve: (file: Exported) => void;
  reject: (error: EngineError) => void;
  cancel: ReturnType<typeof vi.fn<() => void>>;
}

function setup(
  options: { exporters?: ExporterInfo[]; info?: DocumentInfo; estimate?: typeof estimateFor } = {},
) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({ revision: 1, state: options.info ?? INFO });
  const runs: Running[] = [];
  const estimates: ExportRequest[] = [];
  const client = {
    status: "ready",
    viewModels: stores,
    listExporters: vi.fn(() => Promise.resolve(options.exporters ?? [PNG, JPEG])),
    estimateExport: vi.fn((request: ExportRequest) => {
      estimates.push(request);
      return Promise.resolve((options.estimate ?? estimateFor)(request));
    }),
    export: vi.fn((request: ExportRequest) => {
      const run = { request, cancel: vi.fn<() => void>() } as unknown as Running;
      const result = new Promise<Exported>((resolve, reject) => {
        run.resolve = resolve;
        run.reject = (error) => {
          reject(Object.assign(new Error(error.code), { error }));
        };
      });
      runs.push(run);
      return { task: 1, result, cancel: run.cancel };
    }),
  } as unknown as EngineClient;
  const services = { ...testServices(), client };
  registerAppCommands(services.commands);
  const written: Blob[] = [];
  const handle: ExportFileHandle = {
    name: "Poster.png",
    createWritable: () =>
      Promise.resolve({
        write: (blob: Blob) => {
          written.push(blob);
          return Promise.resolve();
        },
        close: () => Promise.resolve(),
      }),
  };
  const pickers = { showSaveFilePicker: vi.fn(() => Promise.resolve(handle)) };
  services.ui.getState().setExportOpen(true);
  render(
    <ServicesContext value={services}>
      <ExportDialog pickers={pickers} summaryInterval={0} />
      <ExportStatus />
    </ServicesContext>,
  );
  return { stores, services, client, runs, estimates, pickers, written };
}

const summary = () => screen.getByTestId("export-summary").textContent;
const exportButton = () => screen.getByRole("button", { name: "Export" });
const customScale = () =>
  screen.getByRole<HTMLInputElement>("spinbutton", { name: "Custom scale" });
const pressed = () =>
  screen
    .getAllByRole("radio")
    .filter((button) => button.getAttribute("aria-checked") === "true")
    .map((button) => button.textContent);

async function chooseFormat(user: ReturnType<typeof userEvent.setup>, name: string) {
  await user.click(screen.getByRole("button", { name: /Format/ }));
  await user.click(screen.getByRole("option", { name }));
}

afterEach(() => {
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
});

test("SPEC-EXP-001 t19 formats, option controls and labels come from the schemas", async () => {
  const user = userEvent.setup();
  setup({ exporters: [PNG, JPEG, RAW] });
  expect(screen.getByRole("dialog", { name: "Export" })).toBeDefined();
  await waitFor(() => {
    expect(summary()).toBe("1,920 × 1,080 px · about 2.1 MB");
  });
  await user.click(screen.getByRole("button", { name: /Format/ }));
  expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual([
    "PNG",
    "JPEG",
    // No catalog message: the extension in capitals.
    "RAW",
  ]);
  await user.keyboard("{Escape}");
  // PNG: a switch and a select.
  expect(screen.getByLabelText("Transparent background")).toBeDefined();
  expect(screen.getByRole("button", { name: /Compression/ }).textContent).toContain("Balanced");
  // JPEG: a number field with its slider, and a color field.
  await chooseFormat(user, "JPEG");
  expect(screen.getByRole<HTMLInputElement>("spinbutton", { name: "Quality" }).value).toBe("90");
  expect(screen.getByRole("slider", { name: "Quality" })).toBeDefined();
  expect(screen.getByRole("button", { name: /^Background, / })).toBeDefined();
  expect(screen.queryByLabelText("Transparent background")).toBeNull();
  // The test's exporter and its option, labeled by the option's last name.
  await chooseFormat(user, "RAW");
  expect(screen.getByLabelText("flag")).toBeDefined();
});

test("SPEC-EXP-001 t19 focus starts on the format once the exporters are known", async () => {
  setup();
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole("button", { name: /Format/ }));
  });
});

test("SPEC-EXP-001 t19 Enter in a field exports with the value it commits", async () => {
  const user = userEvent.setup();
  const { runs } = setup();
  await waitFor(() => {
    expect(exportButton().hasAttribute("disabled")).toBe(false);
  });
  await user.clear(customScale());
  await user.type(customScale(), "3{Enter}");
  await waitFor(() => {
    expect(runs).toHaveLength(1);
  });
  expect(runs[0]?.request.scale).toBe(3);
});

test("SPEC-EXP-001 t19 focus moves to Cancel export when the export starts, and back after it", async () => {
  const user = userEvent.setup();
  const { runs } = setup();
  await waitFor(() => {
    expect(exportButton().hasAttribute("disabled")).toBe(false);
  });
  await user.click(exportButton());
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Cancel export" }));
  });
  // Cancelled: the settings again, with focus on the format.
  await user.click(screen.getByRole("button", { name: "Cancel export" }));
  act(() => {
    runs[0]?.reject({ code: "export.cancelled", severity: "info" });
  });
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole("button", { name: /Format/ }));
  });
});

test("SPEC-EXP-001 t19 switching format keeps each format's values", async () => {
  const user = userEvent.setup();
  const { estimates } = setup();
  await waitFor(() => {
    expect(estimates.length).toBeGreaterThan(0);
  });
  await user.click(screen.getByRole("button", { name: /Compression/ }));
  await user.click(screen.getByRole("option", { name: "Smallest file" }));
  await chooseFormat(user, "JPEG");
  const quality = screen.getByRole<HTMLInputElement>("spinbutton", { name: "Quality" });
  await user.clear(quality);
  await user.type(quality, "70{Tab}");
  await waitFor(() => {
    expect(estimates.at(-1)?.options).toEqual({
      "chromavel.export.jpeg.quality": 70,
      "chromavel.export.jpeg.background": [1, 1, 1, 1],
    });
  });
  await chooseFormat(user, "PNG");
  expect(screen.getByRole("button", { name: /Compression/ }).textContent).toContain(
    "Smallest file",
  );
  await chooseFormat(user, "JPEG");
  expect(screen.getByRole<HTMLInputElement>("spinbutton", { name: "Quality" }).value).toBe("70");
});

test("SPEC-EXP-001 t19 the presets and the custom field stay in step; each change is estimated", async () => {
  const user = userEvent.setup();
  const { estimates } = setup();
  await waitFor(() => {
    expect(summary()).toBe("1,920 × 1,080 px · about 2.1 MB");
  });
  expect(screen.getByRole("radiogroup", { name: "Scale" })).toBeDefined();
  expect(pressed()).toEqual(["1×"]);
  await user.click(screen.getByRole("radio", { name: "2×" }));
  expect(customScale().value).toBe("2×");
  await waitFor(() => {
    expect(summary()).toBe("3,840 × 2,160 px · about 4.2 MB");
  });
  await user.clear(customScale());
  await user.type(customScale(), "1.5{Tab}");
  // A value that is not a preset leaves no button pressed.
  expect(pressed()).toEqual([]);
  await waitFor(() => {
    expect(summary()).toBe("2,880 × 1,620 px · about 3.2 MB");
  });
  expect(estimates.map((request) => request.scale)).toEqual([1, 2, 1.5]);
  await user.clear(customScale());
  await user.type(customScale(), "0.5{Tab}");
  expect(pressed()).toEqual(["0.5×"]);
});

test("SPEC-EXP-001 t19 an estimate with an error disables Export and shows its message", async () => {
  const user = userEvent.setup();
  setup();
  await waitFor(() => {
    expect(exportButton().hasAttribute("disabled")).toBe(false);
  });
  await user.click(screen.getByRole("radio", { name: "4×" }));
  const message =
    "This image would be 7,680 × 4,320 px. The largest export is 16,384 px per side and 64 megapixels; for this design that is a scale of 3×.";
  await waitFor(() => {
    expect(screen.getByTestId("export-invalid").textContent).toBe(message);
  });
  expect(exportButton().hasAttribute("disabled")).toBe(true);
  const describedBy = exportButton().getAttribute("aria-describedby") ?? "";
  expect(document.getElementById(describedBy)?.textContent).toBe(message);
  await user.click(screen.getByRole("radio", { name: "3×" }));
  await waitFor(() => {
    expect(screen.queryByTestId("export-invalid")).toBeNull();
  });
  expect(exportButton().hasAttribute("disabled")).toBe(false);
});

test("SPEC-EXP-001 t19 a design too large at any scale, and the missing-content note", async () => {
  setup({
    info: { ...INFO, missingAssets: ["a".repeat(64)] },
    estimate: (request) => ({
      type: "ExportEstimate",
      size: [20000 * request.scale, 100],
      bytes: null,
      max_scale: null,
      error: { code: "export.too_large", severity: "warning", params: {} },
    }),
  });
  await waitFor(() => {
    expect(screen.getByTestId("export-invalid").textContent).toBe(
      "This design is too large to export at any scale.",
    );
  });
  expect(
    screen.getByText(
      "Missing images and fonts will be exported as the canvas shows them: images as placeholders, texts in a substitute font.",
    ),
  ).toBeDefined();
});

test("SPEC-EXP-001 t19 Export sends the request; running, closing, reopening, success", async () => {
  const user = userEvent.setup();
  const { runs, services, pickers, written } = setup();
  await waitFor(() => {
    expect(exportButton().hasAttribute("disabled")).toBe(false);
  });
  await user.click(screen.getByRole("radio", { name: "2×" }));
  await user.click(screen.getByLabelText("Transparent background"));
  await user.click(exportButton());
  await waitFor(() => {
    expect(runs).toHaveLength(1);
  });
  expect(pickers.showSaveFilePicker).toHaveBeenCalledOnce();
  expect(runs[0]?.request).toEqual({
    target: { type: "Artboard", id: "a1" },
    scale: 2,
    format: PNG.id,
    options: {
      "chromavel.export.png.transparent": true,
      "chromavel.export.png.compression": "balanced",
    },
  });
  // Running: the progress bar with its stage; the fields disabled; announced.
  const bar = screen.getByRole("progressbar", { name: "Export progress" });
  expect(bar.getAttribute("aria-valuetext")).toBe("Preparing… 0%");
  expect(bar.textContent).toContain("Preparing… 0%");
  expect(screen.getByRole("radio", { name: "1×" }).hasAttribute("disabled")).toBe(true);
  expect(screen.getByText("Export started")).toBeDefined();
  act(() => {
    services.ui.getState().setExporting({
      ...(services.ui.getState().exporting as Extract<
        ReturnType<typeof services.ui.getState>["exporting"],
        { phase: "running" }
      >),
      fraction: 0.4,
      stage: "render",
    });
  });
  expect(screen.getByRole("progressbar").getAttribute("aria-valuetext")).toBe("Rendering… 40%");
  // "Close" hides the dialog; the status bar shows the export and opens it again.
  await user.click(screen.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Exporting… 40%" }));
  expect(screen.getByRole("dialog", { name: "Export" })).toBeDefined();
  expect(screen.getByRole("button", { name: "Cancel export" })).toBeDefined();
  // `Escape` closes without cancelling.
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(runs[0]?.cancel).not.toHaveBeenCalled();
  await act(async () => {
    runs[0]?.resolve({
      bytes: new Uint8Array([1, 2, 3]),
      mediaType: "image/png",
      extension: "png",
      size: [3840, 2160],
      warnings: [],
    });
    await Promise.resolve();
  });
  await waitFor(() => {
    expect(written).toHaveLength(1);
  });
  expect(screen.queryByRole("button", { name: /Exporting/ })).toBeNull();
  expect(toastQueue.visibleToasts.map((toast) => toast.content.title)).toEqual([
    "Exported Poster.png",
  ]);
  // The settings are there again next time (FR-32).
  expect(services.preferences.getState().export?.scale).toBe(2);
});

test("SPEC-EXP-001 t19 a failure while closed reopens the dialog; a cancellation returns to the settings", async () => {
  const user = userEvent.setup();
  const { runs, services } = setup();
  await waitFor(() => {
    expect(exportButton().hasAttribute("disabled")).toBe(false);
  });
  await user.click(exportButton());
  await waitFor(() => {
    expect(runs).toHaveLength(1);
  });
  await user.click(screen.getByRole("button", { name: "Close" }));
  await act(async () => {
    runs[0]?.reject({ code: "export.device_lost", severity: "error" });
    await Promise.resolve();
  });
  await waitFor(() => {
    expect(screen.getByRole("alert").textContent).toBe(
      "The graphics device was reset during the export. Export again.",
    );
  });
  expect(screen.getByRole("dialog", { name: "Export" })).toBeDefined();
  // The settings are enabled again.
  expect(screen.getByRole("radio", { name: "1×" }).hasAttribute("disabled")).toBe(false);
  await user.click(exportButton());
  await waitFor(() => {
    expect(runs).toHaveLength(2);
  });
  await user.click(screen.getByRole("button", { name: "Cancel export" }));
  expect(runs[1]?.cancel).toHaveBeenCalledOnce();
  await act(async () => {
    runs[1]?.reject({ code: "export.cancelled", severity: "info" });
    await Promise.resolve();
  });
  await waitFor(() => {
    expect(screen.getByText("Export cancelled")).toBeDefined();
  });
  expect(screen.queryByRole("alert")).toBeNull();
  expect(services.ui.getState().exportOpen).toBe(true);
  expect(exportButton()).toBeDefined();
});

test("SPEC-EXP-001 t19 file.export is enabled only with an artboard and opens the dialog", () => {
  const services = testServices();
  registerAppCommands(services.commands);
  const ctx = testContext("editor", services);
  const spec = services.commands.getCommand("file.export");
  expect(spec?.isEnabled(ctx)).toBe(false);
  const stores = createViewModelStores();
  const client = { status: "ready", viewModels: stores } as unknown as EngineClient;
  const withEngine = { ...ctx, services: { ...services, client } };
  stores.documentInfo.setState({ revision: 1, state: { ...INFO, artboards: [] } });
  expect(spec?.isEnabled(withEngine)).toBe(false);
  stores.documentInfo.setState({ revision: 2, state: INFO });
  expect(spec?.isEnabled(withEngine)).toBe(true);
  services.commands.runCommand("file.export", withEngine);
  expect(services.ui.getState().exportOpen).toBe(true);
  // Without a document, nothing opens.
  services.ui.getState().setExportOpen(false);
  services.commands.runCommand("file.export", ctx);
  expect(services.ui.getState().exportOpen).toBe(false);
});
