// "Copy details" (SPEC-EDT-010 FR-31): writes error details to the clipboard and confirms
// with a toast; when the clipboard is unavailable or refuses, the toast says so and the
// details stay on screen as selectable text.

import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";

import { t } from "../i18n/messages";

type Writer = Pick<Clipboard, "writeText">;

/** The clipboard, which browsers leave out of insecure contexts. */
function browserClipboard(): Writer | undefined {
  return "clipboard" in navigator ? navigator.clipboard : undefined;
}

export async function copyDetails(
  details: string,
  clipboard: Writer | undefined = browserClipboard(),
): Promise<void> {
  let copied = false;
  try {
    await clipboard?.writeText(details);
    copied = clipboard !== undefined;
  } catch {
    // Reported by the toast below.
  }
  toastQueue.add(
    { title: copied ? t("copy.done") : t("copy.failed") },
    { timeout: TOAST_TIMEOUT_MS },
  );
}
