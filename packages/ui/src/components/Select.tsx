// Select (SPEC-EDT-010 FR-32): a button that opens a list of options. Arrow keys, Home,
// End and type-ahead move; Enter or Space chooses; Escape closes and returns focus.

import { Check, ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import {
  Button,
  Label,
  ListBox,
  ListBoxItem,
  type ListBoxItemProps,
  Select as AriaSelect,
  type SelectProps as AriaSelectProps,
  SelectValue,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Field.module.css";
import { Popover } from "./Popover";

export interface SelectProps<T extends object> extends Omit<
  AriaSelectProps<T>,
  "className" | "style" | "children" | "placeholder"
> {
  /** The visible label and accessible name; from the catalog. */
  label: string;
  /** Shown while nothing is selected; from the catalog. */
  placeholder: string;
  children: ReactNode;
}

export function Select<T extends object>({
  label,
  placeholder,
  children,
  ...props
}: SelectProps<T>) {
  return (
    <AriaSelect {...props} placeholder={placeholder} className={cx(styles.field)}>
      <Label className={cx(styles.label)}>{label}</Label>
      <Button className={cx(styles.control, styles.selectButton)}>
        <SelectValue className={cx(styles.selectValue)} />
        <ChevronDown aria-hidden size="1em" />
      </Button>
      <Popover placement="bottom start">
        <ListBox className={cx(styles.listBox)}>{children}</ListBox>
      </Popover>
    </AriaSelect>
  );
}

export interface SelectItemProps extends Omit<
  ListBoxItemProps,
  "className" | "style" | "children"
> {
  children: string;
}

export function SelectItem({ children, ...props }: SelectItemProps) {
  return (
    <ListBoxItem {...props} textValue={children} className={cx(styles.option)}>
      {({ isSelected }) => (
        <>
          <span className={cx(styles.check)}>{isSelected && <Check aria-hidden size="1em" />}</span>
          {children}
        </>
      )}
    </ListBoxItem>
  );
}
