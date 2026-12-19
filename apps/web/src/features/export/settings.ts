// The export dialog's settings (SPEC-EXP-001 FR-28, FR-32): the format, the scale and each
// exporter's option values, restored from the preferences store. A stored value the
// current schemas refuse falls back to the exporter's default, a stored format that is no
// longer offered to the first exporter, and a scale outside FR-1 to 1×. The checks mirror
// the engine's (`chromavel_engine::exporters`), which stays the authority: the dialog only
// avoids sending what would be refused.

import type { ExporterInfo, ParamSpec, ParamValue } from "@chromavel/engine-client";

import type { ExportPreference } from "../../stores/preferences";

/** The scale buttons of section 8. */
export const SCALE_PRESETS = [0.5, 1, 2, 3, 4] as const;
/** FR-1. */
export const MIN_SCALE = 0.5;
export const MAX_SCALE = 4;
/** The custom field's arrow-key step. */
export const SCALE_STEP = 0.25;

export interface ExportSettings {
  /** An exporter's ID; `""` while no exporter is known. */
  format: string;
  scale: number;
  /** By exporter ID, then parameter ID: a value for every option of every exporter. */
  options: Record<string, Record<string, ParamValue>>;
}

/** Whether `scale` is one FR-1 allows, with at most two decimals. */
export function validScale(scale: number | null): scale is number {
  return (
    scale !== null &&
    Number.isFinite(scale) &&
    scale >= MIN_SCALE &&
    scale <= MAX_SCALE &&
    Math.abs(Math.round(scale * 100) - scale * 100) < 1e-9
  );
}

function sameValue(a: ParamValue, b: ParamValue): boolean {
  if (Array.isArray(a) && Array.isArray(b)) return a.every((part, index) => part === b[index]);
  return a === b;
}

/** Whether `kind` takes `value` as it is, nothing clamped (the engine's FR-16 check). */
export function acceptsValue(kind: ParamSpec["kind"], value: ParamValue): boolean {
  switch (kind.type) {
    case "number":
      return (
        typeof value === "number" &&
        Number.isFinite(value) &&
        value >= kind.min &&
        value <= kind.max &&
        (kind.precision !== 0 || Number.isInteger(value))
      );
    case "toggle":
      return typeof value === "boolean";
    case "color":
      return (
        Array.isArray(value) &&
        value.every((part) => Number.isFinite(part) && part >= 0 && part <= 1) &&
        (kind.alpha || value[3] >= 1)
      );
    case "choice":
      return kind.choices.some((choice) => sameValue(choice, value));
    default:
      return false;
  }
}

/** The exporter's options: its defaults, replaced by the `stored` values its schema takes. */
function restoreOptions(
  exporter: ExporterInfo,
  stored: Record<string, ParamValue> | undefined,
): Record<string, ParamValue> {
  const options: Record<string, ParamValue> = { ...exporter.defaults };
  for (const spec of exporter.schema.params) {
    const value = stored?.[spec.id];
    if (value !== undefined && acceptsValue(spec.kind, value)) options[spec.id] = value;
  }
  return options;
}

/** The dialog's settings for `exporters`, from the stored ones where they are still valid. */
export function restoreSettings(
  exporters: readonly ExporterInfo[],
  stored: ExportPreference | undefined,
): ExportSettings {
  const format = exporters.some((exporter) => exporter.id === stored?.format)
    ? (stored?.format ?? "")
    : (exporters[0]?.id ?? "");
  const scale = stored !== undefined && validScale(stored.scale) ? stored.scale : 1;
  const options: ExportSettings["options"] = {};
  for (const exporter of exporters) {
    options[exporter.id] = restoreOptions(exporter, stored?.options[exporter.id]);
  }
  return { format, scale, options };
}
