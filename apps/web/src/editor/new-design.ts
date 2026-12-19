// "New design" until its dialog arrives (SPEC-EDT-009 step 7, FR-63 in step 16): stores a
// project of the default size at once, so that the editor opens it by its route.

import { ProjectRequestError, type ProjectsClient } from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";

import { requestPersistence } from "../features/projects/home-actions";
import { projectErrorMessage, t } from "../i18n/messages";

/** The default size: the "Presentation" preset (FR-63). */
export const NEW_DESIGN_SIZE: [number, number] = [1920, 1080];

/**
 * Stores a new design and resolves with its project ID; `null`, after a toast with the
 * reason, when it could not be stored.
 */
export async function createDesign(
  projects: Pick<ProjectsClient, "create"> | null,
): Promise<string | null> {
  try {
    if (projects === null) throw new ProjectRequestError({ code: "project.storage_unavailable" });
    // FR-45: in the user's action, without waiting for the answer.
    requestPersistence();
    const record = await projects.create({
      name: t("editor.untitled"),
      pageName: t("editor.newDesign.page"),
      artboardName: t("editor.newDesign.artboard"),
      artboardSize: NEW_DESIGN_SIZE,
    });
    return record.id;
  } catch (error) {
    const code = error instanceof ProjectRequestError ? error.code : "project.storage_failed";
    toastQueue.add({ title: projectErrorMessage(code) }, { timeout: TOAST_TIMEOUT_MS });
    return null;
  }
}
