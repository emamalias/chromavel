// ListBox (SPEC-EDT-009 section 8, the new-design dialog's presets): a labeled list of
// options shown in place, single selection, with sections under headings; the arrow keys
// move through the options and select them. An option has a name and a detail line.

import { Check } from "lucide-react";
import type { ReactNode } from "react";
import {
  Header,
  ListBox as AriaListBox,
  ListBoxItem as AriaListBoxItem,
  type ListBoxItemProps as AriaListBoxItemProps,
  type ListBoxProps as AriaListBoxProps,
  ListBoxSection as AriaListBoxSection,
  type Selection,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Field.module.css";

export interface ListBoxProps<T> extends Omit<
  AriaListBoxProps<T>,
  "className" | "style" | "selectionMode" | "selectedKeys" | "onSelectionChange"
> {
  /** The accessible name; from the catalog. */
  "aria-label": string;
  /** The selected option; `null` for none. */
  selectedKey: string | null;
  onSelectionChange: (key: string) => void;
}

export function ListBox<T extends object>({
  selectedKey,
  onSelectionChange,
  ...props
}: ListBoxProps<T>) {
  return (
    <AriaListBox
      {...props}
      className={cx(styles.listBox, styles.inlineList)}
      selectionMode="single"
      // Selection follows focus, so the arrow keys choose (section 8).
      selectionBehavior="replace"
      disallowEmptySelection
      selectedKeys={selectedKey === null ? [] : [selectedKey]}
      onSelectionChange={(keys: Selection) => {
        if (keys === "all") return;
        const [key] = keys;
        if (key !== undefined) onSelectionChange(String(key));
      }}
    />
  );
}

export interface ListBoxSectionProps {
  /** The section's heading; from the catalog. */
  title: string;
  children: ReactNode;
}

export function ListBoxSection({ title, children }: ListBoxSectionProps) {
  return (
    <AriaListBoxSection className={cx(styles.listSection)}>
      <Header className={cx(styles.listHeader)}>{title}</Header>
      {children}
    </AriaListBoxSection>
  );
}

export interface ListBoxItemProps extends Omit<
  AriaListBoxItemProps,
  "className" | "style" | "children" | "textValue"
> {
  /** The option's name. */
  children: string;
  /** A second line, such as a size. */
  detail?: string;
}

export function ListBoxItem({ children, detail, ...props }: ListBoxItemProps) {
  return (
    <AriaListBoxItem
      {...props}
      textValue={detail === undefined ? children : `${children}, ${detail}`}
      className={cx(styles.option)}
    >
      {({ isSelected }) => (
        <>
          <span className={cx(styles.check)}>{isSelected && <Check aria-hidden size="1em" />}</span>
          <span className={cx(styles.optionText)}>
            {children}
            {detail !== undefined && <span className={cx(styles.optionDetail)}>{detail}</span>}
          </span>
        </>
      )}
    </AriaListBoxItem>
  );
}
