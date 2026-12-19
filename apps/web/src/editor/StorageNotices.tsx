// The editor's storage notices (SPEC-EDT-009 FR-39, FR-42 – FR-44, section 8): the banner
// of a failed save with "Download a copy" and "Try again", an alert above the canvas row
// until a save completes; the nearly-full warning, dismissed once per tab; and the dialog
// of a lock lost to another tab, which only its buttons close.

import { AlertDialog, Button, TOAST_TIMEOUT_MS, toastQueue, TriangleAlert } from "@chromavel/ui";
import { useStore } from "zustand";

import { useServices } from "../app/services";
import type { CommandContext } from "../commands/context";
import { projectErrorMessage, t } from "../i18n/messages";
import styles from "./Editor.module.css";
import { projectFileName } from "./file-name";
import type { ProjectSession } from "./project-session";
import { downloadBytes } from "./ProjectScreens";

/** "Download a copy" (FR-43): the document as the editor holds it, as a project file. */
export async function downloadCopy(session: ProjectSession, name: string): Promise<void> {
  try {
    const { file, missing } = await session.copy();
    const fileName = projectFileName(name, t("editor.untitled"));
    downloadBytes(file, fileName, "application/octet-stream");
    toastQueue.add(
      {
        title: t("project.copy.done", { file: fileName }),
        ...(missing > 0 && { description: t("project.copy.missing", { count: missing }) }),
      },
      { timeout: TOAST_TIMEOUT_MS },
    );
  } catch (error) {
    const code =
      typeof error === "object" &&
      error !== null &&
      "code" in error &&
      typeof error.code === "string"
        ? error.code
        : "project.storage_failed";
    toastQueue.add({ title: projectErrorMessage(code) }, { timeout: TOAST_TIMEOUT_MS });
  }
}

export interface StorageNoticesProps {
  session: ProjectSession;
  /** The design's name, for the copy's file name. */
  name: string;
  ctx: CommandContext;
}

/** The banner and the warning, between the menu bar and the canvas row. */
export function StorageNotices({ session, name }: Omit<StorageNoticesProps, "ctx">) {
  const { ui } = useServices();
  const failure = useStore(session.store, (state) => (state.lost ? null : state.failure));
  const nearlyFull = useStore(session.store, (state) => state.nearlyFull);
  const dismissed = useStore(ui, (state) => state.storageWarningDismissed);
  return (
    <>
      {/* Present from the start, so that its message is announced when it appears. */}
      <div role="alert" className={failure === null ? undefined : styles.banner}>
        {failure !== null && (
          <>
            <TriangleAlert aria-hidden size="1em" />
            <p>
              {t("project.banner.failed")} {projectErrorMessage(failure)}
            </p>
            <Button onPress={() => void downloadCopy(session, name)}>
              {t("project.downloadCopy")}
            </Button>
            <Button
              onPress={() => {
                session.retry();
              }}
            >
              {t("project.banner.retry")}
            </Button>
          </>
        )}
      </div>
      {nearlyFull && !dismissed && (
        <div role="status" className={styles.banner}>
          <p>{t("project.nearlyFull")}</p>
          <Button
            onPress={() => {
              ui.getState().dismissStorageWarning();
            }}
          >
            {t("project.dismiss")}
          </Button>
        </div>
      )}
    </>
  );
}

/** FR-39: "This design was opened in another tab", while the lock is lost. */
export function LostLockDialog({ session, name, ctx }: StorageNoticesProps) {
  const lost = useStore(session.store, (state) => state.lost);
  return (
    <AlertDialog
      isOpen={lost}
      title={t("project.lost.title")}
      action={{
        label: t("project.home"),
        onPress: () => {
          ctx.goHome();
        },
      }}
      secondaryActions={
        <Button onPress={() => void downloadCopy(session, name)}>
          {t("project.downloadCopy")}
        </Button>
      }
    >
      <p>{t("project.lost.body")}</p>
    </AlertDialog>
  );
}
