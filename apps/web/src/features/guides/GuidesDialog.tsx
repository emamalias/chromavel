// The guides dialog (SPEC-EDT-011 FR-53, section 8): the shown page's guides, horizontal
// ones first and each group by position, each with its position in the ruler's unit and a
// button that removes it; buttons that add a guide of each axis and remove them all. Every
// change is one engine command, so one undo step, and the dialog shows what the `Guides`
// view model reports. Changes are announced in the dialog's own status region, since the
// rest of the page is hidden while the dialog is open (FR-54).

import type { EngineClient, GuideAxis, GuideId, GuideInfo } from "@chromavel/engine-client";
import {
  Button,
  Dialog,
  DialogActions,
  IconButton,
  Modal,
  NumberField,
  Trash2,
} from "@chromavel/ui";
import { useEffect, useRef, useState } from "react";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import { t } from "../../i18n/messages";
import styles from "./Guides.module.css";

/** The guides in the dialog's order: horizontal first, each axis by position. */
export function dialogOrder(guides: readonly GuideInfo[]): GuideInfo[] {
  const rank = (axis: GuideAxis) => (axis === "horizontal" ? 0 : 1);
  return [...guides].sort((a, b) => rank(a.axis) - rank(b.axis) || a.position - b.position);
}

/** Decimals of a guide's position in the dialog, in the unit. */
const PRECISION = 2;

/** Where focus goes once the guides have changed. */
type FocusTarget = { kind: "new"; before: Set<GuideId> } | { kind: "row"; index: number } | null;

function GuidesBody({ client, close }: { client: EngineClient; close: () => void }) {
  const guides = useStore(client.viewModels.guides, (model) => model.state.guides);
  const view = useStore(client.viewModels.viewOptions, (model) => model.state);
  const readOnly = useStore(
    client.viewModels.documentInfo,
    (model) => model.state?.readOnly ?? true,
  );
  const [message, setMessage] = useState("");
  const list = useRef<HTMLDivElement>(null);
  /** The row of buttons, whose first is "Add horizontal guide". */
  const buttons = useRef<HTMLDivElement>(null);
  const focusTarget = useRef<FocusTarget>(null);
  const rows = dialogOrder(guides);
  const unit = t(`unit.${view.options.unit}`);

  useEffect(() => {
    const target = focusTarget.current;
    if (target === null) return;
    focusTarget.current = null;
    const field = (selector: string) => list.current?.querySelector<HTMLInputElement>(selector);
    if (target.kind === "new") {
      const added = guides.find((guide) => !target.before.has(guide.id));
      if (added !== undefined) field(`[data-guide="${added.id}"] input`)?.focus();
      return;
    }
    const next =
      list.current?.querySelectorAll<HTMLInputElement>("[data-guide] input")[target.index];
    (next ?? buttons.current?.querySelector("button"))?.focus();
  }, [guides]);

  const run = (
    command: Parameters<EngineClient["dispatch"]>[0],
    announcement: string,
    focus: FocusTarget = null,
  ) => {
    focusTarget.current = focus;
    client
      .dispatch(command)
      .then(() => {
        setMessage(announcement);
      })
      .catch(() => {
        focusTarget.current = null;
      });
  };

  return (
    <div className={styles.dialogBody}>
      {!view.options.guides && <p className={styles.note}>{t("guides.hidden")}</p>}
      {rows.length === 0 ? (
        <p className={styles.note}>{t("guides.empty")}</p>
      ) : (
        <div ref={list} role="group" aria-label={t("guides.list")} className={styles.list}>
          {rows.map((guide, index) => {
            const axis = t(guide.axis === "horizontal" ? "guides.horizontal" : "guides.vertical");
            const ordinal = rows
              .slice(0, index + 1)
              .filter((row) => row.axis === guide.axis).length;
            return (
              <div key={guide.id} data-guide={guide.id} className={styles.row}>
                <span className={styles.axis}>{axis}</span>
                <NumberField
                  label={t("guides.position")}
                  accessibleName={t("guides.positionOf", { axis, index: ordinal })}
                  value={guide.position / view.unitSize}
                  precision={PRECISION}
                  unit={unit}
                  scrub
                  isDisabled={readOnly}
                  invalidMessage={t("properties.invalid.number")}
                  onChange={(value) => {
                    const position = value * view.unitSize;
                    if (position === guide.position) return;
                    run(
                      { type: "SetGuide", id: guide.id, position },
                      t("editor.action.guideMoved"),
                    );
                  }}
                />
                <IconButton
                  label={t("guides.remove")}
                  icon={Trash2}
                  isDisabled={readOnly}
                  onPress={() => {
                    run(
                      { type: "RemoveGuides", ids: [guide.id] },
                      t("editor.action.guideRemoved"),
                      {
                        kind: "row",
                        index,
                      },
                    );
                  }}
                />
              </div>
            );
          })}
        </div>
      )}
      <div ref={buttons} className={styles.buttons}>
        <Button
          isDisabled={readOnly}
          onPress={() => {
            run({ type: "AddGuide", axis: "horizontal" }, t("editor.action.guideAdded"), {
              kind: "new",
              before: new Set(guides.map((guide) => guide.id)),
            });
          }}
        >
          {t("guides.addHorizontal")}
        </Button>
        <Button
          isDisabled={readOnly}
          onPress={() => {
            run({ type: "AddGuide", axis: "vertical" }, t("editor.action.guideAdded"), {
              kind: "new",
              before: new Set(guides.map((guide) => guide.id)),
            });
          }}
        >
          {t("guides.addVertical")}
        </Button>
        <Button
          isDisabled={readOnly || rows.length === 0}
          onPress={() => {
            run({ type: "ClearGuides" }, t("editor.action.guidesCleared"), {
              kind: "row",
              index: -1,
            });
          }}
        >
          {t("guides.removeAll")}
        </Button>
      </div>
      <p role="status" className={styles.visuallyHidden}>
        {message}
      </p>
      <DialogActions>
        <Button variant="primary" onPress={close}>
          {t("guides.close")}
        </Button>
      </DialogActions>
    </div>
  );
}

export function GuidesDialog() {
  const { ui, client } = useServices();
  const open = useStore(ui, (state) => state.guidesOpen);
  if (client === null) return null;
  const close = () => {
    ui.getState().setGuidesOpen(false);
  };
  return (
    <Modal
      isOpen={open}
      onOpenChange={(isOpen) => {
        ui.getState().setGuidesOpen(isOpen);
      }}
    >
      <Dialog title={t("guides.title")}>
        <GuidesBody client={client} close={close} />
      </Dialog>
    </Modal>
  );
}
