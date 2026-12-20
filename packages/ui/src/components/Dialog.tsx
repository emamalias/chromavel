// Dialog, Modal and AlertDialog (SPEC-EDT-010 FR-32). A Modal traps focus, restores it on
// close and, unless told otherwise, closes with Escape or a click outside. AlertDialog is
// for messages that need a decision: role `alertdialog`, and neither Escape nor a click
// outside dismisses it (FR-29).

import type { ReactNode } from "react";
import {
  Dialog as AriaDialog,
  DialogTrigger,
  Heading,
  Modal as AriaModal,
  ModalOverlay,
  type ModalOverlayProps,
} from "react-aria-components";

import { Button } from "./Button";
import { cx } from "./cx";
import styles from "./Overlay.module.css";

export { DialogTrigger };

export interface ModalProps extends Omit<ModalOverlayProps, "className" | "style"> {
  /** Where the frame sits: centered, or in the upper third (the command palette). */
  placement?: "center" | "top";
}

/** The modal layer: a backdrop and a frame for one Dialog, centered by default. */
export function Modal({ isDismissable = true, placement = "center", ...props }: ModalProps) {
  return (
    <ModalOverlay
      {...props}
      isDismissable={isDismissable}
      className={cx(styles.backdrop, placement === "top" && styles.top)}
    >
      <AriaModal className={cx(styles.modal)}>{props.children}</AriaModal>
    </ModalOverlay>
  );
}

export interface DialogProps {
  /** The dialog's title, its accessible name; from the catalog. */
  title: string;
  children: ReactNode;
  role?: "dialog" | "alertdialog";
}

export function Dialog({ title, children, role = "dialog" }: DialogProps) {
  return (
    <AriaDialog role={role} className={cx(styles.dialog)}>
      <Heading slot="title" className={cx(styles.dialogTitle)}>
        {title}
      </Heading>
      {children}
    </AriaDialog>
  );
}

/** A row of dialog buttons, the primary action last. */
export function DialogActions({ children }: { children: ReactNode }) {
  return <div className={cx(styles.dialogActions)}>{children}</div>;
}

export interface AlertDialogProps extends Omit<DialogProps, "role"> {
  isOpen: boolean;
  /** The primary action, which has initial focus; its label comes from the catalog. */
  action: { label: string; onPress: () => void };
  /** Further buttons, shown before the primary action. */
  secondaryActions?: ReactNode;
}

/** A modal alert dialog that only its own buttons can close. */
export function AlertDialog({
  isOpen,
  action,
  secondaryActions,
  children,
  title,
}: AlertDialogProps) {
  return (
    <Modal isOpen={isOpen} isDismissable={false} isKeyboardDismissDisabled>
      <Dialog title={title} role="alertdialog">
        {children}
        <DialogActions>
          {secondaryActions}
          {/* The alert dialog pattern puts initial focus on the action that resolves it. */}
          {/* eslint-disable-next-line jsx-a11y/no-autofocus */}
          <Button variant="primary" autoFocus onPress={action.onPress}>
            {action.label}
          </Button>
        </DialogActions>
      </Dialog>
    </Modal>
  );
}
