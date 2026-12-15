// Menu (SPEC-EDT-010 FR-32): a list of actions in a popover, opened by MenuTrigger or, as
// a submenu, by SubmenuTrigger. Items can show a keyboard shortcut and take part in a
// single or multiple selection; React Aria provides the keyboard behavior (arrows, Home,
// End, type-ahead, Escape returns focus to the trigger).

import { Check, ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import {
  Header,
  Keyboard,
  Menu as AriaMenu,
  MenuItem as AriaMenuItem,
  type MenuItemProps as AriaMenuItemProps,
  type MenuProps as AriaMenuProps,
  MenuSection as AriaMenuSection,
  type MenuSectionProps as AriaMenuSectionProps,
  MenuTrigger,
  Separator,
  SubmenuTrigger,
  Text,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Overlay.module.css";
import { Popover } from "./Popover";

export { MenuTrigger, SubmenuTrigger };

export interface MenuProps<T> extends Omit<AriaMenuProps<T>, "className" | "style"> {
  /** A submenu opens beside its item; a menu opens below its button. */
  isSubmenu?: boolean;
}

/** The menu and its popover; place it after the trigger button, or after a submenu's item. */
export function Menu<T extends object>({ isSubmenu = false, ...props }: MenuProps<T>) {
  return (
    <Popover placement={isSubmenu ? "end top" : "bottom start"}>
      <AriaMenu {...props} className={cx(styles.menu)} />
    </Popover>
  );
}

export interface MenuItemProps<T> extends Omit<
  AriaMenuItemProps<T>,
  "className" | "style" | "children"
> {
  children: string;
  /** The shortcut as shown to the user, already formatted for the platform. */
  shortcut?: string;
}

export function MenuItem<T extends object>({ children, shortcut, ...props }: MenuItemProps<T>) {
  return (
    <AriaMenuItem {...props} textValue={children} className={cx(styles.menuItem)}>
      {({ isSelected, selectionMode, hasSubmenu }) => (
        <>
          {selectionMode !== "none" && (
            <span className={cx(styles.check)}>
              {isSelected && <Check aria-hidden size="1em" />}
            </span>
          )}
          <Text slot="label" className={cx(styles.menuLabel)}>
            {children}
          </Text>
          {shortcut !== undefined && (
            <Keyboard className={cx(styles.shortcut)}>{shortcut}</Keyboard>
          )}
          {hasSubmenu && <ChevronRight aria-hidden size="1em" className={cx(styles.submenuMark)} />}
        </>
      )}
    </AriaMenuItem>
  );
}

export interface MenuSectionProps<T> extends Omit<AriaMenuSectionProps<T>, "className" | "style"> {
  /** A visible heading for the section, from the catalog. */
  title?: string;
  children: ReactNode;
}

export function MenuSection<T extends object>({ title, children, ...props }: MenuSectionProps<T>) {
  return (
    <AriaMenuSection {...props} className={cx(styles.menuSection)}>
      {title !== undefined && <Header className={cx(styles.menuHeader)}>{title}</Header>}
      {children}
    </AriaMenuSection>
  );
}

export function MenuSeparator() {
  return <Separator className={cx(styles.separator)} />;
}
