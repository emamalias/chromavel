// The canvas host (SPEC-EDT-010 FR-13, SPEC-EDT-001 sections 5 and 8): the `main` landmark
// named "Canvas", holding one focusable `application` element of the same name, with a
// description pointing to the Layers panel, in which the engine's canvas is drawn (hidden
// from assistive technology), and a polite live region. While the engine starts, it says so
// visually, and the status bar announces it. The live region announces selection changes
// (SPEC-EDT-002 FR-16) and keyboard transforms; a transform gesture shows its readout next
// to the pointer (FR-31). Dropped and pasted images are placed (SPEC-EDT-004 FR-21, FR-22). Wheel, pinch, pointer and key input over the
// canvas go to the engine, and the canvas shows the engine's cursor (`canvas-input.ts`). Without an engine client (component
// tests) it draws nothing. The forwarded ref is the focusable element. The canvas's context
// menu shows the "Selection" or "Canvas" menu of the registry (SPEC-EDT-008 FR-45 – FR-49).

import type { EngineClient, Readout, Unit } from "@chromavel/engine-client";
import { Button, ContextMenu, type ContextMenuAnchor, cx, Region } from "@chromavel/ui";
import {
  type Ref,
  type RefObject,
  useEffect,
  useId,
  useImperativeHandle,
  useRef,
  useState,
} from "react";
import { useStore } from "zustand";

import { MenuEntries } from "../app/MenuBar";
import { RegionBoundary } from "../app/RegionBoundary";
import { useServices } from "../app/services";
import type { CommandContext } from "../commands/context";
import { canvasMenu, canvasSelectionMenu } from "../commands/context-menus";
import { connectClipboard } from "../features/clipboard/clipboard";
import { Rulers } from "../features/guides/Rulers";
import { RULER_SIZE } from "../features/guides/rulers";
import { t } from "../i18n/messages";
import { connectCanvas } from "./canvas-host";
import { connectCursor, connectInput } from "./canvas-input";
import { connectCanvasMenu } from "./canvas-menu";
import styles from "./Editor.module.css";
import { connectNotices } from "./notices";
import { connectPlacement, connectPlacementNotices } from "./place-images";
import { connectAnnouncer } from "./selection-announcer";
import { connectTextProxy } from "./text-proxy";

/** The readout's offset from the pointer, CSS px, so that the pointer does not cover it. */
const READOUT_OFFSET = 16;

/** The text of a gesture readout (SPEC-EDT-002 FR-31, SPEC-EDT-004 FR-12); a guide's
 * position is in the ruler's unit, `unitSize` page units each (SPEC-EDT-011 FR-29). */
export function readoutText(
  readout: Readout,
  ruler: { unit: Unit; unitSize: number } = { unit: "px", unitSize: 1 },
): string {
  const [a, b] = readout.value;
  switch (readout.kind) {
    case "move":
      return t("editor.readout.move", { x: a, y: b });
    case "size":
      return t("editor.readout.size", { width: a, height: b });
    case "angle":
      return t("editor.readout.angle", { angle: a });
    case "length":
      return t("editor.readout.length", { length: a, angle: b });
    case "guide":
      return t("editor.readout.guide", {
        position: a / ruler.unitSize,
        unit: t(`unit.${ruler.unit}`),
      });
  }
}

/** The engine's readout of a gesture in progress, next to the pointer; the live region
 * announces keyboard transforms instead, so this is hidden from assistive technology. */
function GestureReadout({ client, inset }: { client: EngineClient; inset: number }) {
  const readout = useStore(client.viewModels.tool, (model) => model.state.readout);
  const view = useStore(client.viewModels.viewOptions, (model) => model.state);
  if (readout === undefined) return null;
  return (
    <div
      aria-hidden
      className={styles.readout}
      // Canvas coordinates are physical, whatever the text direction.
      style={{
        left: inset + readout.at[0] + READOUT_OFFSET,
        top: inset + readout.at[1] + READOUT_OFFSET,
      }}
    >
      {readoutText(readout, { unit: view.options.unit, unitSize: view.unitSize })}
    </div>
  );
}

/** The canvas's context menu (FR-45 – FR-49): opened by `connectCanvasMenu` at the point
 * the engine answered; closing it forgets the context point and returns focus to the
 * canvas, unless an item moved focus on, as "Rename" does. */
export function CanvasContextMenu({
  layer,
  client,
  ctx,
}: {
  layer: RefObject<HTMLDivElement | null>;
  client: EngineClient;
  ctx: CommandContext;
}) {
  const { ui } = ctx.services;
  const [menu, setMenu] = useState<{ anchor: ContextMenuAnchor; empty: boolean } | null>(null);
  useEffect(() => {
    const element = layer.current;
    if (element === null) return;
    return connectCanvasMenu(element, client, ui, ({ anchor, empty }) => {
      const bounds = element.getBoundingClientRect();
      setMenu({ anchor: { x: bounds.left + anchor[0], y: bounds.top + anchor[1] }, empty });
    });
  }, [layer, client, ui]);
  const returnFocus = useRef(false);
  useEffect(() => {
    if (menu !== null || !returnFocus.current) return;
    returnFocus.current = false;
    if (ui.getState().renaming === null) layer.current?.focus({ preventScroll: true });
  }, [menu, layer, ui]);
  const spec = menu?.empty === true ? canvasMenu : canvasSelectionMenu;
  return (
    <ContextMenu
      anchor={menu?.anchor ?? null}
      onClose={() => {
        returnFocus.current = true;
        ui.getState().setContextPoint(null);
        setMenu(null);
      }}
      aria-label={t(spec.titleKey)}
    >
      <MenuEntries menu={spec} ctx={ctx} />
    </ContextMenu>
  );
}

/** The message over a canvas that cannot draw (SPEC-EDT-009 FR-72), announced as it
 * appears; editing commands keep working. */
export function CanvasFailed({
  reload = () => {
    location.reload();
  },
}: {
  reload?: () => void;
}) {
  return (
    <div role="alert" className={styles.canvasFailed}>
      <h2>{t("canvas.failed.title")}</h2>
      <p>{t("canvas.failed.body")}</p>
      <Button onPress={reload}>{t("canvas.failed.reload")}</Button>
    </div>
  );
}

export function CanvasHost({
  ref,
  ctx,
  loading = false,
}: {
  ref?: Ref<HTMLElement>;
  ctx?: CommandContext;
  /** The design is being opened (SPEC-EDT-009 FR-21). */
  loading?: boolean;
}) {
  const { engine, client, theme, ui, applePlatform } = useServices();
  const starting = useStore(engine, (state) => state.status === "starting");
  const layer = useRef<HTMLDivElement>(null);
  const live = useRef<HTMLDivElement>(null);
  useImperativeHandle(ref, () => layer.current as HTMLElement, []);
  const description = useId();
  // The canvas cannot draw (SPEC-EDT-009 FR-72).
  const [failed, setFailed] = useState(false);
  // SPEC-EDT-011 FR-4: the rulers take their room from the canvas.
  const [rulers, setRulers] = useState(false);
  useEffect(() => {
    if (client === null) return;
    const store = client.viewModels.viewOptions;
    const read = () => {
      setRulers(store.getState().state.options.rulers);
    };
    read();
    return store.subscribe(read);
  }, [client]);
  useEffect(() => {
    if (client === null) return;
    return connectNotices(client, {
      onCanvasFailure: () => {
        setFailed(true);
      },
    });
  }, [client]);
  useEffect(() => {
    const element = layer.current;
    if (element === null || client === null) return;
    const disconnectCanvas = connectCanvas(element, client, {
      className: styles.canvas ?? "",
      onThemeChange: (listener) => theme.subscribe(listener),
    });
    const disconnectInput = connectInput(element, client, {
      applePlatform,
      selectionEmpty: () => client.viewModels.selection.getState().state.ids.length === 0,
      onNudge: () => {
        ui.getState().announce("moved");
      },
    });
    const disconnectCursor = connectCursor(element, client.viewModels.tool);
    // After the canvas's input, so that its press handler focuses the canvas first.
    const disconnectTextProxy = connectTextProxy(element, client, client.viewModels.tool, {
      applePlatform,
      className: styles.textProxy ?? "",
    });
    const disconnectPlacement = connectPlacement(element, client, ui);
    const disconnectNotices = connectPlacementNotices(client);
    const disconnectClipboard = connectClipboard(client, ui);
    const region = live.current;
    const disconnectAnnouncer =
      region === null
        ? () => undefined
        : connectAnnouncer(
            region,
            client.viewModels.selection,
            (id) => client.viewModels.layerTree.getState().byId.get(id)?.name,
            ui,
          );
    return () => {
      disconnectAnnouncer();
      disconnectClipboard();
      disconnectNotices();
      disconnectPlacement();
      disconnectTextProxy();
      disconnectCursor();
      disconnectInput();
      disconnectCanvas();
    };
  }, [client, theme, ui, applePlatform]);
  return (
    <Region role="main" label={t("editor.region.canvas")} className={styles.canvasHost}>
      <RegionBoundary>
        <div
          ref={layer}
          role="application"
          aria-label={t("editor.region.canvas")}
          aria-describedby={description}
          // The canvas is one control that takes keys itself (SPEC-EDT-001 section 8).
          // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex
          tabIndex={0}
          className={cx(styles.canvasLayer, rulers && styles.withRulers)}
        />
        {client !== null && ctx !== undefined && rulers && (
          <Rulers client={client} layer={layer} ctx={ctx} />
        )}
        <p id={description} hidden>
          {t("editor.canvas.description")}
        </p>
        {client !== null && <GestureReadout client={client} inset={rulers ? RULER_SIZE : 0} />}
        {client !== null && ctx !== undefined && (
          <CanvasContextMenu layer={layer} client={client} ctx={ctx} />
        )}
        <div ref={live} aria-live="polite" className={styles.liveRegion} />
        {failed && <CanvasFailed />}
        {(starting || loading) && (
          <p aria-hidden className={styles.loading}>
            {t(starting ? "engine.starting" : "editor.opening")}
          </p>
        )}
      </RegionBoundary>
    </Region>
  );
}
