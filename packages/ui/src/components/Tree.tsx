// Tree (SPEC-EDT-005 section 5): React Aria Components' tree grid with its virtualizer, for
// the layers panel. The pieces are passed through unstyled: the panel draws its own rows.
// `TreeButton` is a button inside a row, such as the expander (`slot="chevron"`) or a
// row's toggles; its accessible name comes from the caller's catalog. Drag and drop is
// React Aria's `useDragAndDrop` with its `DropIndicator` (FR-21 – FR-25).

export {
  type DragAndDropOptions,
  DropIndicator,
  type DropTarget,
  type Key,
  ListLayout,
  type Selection,
  Tree,
  Collection as TreeCollection,
  TreeItem,
  TreeItemContent,
  type TreeItemContentProps,
  type TreeItemProps,
  type TreeProps,
  useDragAndDrop,
  Virtualizer,
} from "react-aria-components";
export { Button as TreeButton, type ButtonProps as TreeButtonProps } from "react-aria-components";
