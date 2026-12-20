// The grid settings dialog (SPEC-EDT-011 FR-15, section 8): the layout grid's spacing, in
// the ruler's unit, and how often a line is a major one. A committed value applies at once
// through `SetViewOptions`; a value the engine refuses is shown as invalid and announced.

import type { EngineClient } from "@chromavel/engine-client";
import { Button, Dialog, DialogActions, Modal, NumberField } from "@chromavel/ui";
import { useState } from "react";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import { t } from "../../i18n/messages";
import styles from "./Guides.module.css";

/** The page units of the grid's spacing (section 3). */
export const SPACING_LIMITS = { min: 0.01, max: 100_000 };

function GridBody({ client, close }: { client: EngineClient; close: () => void }) {
  const view = useStore(client.viewModels.viewOptions, (model) => model.state);
  const [invalid, setInvalid] = useState<"spacing" | "major" | null>(null);
  const [message, setMessage] = useState("");
  const refuse = (field: "spacing" | "major", name: string) => {
    setInvalid(field);
    setMessage(t("editor.action.invalidValue", { name }));
  };
  const apply = (field: "spacing" | "major", name: string, value: number) => {
    const options =
      field === "spacing" ? { gridSpacing: value * view.unitSize } : { gridMajor: value };
    client
      .dispatch({ type: "SetViewOptions", options })
      .then(() => {
        setInvalid(null);
      })
      .catch(() => {
        refuse(field, name);
      });
  };
  const spacing = t("grid.spacing");
  const major = t("grid.major");
  return (
    <div className={styles.dialogBody}>
      <NumberField
        label={spacing}
        value={view.options.gridSpacing / view.unitSize}
        minValue={SPACING_LIMITS.min / view.unitSize}
        maxValue={SPACING_LIMITS.max / view.unitSize}
        precision={view.options.unit === "px" ? 2 : 3}
        unit={t(`unit.${view.options.unit}`)}
        scrub
        isInvalid={invalid === "spacing"}
        errorMessage={t("error.view.invalid_option")}
        invalidMessage={t("properties.invalid.number")}
        onInvalid={() => {
          refuse("spacing", spacing);
        }}
        onChange={(value) => {
          apply("spacing", spacing, value);
        }}
      />
      <NumberField
        label={major}
        value={view.options.gridMajor}
        minValue={1}
        maxValue={100}
        precision={0}
        unit={t("grid.lines")}
        isInvalid={invalid === "major"}
        errorMessage={t("error.view.invalid_option")}
        invalidMessage={t("properties.invalid.number")}
        onInvalid={() => {
          refuse("major", major);
        }}
        onChange={(value) => {
          apply("major", major, value);
        }}
      />
      <p role="status" className={styles.visuallyHidden}>
        {message}
      </p>
      <DialogActions>
        <Button variant="primary" onPress={close}>
          {t("grid.close")}
        </Button>
      </DialogActions>
    </div>
  );
}

export function GridSettingsDialog() {
  const { ui, client } = useServices();
  const open = useStore(ui, (state) => state.gridSettingsOpen);
  if (client === null) return null;
  const close = () => {
    ui.getState().setGridSettingsOpen(false);
  };
  return (
    <Modal
      isOpen={open}
      onOpenChange={(isOpen) => {
        ui.getState().setGridSettingsOpen(isOpen);
      }}
    >
      <Dialog title={t("grid.title")}>
        <GridBody client={client} close={close} />
      </Dialog>
    </Modal>
  );
}
