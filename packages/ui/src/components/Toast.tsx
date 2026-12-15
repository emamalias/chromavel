// Toast (SPEC-EDT-010 FR-31, FR-32): brief, non-blocking messages in a labeled region that
// assistive technology announces politely. Show one with `toastQueue.add(...)`.
// TODO(TD-26): React Aria Components 1.23 exports its toast as UNSTABLE_*; this file is the
// only place that uses those names.

import { X } from "lucide-react";
import {
  Button,
  Text,
  UNSTABLE_Toast as AriaToast,
  UNSTABLE_ToastContent as ToastContent,
  UNSTABLE_ToastQueue as ToastQueue,
  UNSTABLE_ToastRegion as AriaToastRegion,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Toast.module.css";

export interface ToastContentValue {
  /** The message; from the catalog. */
  title: string;
  description?: string;
}

/** How long a toast stays when nobody hovers or focuses it, in milliseconds. */
export const TOAST_TIMEOUT_MS = 5000;

/** The application's queue of toasts; `toastQueue.add({ title }, { timeout })` shows one. */
export const toastQueue = new ToastQueue<ToastContentValue>({ maxVisibleToasts: 3 });

export interface ToastRegionProps {
  /** The accessible name of the region, for example "Notifications"; from the catalog. */
  label: string;
  /** The accessible name of each toast's close button; from the catalog. */
  closeLabel: string;
  /** Another queue than `toastQueue`, for tests and the gallery. */
  queue?: ToastQueue<ToastContentValue>;
}

/** Renders the queued toasts; place it once, at the end of the application. */
export function ToastRegion({ label, closeLabel, queue = toastQueue }: ToastRegionProps) {
  return (
    <AriaToastRegion queue={queue} aria-label={label} className={cx(styles.region)}>
      {({ toast }) => (
        <AriaToast toast={toast} className={cx(styles.toast)}>
          <ToastContent className={cx(styles.content)}>
            <Text slot="title">{toast.content.title}</Text>
            {toast.content.description !== undefined && (
              <Text slot="description" className={cx(styles.description)}>
                {toast.content.description}
              </Text>
            )}
          </ToastContent>
          <Button slot="close" aria-label={closeLabel} className={cx(styles.close)}>
            <X aria-hidden size="1em" />
          </Button>
        </AriaToast>
      )}
    </AriaToastRegion>
  );
}

export { ToastQueue };
