// The home screen, `/` (SPEC-EDT-010 FR-1, FR-2; SPEC-EDT-009 FR-11, FR-44, FR-46,
// FR-55 – FR-62, section 8): "Your designs" with "New design" and "Open file…", the notes
// about storage, and the stored designs as cards, or the loading and empty states. Project
// files dropped on the screen are imported. Once the screen is shown and the page is idle,
// the job worker removes the assets no project uses (FR-61).

import { Button, FolderOpen, Plus, Region, TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import { appMenus } from "../../commands/app-commands";
import { useCommandContext } from "../../commands/useCommands";
import { importProjectFiles, PROJECT_EXTENSION } from "../../editor/project-files";
import home from "../../features/projects/Home.module.css";
import { HomeNotes, useStorageEstimate } from "../../features/projects/HomeNotes";
import { ProjectGrid } from "../../features/projects/ProjectGrid";
import { useProjectList, useThumbnailUrls } from "../../features/projects/useProjectList";
import { t } from "../../i18n/messages";
import { BrandMark } from "../BrandMark";
import { EngineStatus } from "../EngineStatus";
import { MenuBar } from "../MenuBar";
import { useScreen } from "../useScreen";
import styles from "./Screen.module.css";

/** How often the cards' relative times are brought up to date, ms. */
const CLOCK_MS = 60_000;

function carriesFiles(event: DragEvent): boolean {
  return event.dataTransfer?.types.includes("Files") ?? false;
}

export function StartScreen() {
  const heading = useScreen(null);
  const ctx = useCommandContext("app");
  const { projects } = ctx.services;
  const navigate = useNavigate();
  const list = useProjectList(projects);
  const records = list.phase === "ready" ? list.records : NO_RECORDS;
  const thumbnails = useThumbnailUrls(records);
  const estimate = useStorageEstimate(projects);
  const [now, setNow] = useState(() => new Date());
  const [announcement, setAnnouncement] = useState("");
  const [dragging, setDragging] = useState(false);
  const unavailable = list.phase === "unavailable" ? list.code : null;
  // The list and the notes above it appear together, so that nothing shifts (SPEC-EDT-010
  // TR-2): the screen is loading until both the index and the estimate have answered.
  const ready = list.phase === "ready" && estimate !== undefined;

  useEffect(() => {
    const timer = setInterval(() => {
      setNow(new Date());
    }, CLOCK_MS);
    return () => {
      clearInterval(timer);
    };
  }, []);

  // FR-61: once the list is shown, when the page is idle.
  useEffect(() => {
    if (!ready || projects === null) return;
    const collect = () => {
      void projects.collect().catch(() => undefined);
    };
    if (typeof requestIdleCallback === "function") {
      const handle = requestIdleCallback(collect);
      return () => {
        cancelIdleCallback(handle);
      };
    }
    const timer = setTimeout(collect, 1000);
    return () => {
      clearTimeout(timer);
    };
  }, [ready, projects]);

  const open = (projectId: string) => {
    void navigate({ to: "/edit/$projectId", params: { projectId } });
  };

  // Files dropped on the screen (section 8), with native listeners as image drops have.
  const content = useRef<HTMLDivElement>(null);
  const dropFiles = useRef<(files: File[]) => void>(() => undefined);
  useEffect(() => {
    dropFiles.current = (files) => {
      const accepted = files.filter((file) => file.name.toLowerCase().endsWith(PROJECT_EXTENSION));
      for (const file of files) {
        if (accepted.includes(file)) continue;
        toastQueue.add(
          { title: t("home.drop.refused", { name: file.name }) },
          { timeout: TOAST_TIMEOUT_MS },
        );
      }
      if (accepted.length === 0) return;
      void importProjectFiles(projects, accepted).then((imported) => {
        const [projectId] = imported;
        if (imported.length === 1 && projectId !== undefined) {
          void navigate({ to: "/edit/$projectId", params: { projectId } });
        }
      });
    };
  });
  const droppable = unavailable === null;
  useEffect(() => {
    const element = content.current;
    if (element === null || !droppable) return;
    const onDragOver = (event: DragEvent) => {
      if (!carriesFiles(event)) return;
      event.preventDefault();
      if (event.dataTransfer !== null) event.dataTransfer.dropEffect = "copy";
      setDragging(true);
    };
    const onDragLeave = (event: DragEvent) => {
      if (element.contains(event.relatedTarget as Node | null)) return;
      setDragging(false);
    };
    const onDrop = (event: DragEvent) => {
      if (!carriesFiles(event)) return;
      event.preventDefault();
      setDragging(false);
      dropFiles.current(Array.from(event.dataTransfer?.files ?? []));
    };
    element.addEventListener("dragover", onDragOver);
    element.addEventListener("dragleave", onDragLeave);
    element.addEventListener("drop", onDrop);
    return () => {
      element.removeEventListener("dragover", onDragOver);
      element.removeEventListener("dragleave", onDragLeave);
      element.removeEventListener("drop", onDrop);
    };
  }, [droppable]);

  return (
    <div className={styles.screen}>
      <Region role="banner" label={t("region.menuBar")} scheme="dark" className={styles.header}>
        <h1 ref={heading} tabIndex={-1} className={styles.title}>
          <BrandMark wordmark={false} />
          {t("app.title")}
        </h1>
        <MenuBar menus={appMenus} ctx={ctx} />
      </Region>
      <Region role="main" label={t("region.start")} className={home.main}>
        {/* The whole region is the drop target (section 8). */}
        <div ref={content} className={home.content}>
          <div className={home.top}>
            <h2 className={home.heading}>{t("home.title")}</h2>
            <div className={home.actions}>
              <Button
                variant="primary"
                isDisabled={unavailable !== null}
                onPress={() => ctx.services.commands.runCommand("file.newDesign", ctx)}
              >
                <Plus aria-hidden size="1em" />
                {t("start.newDesign")}
              </Button>
              <Button
                isDisabled={unavailable !== null}
                onPress={() => ctx.services.commands.runCommand("file.openFile", ctx)}
              >
                <FolderOpen aria-hidden size="1em" />
                {t("command.file.openFile")}
              </Button>
            </div>
          </div>
          {(ready || unavailable !== null) && (
            <HomeNotes unavailable={unavailable} records={records} estimate={estimate ?? null} />
          )}
          {unavailable === null && !ready && <p className={home.state}>{t("home.loading")}</p>}
          {ready && records.length === 0 && (
            <div className={home.empty}>
              <h3 className={home.emptyTitle}>{t("start.empty.title")}</h3>
              <p className={styles.text}>{t("start.empty.body")}</p>
            </div>
          )}
          {ready && records.length > 0 && projects !== null && (
            <ProjectGrid
              records={records}
              thumbnails={thumbnails}
              projects={projects}
              locks={
                typeof navigator !== "undefined" && "locks" in navigator ? navigator.locks : null
              }
              open={open}
              announce={setAnnouncement}
              now={now}
            />
          )}
          {dragging && (
            <div className={home.dropTarget} aria-hidden>
              {t("home.drop")}
            </div>
          )}
          <p aria-live="polite" className={home.liveRegion}>
            {announcement}
          </p>
        </div>
      </Region>
      <Region role="contentinfo" label={t("region.statusBar")} className={styles.footer}>
        <EngineStatus />
      </Region>
    </div>
  );
}

const NO_RECORDS: never[] = [];
