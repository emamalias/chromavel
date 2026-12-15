// Screen bookkeeping on navigation (SPEC-EDT-010 FR-6): the document title names the
// screen, and after a navigation focus moves to the new screen's main heading, so that
// keyboard and screen-reader users start at the top of the new screen. The first screen
// of a page load keeps the browser's initial focus.

import { useEffect, useRef } from "react";

import { t } from "../i18n/messages";

let screensShown = 0;

/**
 * Sets the document title to `screenTitle` (or the product name alone when it is `null`)
 * and returns a ref for the screen's level-1 heading, which needs `tabIndex={-1}`.
 */
export function useScreen(screenTitle: string | null) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    document.title =
      screenTitle === null ? t("app.title") : t("app.documentTitle", { screen: screenTitle });
  }, [screenTitle]);
  useEffect(() => {
    if (screensShown > 0) heading.current?.focus();
    screensShown += 1;
  }, []);
  return heading;
}
