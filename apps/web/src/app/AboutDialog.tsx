// "About Chromavel" (SPEC-EDT-010 FR-20, section 8): the product, its license and the
// engine's version, build, protocol and graphics backend from `GetEngineInfo`.

import { Button, Dialog, DialogActions, Modal } from "@chromavel/ui";
import { useStore } from "zustand";

import { t } from "../i18n/messages";
import { useServices } from "./services";

function EngineDetails() {
  const { engine } = useServices();
  const { status, info } = useStore(engine);
  if (info === null) {
    return (
      <dl>
        <dt>{t("about.engine.version")}</dt>
        <dd>{status === "starting" ? t("engine.starting") : t("about.engine.unavailable")}</dd>
      </dl>
    );
  }
  return (
    <dl>
      <dt>{t("about.engine.version")}</dt>
      <dd translate="no">{info.version}</dd>
      <dt>{t("about.engine.build")}</dt>
      <dd translate="no">{info.buildHash}</dd>
      <dt>{t("about.engine.protocol")}</dt>
      <dd>{t("about.engine.protocolValue", { protocol: info.protocol })}</dd>
      <dt>{t("about.engine.graphicsBackend")}</dt>
      <dd>{t("about.engine.graphicsBackendValue", { backend: info.graphicsBackend })}</dd>
    </dl>
  );
}

export function AboutDialog() {
  const { ui, engine } = useServices();
  // The recovery dialog replaces any other dialog (FR-29).
  const failed = useStore(engine, (state) => state.status === "failed");
  const open = useStore(ui, (state) => state.aboutOpen) && !failed;
  return (
    <Modal
      isOpen={open}
      onOpenChange={(isOpen) => {
        ui.getState().setAboutOpen(isOpen);
      }}
    >
      <Dialog title={t("about.title")}>
        <p>{t("about.description")}</p>
        <p>{t("about.license")}</p>
        <EngineDetails />
        <DialogActions>
          <Button slot="close">{t("about.close")}</Button>
        </DialogActions>
      </Dialog>
    </Modal>
  );
}
