// The built-in exporters as `ListExporters` answers (SPEC-EXP-001 section 6), for the
// export dialog's and delivery's tests.

import type { ExporterInfo } from "@chromavel/engine-client";

export const PNG: ExporterInfo = {
  id: "chromavel.export.png",
  mediaType: "image/png",
  extension: "png",
  schema: {
    id: "chromavel.export.png",
    params: [
      { id: "chromavel.export.png.transparent", kind: { type: "toggle" }, wide: true },
      {
        id: "chromavel.export.png.compression",
        kind: { type: "choice", choices: ["fast", "balanced", "small"] },
        wide: true,
      },
    ],
  },
  defaults: {
    "chromavel.export.png.transparent": false,
    "chromavel.export.png.compression": "balanced",
  },
  alpha: true,
};

export const JPEG: ExporterInfo = {
  id: "chromavel.export.jpeg",
  mediaType: "image/jpeg",
  extension: "jpg",
  schema: {
    id: "chromavel.export.jpeg",
    params: [
      {
        id: "chromavel.export.jpeg.quality",
        kind: {
          type: "number",
          min: 1,
          max: 100,
          step: 1,
          precision: 0,
          unit: "none",
          slider: true,
        },
        wide: true,
      },
      { id: "chromavel.export.jpeg.background", kind: { type: "color", alpha: false }, wide: true },
    ],
  },
  defaults: {
    "chromavel.export.jpeg.quality": 90,
    "chromavel.export.jpeg.background": [1, 1, 1, 1],
  },
  alpha: false,
};
