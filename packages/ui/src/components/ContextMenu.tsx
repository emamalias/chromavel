// ContextMenu (SPEC-EDT-005 section 5): the menu of `Menu`, opened at a point (a secondary
// click) or at an element (Shift+F10 or the context-menu key) instead of by a button. It
// has the menu's keyboard behavior; Escape, a click outside or an item's action close it,
// and the caller returns focus to what the menu acts on.

import { type RefObject, useRef } from "react";
import { Menu as AriaMenu, type MenuProps as AriaMenuProps } from "react-aria-components";

import { cx } from "./cx";
import styles from "./Overlay.module.css";
import { Popover } from "./Popover";

/** Where a context menu opens: a point in viewport coordinates, or an element. */
export type ContextMenuAnchor = { x: number; y: number } | HTMLElement;

export interface ContextMenuProps<T> extends Omit<
  AriaMenuProps<T>,
  "className" | "style" | "autoFocus" | "onClose"
> {
  /** Where the menu is open; `null` when it is closed. */
  anchor: ContextMenuAnchor | null;
  /** Called when the menu closes: Escape, a click outside, or an item's action. */
  onClose: () => void;
  "aria-label": string;
}

export function ContextMenu<T extends object>({ anchor, onClose, ...props }: ContextMenuProps<T>) {
  const point = useRef<HTMLSpanElement>(null);
  if (anchor === null) return null;
  const at = anchor instanceof HTMLElement ? null : anchor;
  const trigger: RefObject<Element | null> =
    anchor instanceof HTMLElement ? { current: anchor } : point;
  return (
    <>
      {at !== null && (
        <span
          ref={point}
          aria-hidden
          style={{
            position: "fixed",
            insetInlineStart: 0,
            insetBlockStart: 0,
            transform: `translate(${String(at.x)}px, ${String(at.y)}px)`,
            inlineSize: 0,
            blockSize: 0,
          }}
        />
      )}
      <Popover
        triggerRef={trigger}
        isOpen
        placement="bottom start"
        offset={at === null ? 4 : 0}
        // Opened without a menu trigger, the popover is a dialog; it takes the menu's name.
        aria-label={props["aria-label"]}
        onOpenChange={(open) => {
          if (!open) onClose();
        }}
      >
        {/* A menu opened by the user's gesture takes focus on its first item (ARIA menu pattern). */}
        {/* eslint-disable-next-line jsx-a11y/no-autofocus */}
        <AriaMenu {...props} autoFocus="first" onClose={onClose} className={cx(styles.menu)} />
      </Popover>
    </>
  );
}
