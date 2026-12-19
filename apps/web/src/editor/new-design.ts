// Creating a design (SPEC-EDT-009 FR-63 – FR-67): the size presets of `size-presets.json`,
// the custom size's limits, storing the new project, and "From image…": the artboard's size
// from the image and the image handed over to the editor, which places it once the project
// is open.

import {
  type HostReply,
  type HostRequest,
  ProjectRequestError,
  type ProjectsClient,
} from "@chromavel/engine-client";

import { requestPersistence } from "../features/projects/home-actions";
import presetData from "../features/projects/size-presets.json";
import { t } from "../i18n/messages";

/** The longest side of an artboard, in pixels (NFR-34). */
export const MAX_SIDE = 16384;

export interface SizePreset {
  /** Also the catalog key of its name: `preset.<id>`. */
  id: string;
  category: string;
  width: number;
  height: number;
}

export interface PresetCatalog {
  /** The preset selected when the dialog opens. */
  default: string;
  /** In display order; the catalog key of a title is `preset.category.<id>`. */
  categories: string[];
  presets: SizePreset[];
}

/** The presets of the data file (FR-64). */
export const PRESETS: PresetCatalog = presetData;

/** Whether `value` is a side the custom size accepts (FR-65). */
export function validSide(value: number | null): value is number {
  return value !== null && Number.isInteger(value) && value >= 1 && value <= MAX_SIDE;
}

/** The artboard for an image of `width` × `height`: scaled so that no side exceeds the
 * limit, the longer side to 16,384, rounded to whole pixels, at least one (FR-67). */
export function sizeForImage(width: number, height: number): [number, number] {
  const longer = Math.max(width, height);
  if (longer <= MAX_SIDE) return [width, height];
  const scale = MAX_SIDE / longer;
  return [
    Math.min(MAX_SIDE, Math.max(1, Math.round(width * scale))),
    Math.min(MAX_SIDE, Math.max(1, Math.round(height * scale))),
  ];
}

/** A file's name without its extension (FR-67). */
export function nameFromFile(fileName: string): string {
  const dot = fileName.lastIndexOf(".");
  return dot > 0 ? fileName.slice(0, dot) : fileName;
}

/** White, the new artboard's background (FR-66). */
const WHITE: [number, number, number, number] = [1, 1, 1, 1];

/**
 * Stores a new design named `name` with an artboard of `size` and resolves with its project
 * ID; rejects with a `ProjectRequestError` when it could not be stored.
 */
export async function createDesign(
  projects: Pick<ProjectsClient, "create"> | null,
  { name, size }: { name: string; size: [number, number] },
): Promise<string> {
  if (projects === null) throw new ProjectRequestError({ code: "project.storage_unavailable" });
  // FR-45: in the user's action, without waiting for the answer.
  requestPersistence();
  const record = await projects.create({
    name,
    pageName: t("editor.newDesign.page"),
    artboardName: t("editor.newDesign.artboard"),
    artboardSize: size,
    background: { type: "solid", color: WHITE },
  });
  return record.id;
}

/** The job worker's runner, for reading an image's size (FR-67). */
export type JobRunner = (request: HostRequest) => Promise<HostReply>;

/** An image read for "From image…": its file's bytes and name, and its oriented size. */
export interface ReadImage {
  bytes: Uint8Array;
  name: string;
  width: number;
  height: number;
}

/** A failed import: the engine's error code (SPEC-EDT-004 FR-24). */
export class ImageReadError extends Error {
  readonly code: string;
  constructor(code: string) {
    super(code);
    this.code = code;
  }
}

/** The decoded pixels needed to learn the size: a thumbnail's worth. */
const PROBE_DIMENSION = 64;

/**
 * Imports `file` into the asset store through the job worker and resolves with its
 * oriented size; rejects with an `ImageReadError` when it cannot be imported.
 */
export async function readImage(run: JobRunner | null, file: File): Promise<ReadImage> {
  if (run === null) throw new ImageReadError("asset.storage_failed");
  let bytes: Uint8Array;
  try {
    bytes = new Uint8Array(await file.arrayBuffer());
  } catch {
    throw new ImageReadError("asset.decode_failed");
  }
  // The job takes its bytes; the editor gets its own copy.
  const reply = await run({
    type: "Job",
    job: { type: "ImportAsset", bytes: bytes.slice(), maxDimension: PROBE_DIMENSION },
  });
  if (reply.type === "Failed") throw new ImageReadError(reply.error.code);
  if (reply.type !== "Imported") throw new ImageReadError("asset.storage_failed");
  const { width, height } = reply.asset.image;
  return { bytes, name: file.name, width, height };
}

/** Images waiting for their new project's editor, by project ID. */
const handedOver = new Map<string, { bytes: Uint8Array; name: string }>();

/** Leaves `image` for the editor of project `projectId` to place (FR-67). */
export function handOverImage(projectId: string, image: { bytes: Uint8Array; name: string }) {
  handedOver.set(projectId, image);
}

/** The image left for project `projectId`, taken once. */
export function takeImage(projectId: string): { bytes: Uint8Array; name: string } | null {
  const image = handedOver.get(projectId) ?? null;
  handedOver.delete(projectId);
  return image;
}
