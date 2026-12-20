// Hold to compare (SPEC-IMG-001 FR-22, section 8): while the compare button or the
// `view.showOriginal` key is held, the selected images are drawn without their adjustments.
// The engine holds the preview (`SetComparePreview`); this module starts and ends it once per
// hold, whichever control holds it, keeps the `ui` store's `comparing` flag for the button's
// pressed state, and announces the change. A rejected command raises no toast: the controls
// are offered only where the command applies, and a hold that lost a race with a selection
// change shows nothing.

import type { Services } from "../app/services";

/** Starts the compare preview for the selection; a repeat while held does nothing. */
export function holdCompare(services: Pick<Services, "client" | "ui">): void {
  const { client, ui } = services;
  if (client === null || ui.getState().comparing) return;
  ui.getState().setComparing(true);
  client
    .dispatch({ type: "SetComparePreview", showOriginal: true })
    .then(() => {
      if (ui.getState().comparing) ui.getState().announce("compareOn");
    })
    .catch(() => {
      ui.getState().setComparing(false);
    });
}

/** Ends the compare preview, if it is held. */
export function releaseCompare(services: Pick<Services, "client" | "ui">): void {
  const { client, ui } = services;
  if (!ui.getState().comparing) return;
  ui.getState().setComparing(false);
  client
    ?.dispatch({ type: "SetComparePreview", showOriginal: false })
    .then(() => {
      ui.getState().announce("compareOff");
    })
    .catch(() => undefined);
}
