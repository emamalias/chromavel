// The editor, `/edit/:projectId` (SPEC-EDT-010 FR-3, FR-7 – FR-14): it opens the stored
// project of that ID (SPEC-EDT-009 FR-20 – FR-24) and saves it as it changes (FR-28 –
// FR-34); an ID without a project, or a project that cannot be opened, shows a screen of
// its own (FR-22, FR-23). Each region is a landmark that F6 and Shift+F6 reach (FR-12). The arrangement follows the
// design editors people know: a coloured header with the menus and the title, a category
// rail whose items open the flyout panel beside it, the canvas on its ground, the
// Properties panel as a card on that ground, and a slim bottom bar with the zoom and, while
// images are being placed for longer than 300 ms, a busy indicator (SPEC-EDT-004 FR-25).
// Docked panels have resize handles toward the canvas; which panels are open and their
// widths are preferences, applied before the first paint (SPEC-EDT-006 FR-36 – FR-40).

import { type DocumentInfo, type LoadReport, PROJECTS_CHANNEL } from "@chromavel/engine-client";
import {
  Layers,
  Region,
  SlidersHorizontal,
  TOAST_TIMEOUT_MS,
  toastQueue,
  TriangleAlert,
} from "@chromavel/ui";
import { useParams } from "@tanstack/react-router";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { useStore } from "zustand";
import { createStore } from "zustand/vanilla";

import { BrandMark } from "../app/BrandMark";
import { CommandToggle } from "../app/CommandToggle";
import { EngineStatus } from "../app/EngineStatus";
import { MenuBar } from "../app/MenuBar";
import { RegionBoundary } from "../app/RegionBoundary";
import { useServices } from "../app/services";
import { useScreen } from "../app/useScreen";
import { appMenus } from "../commands/app-commands";
import { useCommandContext } from "../commands/useCommands";
import { AlignmentBar } from "../features/arrange/AlignmentBar";
import { abandonExport } from "../features/export/deliver";
import { ExportDialog } from "../features/export/ExportDialog";
import { ExportButton, ExportStatus } from "../features/export/ExportStatus";
import { GridSettingsDialog } from "../features/guides/GridSettingsDialog";
import { GuidesDialog } from "../features/guides/GuidesDialog";
import { LayersPanel } from "../features/layers/LayersPanel";
import { PropertiesPanel } from "../features/properties/PropertiesPanel";
import { t } from "../i18n/messages";
import { PANEL_LIMITS } from "../stores/preferences";
import type { UiState } from "../stores/ui";
import { CanvasHost } from "./CanvasHost";
import { DesignTitle } from "./DesignTitle";
import styles from "./Editor.module.css";
import { takeImage } from "./new-design";
import { Panel } from "./Panel";
import { type LayoutMetrics, measureLayout, panelLayout, sameMetrics } from "./panel-layout";
import { BUSY_DELAY_MS, placeOnArtboard } from "./place-images";
import {
  acquireSession,
  currentSession,
  ProjectSession,
  releaseSession,
  type SessionState,
  subscribeCurrentSession,
} from "./project-session";
import {
  CannotOpenScreen,
  DesignNotFoundScreen,
  downloadBytes,
  OpenElsewhereScreen,
} from "./ProjectScreens";
import { ResizeHandle } from "./ResizeHandle";
import { LostLockDialog, StorageNotices } from "./StorageNotices";
import { ToolRail } from "./ToolRail";
import { ZoomControl } from "./ZoomControl";

/** The state of a session not yet created: loading. */
const NO_SESSION = createStore<SessionState>(() => ({
  view: { phase: "loading" },
  save: "saved",
  failure: null,
  lost: false,
  lastSaved: null,
  nearlyFull: false,
}));
/** The page's `chromavel.projects` channel for the lock's `release` (FR-38); one per page. */
let releaseChannel: BroadcastChannel | null | undefined;
function projectsChannel(): BroadcastChannel | null {
  releaseChannel ??=
    typeof BroadcastChannel === "undefined" ? null : new BroadcastChannel(PROJECTS_CHANNEL);
  return releaseChannel;
}

const NO_DOCUMENT = createStore<{ state: DocumentInfo | null }>(() => ({ state: null }));

/** The session of project `id`, current while the editor shows it; `null` without an engine. */
function useProjectSession(id: string): ProjectSession | null {
  const { client, projects } = useServices();
  useEffect(() => {
    if (client === null || projects === null) return;
    const acquired = acquireSession(
      id,
      () =>
        new ProjectSession(id, client, projects, {
          onReport: showLoadReport,
          // Absent where the browser has no Web Locks: the save sequence alone guards (FR-40).
          locks: typeof navigator !== "undefined" && "locks" in navigator ? navigator.locks : null,
          channel: projectsChannel(),
        }),
    );
    return () => {
      releaseSession(acquired);
    };
  }, [id, client, projects]);
  const session = useSyncExternalStore(subscribeCurrentSession, currentSession);
  return session?.id === id ? session : null;
}

export function EditorScreen() {
  const { projectId } = useParams({ from: "/edit/$projectId" });
  const session = useProjectSession(projectId);
  const view = useStore(session?.store ?? NO_SESSION, (state) => state.view);
  if (view.phase === "notFound") return <DesignNotFoundScreen />;
  if (view.phase === "elsewhere" && session !== null) {
    return (
      <OpenElsewhereScreen
        openHere={() => {
          void session.openHere();
        }}
      />
    );
  }
  if (view.phase === "cannotOpen") {
    const { download, ...problem } = view;
    return (
      <CannotOpenScreen
        problem={problem}
        {...(download &&
          session !== null && {
            download: () => {
              void session.raw().then((bytes) => {
                if (bytes !== null) downloadBytes(bytes, "document.json", "application/json");
              });
            },
          })}
      />
    );
  }
  return <EditorShell session={session} loading={view.phase === "loading"} />;
}

/** The load report's notice after opening (FR-24, FR-77). */
function showLoadReport(report: LoadReport): void {
  const lines: string[] = [];
  if (report.migrations.length > 0) lines.push(t("editor.report.migrated"));
  if (report.missingFonts.length > 0) {
    lines.push(t("editor.report.fonts", { count: report.missingFonts.length }));
  }
  if (report.clamped > 0) lines.push(t("editor.report.clamped", { count: report.clamped }));
  if (
    report.unknownKinds.length > 0 ||
    report.unknownMembers > 0 ||
    report.unknownAdjustments.length > 0
  ) {
    lines.push(t("editor.report.unknown"));
  }
  toastQueue.add(
    { title: t("editor.report.title"), description: lines.join(" ") },
    { timeout: TOAST_TIMEOUT_MS },
  );
}

function EditorShell({ session, loading }: { session: ProjectSession | null; loading: boolean }) {
  const ctx = useCommandContext("editor");
  const { client, ui } = ctx.services;
  const info = useStore(client?.viewModels.documentInfo ?? NO_DOCUMENT, (state) =>
    loading ? null : state.state,
  );
  const title = info?.name ?? t("editor.opening");
  const heading = useScreen(title);
  const { preferences } = ctx.services;
  const panels = useStore(preferences, (state) => state.panels);
  const row = useRef<HTMLDivElement>(null);
  const [metrics, setMetrics] = useState<LayoutMetrics | null>(null);
  const measure = useCallback(() => {
    const element = row.current;
    if (element === null) return;
    const child = (name: string | undefined) =>
      name === undefined ? null : element.querySelector<HTMLElement>(`:scope > .${name}`);
    const canvas = child(styles.canvasHost);
    if (canvas === null) return;
    const next = measureLayout(element, canvas, {
      left: child(styles.left),
      right: child(styles.right),
    });
    setMetrics((previous) => (sameMetrics(previous, next) ? previous : next));
  }, []);
  // Before the first paint, and again whenever a panel opens, closes or is resized.
  useLayoutEffect(measure, [measure, panels]);
  useLayoutEffect(() => {
    const element = row.current;
    if (element === null || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [measure]);
  const layout = panelLayout(panels, metrics);
  const resizable = metrics !== null && layout.docked;
  const canvasHost = useRef<HTMLElement>(null);
  const focusCanvas = () => canvasHost.current?.focus();
  // The image of "From image…", once the new project is open (SPEC-EDT-009 FR-67).
  const opened = info !== null && session !== null;
  useEffect(() => {
    if (!opened || client === null) return;
    const image = takeImage(session.id);
    if (image !== null) void placeOnArtboard(client, ui, image);
  }, [opened, client, session, ui]);
  // The title's field does not outlive the editor.
  useEffect(
    () => () => {
      ui.getState().setRenamingDesign(false);
      // Leaving the editor ends an export without a file (SPEC-EXP-001 section 9).
      abandonExport(ui);
    },
    [ui],
  );
  return (
    <div className={styles.editor}>
      <Region role="banner" label={t("region.menuBar")} scheme="dark" className={styles.menuBar}>
        <RegionBoundary>
          <BrandMark />
          <MenuBar menus={appMenus} ctx={ctx} />
          <span className={styles.divider} />
          <DesignTitle
            heading={heading}
            name={title}
            editable={info !== null && !info.readOnly && client !== null}
            rename={(name) =>
              client?.dispatch({ type: "SetDocumentName", name }) ??
              Promise.reject(new Error("no engine"))
            }
          />
          <div className={styles.headerEnd}>
            <ExportButton ctx={ctx} />
            <CommandToggle id="view.togglePropertiesPanel" icon={SlidersHorizontal} ctx={ctx} />
          </div>
        </RegionBoundary>
      </Region>
      <div className={styles.middle}>
        {session !== null && !loading && <StorageNotices session={session} name={title} />}
        {session !== null && <LostLockDialog session={session} name={title} ctx={ctx} />}
        <ExportDialog />
        <GuidesDialog />
        <GridSettingsDialog />
        <div ref={row} className={styles.row}>
          <Region role="region" label={t("editor.region.tools")} className={styles.toolRail}>
            <RegionBoundary>
              {client !== null && <ToolRail ctx={ctx} client={client} />}
              <hr className={styles.railDivider} />
              <CommandToggle
                id="view.toggleLayersPanel"
                icon={Layers}
                caption={t("editor.region.layers")}
                ctx={ctx}
              />
            </RegionBoundary>
          </Region>
          {panels.left.open && (
            <Panel
              side="left"
              title={t("editor.region.layers")}
              empty={t("editor.layers.empty")}
              onFocusLost={focusCanvas}
              width={layout.widths.left}
              handle={
                resizable && (
                  <ResizeHandle
                    side="left"
                    label={t("editor.resize.left")}
                    value={layout.values.left}
                    min={PANEL_LIMITS.left.min}
                    max={layout.max.left}
                    onChange={(width) => {
                      preferences.getState().setPanelWidth("left", width);
                    }}
                    onReset={() => {
                      preferences.getState().setPanelWidth("left", null);
                    }}
                  />
                )
              }
            >
              {client !== null ? <LayersPanel client={client} ctx={ctx} /> : undefined}
            </Panel>
          )}
          <CanvasHost ref={canvasHost} ctx={ctx} loading={loading} />
          {panels.right.open && (
            <Panel
              side="right"
              title={t("editor.region.properties")}
              empty={t("editor.properties.empty")}
              onFocusLost={focusCanvas}
              width={layout.widths.right}
              handle={
                resizable && (
                  <ResizeHandle
                    side="right"
                    label={t("editor.resize.right")}
                    value={layout.values.right}
                    min={PANEL_LIMITS.right.min}
                    max={layout.max.right}
                    onChange={(width) => {
                      preferences.getState().setPanelWidth("right", width);
                    }}
                    onReset={() => {
                      preferences.getState().setPanelWidth("right", null);
                    }}
                  />
                )
              }
            >
              <div className={styles.panelStack}>
                <AlignmentBar ctx={ctx} />
                {client !== null ? <PropertiesPanel client={client} /> : undefined}
              </div>
            </Panel>
          )}
        </div>
      </div>
      <Region role="contentinfo" label={t("region.statusBar")} className={styles.statusBar}>
        <RegionBoundary>
          <EngineStatus />
          <SaveStatus session={loading ? null : session} />
          <ExportStatus />
          <BusyStatus busy={(state) => state.preparingFile > 0} message="file.preparing" />
          <BusyStatus busy={(state) => state.placing > 0} message="place.busy" />
          {client !== null && <ZoomControl ctx={ctx} client={client} />}
        </RegionBoundary>
      </Region>
    </div>
  );
}

/** The state of the browser's copy (FR-33), empty until the design is open; not a live region. */
function SaveStatus({ session }: { session: ProjectSession | null }) {
  const save = useStore(session?.store ?? NO_SESSION, (state) => state.save);
  return (
    <p className={save === "failed" ? styles.saveFailed : undefined} data-testid="save-status">
      {session !== null && save === "failed" && <TriangleAlert aria-hidden size="1em" />}
      {session !== null && t(`editor.save.${save}`)}
    </p>
  );
}

/**
 * "Placing images…" (SPEC-EDT-004 FR-25) or "Preparing the file…" (SPEC-EDT-009 section 8)
 * once the work has run for 300 ms, announced politely.
 */
function BusyStatus({
  busy,
  message,
}: {
  busy: (state: UiState) => boolean;
  message: "place.busy" | "file.preparing";
}) {
  const { ui } = useServices();
  const placing = useStore(ui, busy);
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (!placing) return;
    const timer = setTimeout(() => {
      setShown(true);
    }, BUSY_DELAY_MS);
    return () => {
      clearTimeout(timer);
      setShown(false);
    };
  }, [placing]);
  return (
    <p
      aria-live="polite"
      className={styles.placing}
      data-testid={message === "place.busy" ? "placing-status" : "preparing-status"}
    >
      {placing && shown && (
        <>
          <span aria-hidden className={styles.busy} />
          {t(message)}
        </>
      )}
    </p>
  );
}
