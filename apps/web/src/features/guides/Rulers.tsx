// The rulers and their corner (SPEC-EDT-011 FR-4 – FR-10, section 8), inside the canvas
// host while the view option `rulers` is on: two strips drawn from the `Rulers` store,
// hidden from assistive technology, that forward presses to the engine to drag guides,
// and the "Ruler units" button with the five unit commands. The canvas host makes room
// for them, so the canvas shrinks and keeps its center (SPEC-EDT-001 FR-10).

import type { EngineClient } from "@chromavel/engine-client";
import { Button, Menu, MenuTrigger } from "@chromavel/ui";
import { type RefObject, useEffect, useRef } from "react";
import { useStore } from "zustand";

import { MenuEntries } from "../../app/MenuBar";
import { useServices } from "../../app/services";
import type { CommandContext } from "../../commands/context";
import { unitsMenu } from "../../commands/view-commands";
import { t } from "../../i18n/messages";
import { connectRulerInput, drawRuler } from "./rulers";
import styles from "./Rulers.module.css";

export function Rulers({
  client,
  layer,
  ctx,
}: {
  client: EngineClient;
  layer: RefObject<HTMLElement | null>;
  ctx: CommandContext;
}) {
  const { theme, applePlatform } = useServices();
  const unit = useStore(client.viewModels.viewOptions, (model) => model.state.options.unit);
  const top = useRef<HTMLCanvasElement>(null);
  const left = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const horizontal = top.current;
    const vertical = left.current;
    if (horizontal === null || vertical === null) return;
    const draw = () => {
      const scale = client.viewModels.rulers.getState().state;
      drawRuler(horizontal, "horizontal", scale?.horizontal ?? null, scale?.decimals ?? 0);
      drawRuler(vertical, "vertical", scale?.vertical ?? null, scale?.decimals ?? 0);
    };
    draw();
    const unsubscribe = client.viewModels.rulers.subscribe(draw);
    const unsubscribeTheme = theme.subscribe(() => {
      // After the theme's attribute has changed the tokens.
      requestAnimationFrame(draw);
    });
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(draw);
    observer?.observe(horizontal);
    observer?.observe(vertical);
    return () => {
      unsubscribe();
      unsubscribeTheme();
      observer?.disconnect();
    };
  }, [client, theme]);
  useEffect(() => {
    const canvas = layer.current;
    const horizontal = top.current;
    const vertical = left.current;
    if (canvas === null || horizontal === null || vertical === null) return;
    // The top ruler creates horizontal guides, the left one vertical guides (FR-26).
    const disconnectTop = connectRulerInput(
      horizontal,
      canvas,
      "horizontal",
      client,
      applePlatform,
    );
    const disconnectLeft = connectRulerInput(vertical, canvas, "vertical", client, applePlatform);
    return () => {
      disconnectTop();
      disconnectLeft();
    };
  }, [client, layer, applePlatform]);
  return (
    <>
      <div className={styles.corner}>
        <MenuTrigger>
          <Button variant="quiet" aria-label={t("rulers.units")}>
            {t(`unit.${unit}`)}
          </Button>
          <Menu aria-label={t("rulers.units")}>
            <MenuEntries menu={unitsMenu} ctx={ctx} />
          </Menu>
        </MenuTrigger>
      </div>
      <canvas ref={top} aria-hidden className={styles.top} data-testid="ruler-top" />
      <canvas ref={left} aria-hidden className={styles.left} data-testid="ruler-left" />
    </>
  );
}
