// Tabs (SPEC-EDT-010 FR-32): arrow keys move between tabs and select them, Home and End go
// to the first and last; Tab moves into the selected panel.

import {
  Tab as AriaTab,
  TabList as AriaTabList,
  type TabListProps as AriaTabListProps,
  TabPanel as AriaTabPanel,
  type TabPanelProps as AriaTabPanelProps,
  type TabProps as AriaTabProps,
  Tabs as AriaTabs,
  type TabsProps as AriaTabsProps,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Tabs.module.css";

export type TabsProps = Omit<AriaTabsProps, "className" | "style">;

export function Tabs(props: TabsProps) {
  return <AriaTabs {...props} className={cx(styles.tabs)} />;
}

export interface TabListProps<T> extends Omit<
  AriaTabListProps<T>,
  "className" | "style" | "aria-label"
> {
  /** The accessible name of the set of tabs; from the catalog. */
  label: string;
}

export function TabList<T extends object>({ label, ...props }: TabListProps<T>) {
  return <AriaTabList {...props} aria-label={label} className={cx(styles.tabList)} />;
}

export interface TabProps extends Omit<AriaTabProps, "className" | "style" | "children"> {
  children: string;
}

export function Tab(props: TabProps) {
  return <AriaTab {...props} className={cx(styles.tab)} />;
}

export type TabPanelProps = Omit<AriaTabPanelProps, "className" | "style">;

export function TabPanel(props: TabPanelProps) {
  return <AriaTabPanel {...props} className={cx(styles.tabPanel)} />;
}
