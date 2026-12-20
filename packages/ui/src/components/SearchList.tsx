// A search field that controls a list of actions (SPEC-EDT-011 section 8, the command
// palette): React Aria's `Autocomplete` around a `SearchField` and a `ListBox`, so focus
// stays in the field while the arrow, `Home`, `End` and page keys move the highlight, which
// is exposed through `aria-activedescendant`, and `Enter` acts on the highlighted option.
// The caller filters and orders the options; this component shows them as given.
//
// An unavailable option stays in the list, reachable with the keys, and is exposed as
// disabled (`aria-disabled`); acting on it calls `onUnavailable` instead of `onAction`.

import type { KeyboardEvent, ReactNode } from "react";
import { Autocomplete, Input, ListBox, ListBoxItem, SearchField } from "react-aria-components";

import { cx } from "./cx";
import styles from "./SearchList.module.css";

export interface SearchListOption {
  id: string;
  /** The option's text for assistive technology. */
  textValue: string;
  /** Shown dimmed and exposed as disabled, but reachable. */
  unavailable?: boolean;
  children: ReactNode;
}

export interface SearchListProps {
  /** The search field's accessible name and placeholder; from the catalog. */
  searchLabel: string;
  /** The list's accessible name; from the catalog. */
  listLabel: string;
  /** Shown in place of the list when it is empty; from the catalog. */
  emptyText: string;
  query: string;
  onQueryChange: (query: string) => void;
  options: readonly SearchListOption[];
  onAction: (id: string) => void;
  onUnavailable: (id: string) => void;
  /** Keys pressed in the search field, before the list handles them. */
  onKeyDown?: (event: KeyboardEvent) => void;
}

export function SearchList({
  searchLabel,
  listLabel,
  emptyText,
  query,
  onQueryChange,
  options,
  onAction,
  onUnavailable,
  onKeyDown,
}: SearchListProps) {
  const unavailable = new Set(
    options.filter((option) => option.unavailable === true).map((option) => option.id),
  );
  return (
    <Autocomplete
      inputValue={query}
      onInputChange={onQueryChange}
      // The options come filtered; a filter that keeps them all lets the autocomplete
      // highlight the first one whenever the query changes.
      filter={() => true}
    >
      <SearchField
        aria-label={searchLabel}
        // The dialog opens on the field.
        // eslint-disable-next-line jsx-a11y/no-autofocus
        autoFocus
        className={cx(styles.search)}
        {...(onKeyDown !== undefined && { onKeyDown })}
      >
        <Input placeholder={searchLabel} className={cx(styles.input)} />
      </SearchField>
      <ListBox
        aria-label={listLabel}
        items={options}
        className={cx(styles.list)}
        shouldFocusWrap
        renderEmptyState={() => <p className={cx(styles.empty)}>{emptyText}</p>}
        onAction={(key) => {
          const id = String(key);
          if (unavailable.has(id)) onUnavailable(id);
          else onAction(id);
        }}
      >
        {(option) => (
          <ListBoxItem
            id={option.id}
            textValue={option.textValue}
            // React Aria would skip a disabled option; this one stays reachable and is only
            // exposed as disabled. The option takes no ARIA attributes, so the ref sets it.
            ref={(element: HTMLDivElement | null) => {
              if (element === null) return;
              if (option.unavailable === true) element.setAttribute("aria-disabled", "true");
              else element.removeAttribute("aria-disabled");
            }}
            className={cx(styles.option, option.unavailable === true && styles.unavailable)}
          >
            {option.children}
          </ListBoxItem>
        )}
      </ListBox>
    </Autocomplete>
  );
}
