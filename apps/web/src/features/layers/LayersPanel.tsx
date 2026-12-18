// The layers panel (SPEC-EDT-005): the `LayerTree` view model as a virtualized tree grid in
// the editor's left panel. It holds no document state (TR-5): rows, names, flags and the
// selection come from the engine's stores, and every action is an engine command. Its own
// state is interface state in the `ui` store: the expanded rows and the row being renamed.

import type { EngineClient, LayerRow, NodeId } from "@chromavel/engine-client";
import {
  ChevronRight,
  CircleHelp,
  cx,
  Eye,
  EyeOff,
  Folder,
  FolderOpen,
  Frame,
  type Icon,
  Image,
  type Key,
  ListLayout,
  Lock,
  LockOpen,
  type Selection,
  Shapes,
  TextField,
  Tree,
  TreeButton as Button,
  TreeCollection as Collection,
  TreeItem,
  TreeItemContent,
  Type,
  Virtualizer,
} from "@chromavel/ui";
import {
  createContext,
  type CSSProperties,
  type KeyboardEvent,
  memo,
  type MouseEvent,
  type PointerEvent,
  use,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import { t } from "../../i18n/messages";
import styles from "./Layers.module.css";
import {
  type Expansion,
  hiddenInTree,
  isExpanded,
  type LayerItem,
  nest,
  NO_EXPANSION,
  range,
  revealed,
  shownRows,
  withExpanded,
} from "./tree";

/** Row height in CSS pixels (section 8); the list layout and the reveal scroll use it. */
export const ROW_HEIGHT = 32;

const KIND_ICONS: Record<LayerRow["kind"], Icon> = {
  artboard: Frame,
  group: Folder,
  shape: Shapes,
  image: Image,
  text: Type,
  unknown: CircleHelp,
};

/** Called with a row's node each time its content renders; set by the render-count tests
 * (TR-2). */
export const RowRenderProbe = createContext<((id: NodeId) => void) | null>(null);

interface PanelContext {
  client: EngineClient;
  readOnly: boolean;
  /** The element above the tree that holds the rename field (FR-17). */
  overlay: HTMLDivElement | null;
}

const LayersContext = createContext<PanelContext | null>(null);

/** The last items built for each session, reused where unchanged so that rows keep their
 * identity across updates (TR-2). */
const previousItems = new WeakMap<EngineClient, ReadonlyMap<NodeId, LayerItem>>();

function usePanel(): PanelContext {
  const context = use(LayersContext);
  if (context === null) throw new Error("a layer row outside the layers panel");
  return context;
}

/** The accessible name of a row: its name, kind and own states (section 8). */
export function rowName(row: LayerRow): string {
  return t("layers.row", {
    name: row.name,
    kind: row.kind,
    hidden: String(!row.visible),
    locked: String(row.locked),
  });
}

export function LayersPanel({ client }: { client: EngineClient }) {
  const { ui } = useServices();
  const layers = useStore(client.viewModels.layerTree);
  const selectionIds = useStore(client.viewModels.selection, (model) => model.state.ids);
  const documentId = useStore(client.viewModels.documentInfo, (model) => model.state?.id ?? null);
  const readOnly = useStore(
    client.viewModels.documentInfo,
    (model) => model.state?.readOnly ?? false,
  );
  const storedExpansion = useStore(ui, (state) => state.expansion);
  const expansionDocument = useStore(ui, (state) => state.layersDocument);
  // A new document starts from the default expansion (FR-4).
  const expansion = expansionDocument === documentId ? storedExpansion : NO_EXPANSION;

  const { items, shown } = useMemo(() => {
    const nested = nest(layers.rows, expansion, previousItems.get(client) ?? new Map());
    previousItems.set(client, nested.byId);
    return { items: nested.items, shown: shownRows(layers.rows, expansion) };
  }, [client, layers.rows, expansion]);

  const expandedKeys = useMemo(
    () =>
      new Set<Key>(
        shown.filter((row) => row.hasChildren && isExpanded(row, expansion)).map((row) => row.id),
      ),
    [shown, expansion],
  );
  const selectedKeys = useMemo(() => new Set<Key>(selectionIds), [selectionIds]);

  const onExpandedChange = (keys: Set<Key>) => {
    let next: Expansion = expansion;
    for (const row of shown) {
      if (row.hasChildren) next = withExpanded(next, row, keys.has(row.id));
    }
    ui.getState().setExpansion(documentId, next);
  };

  // Selections the panel itself sent are not revealed (FR-5): their rows are already shown.
  const fromPanel = useRef(false);
  const select = (ids: NodeId[] | "all") => {
    fromPanel.current = true;
    const command =
      ids === "all"
        ? ({ type: "SelectAll" } as const)
        : ({ type: "Select", ids, mode: "Replace" } as const);
    client
      .dispatch(command)
      .catch(() => undefined)
      .finally(() => {
        fromPanel.current = false;
      });
  };
  // FR-9: a `Shift`-click selects the shown rows from the anchor, the row last selected
  // without `Shift`, to the clicked row; the tree widget's own anchor differs, so pointer
  // presses are noted before the widget handles them.
  const press = useRef<{ row: NodeId; shift: boolean } | null>(null);
  const anchor = useRef<NodeId | null>(null);
  const onPointerDownCapture = (event: PointerEvent<HTMLDivElement>) => {
    const id = rowOf(event.target);
    press.current = id === null ? null : { row: id, shift: event.shiftKey };
  };
  const onSelectionChange = (keys: Selection) => {
    const pressed = press.current;
    press.current = null;
    if (keys === "all") {
      select("all");
      return;
    }
    if (pressed?.shift === true) {
      select(range(shown, anchor.current ?? pressed.row, pressed.row));
      return;
    }
    anchor.current = pressed?.row ?? rowOf(document.activeElement);
    select([...keys].map(String));
  };

  // FR-5: a selection made elsewhere opens the rows above it and scrolls to it.
  const tree = useRef<HTMLDivElement>(null);
  const pendingScroll = useRef(false);
  useEffect(
    () =>
      client.viewModels.selection.subscribe((model, previous) => {
        if (model.state.ids === previous.state.ids || fromPanel.current) return;
        const ids = model.state.ids;
        if (ids.length === 0) return;
        const state = ui.getState();
        const docId = client.viewModels.documentInfo.getState().state?.id ?? null;
        const base = state.layersDocument === docId ? state.expansion : NO_EXPANSION;
        const byId = client.viewModels.layerTree.getState().byId;
        const next = revealed(byId, base, ids);
        if (next !== base || state.layersDocument !== docId) state.setExpansion(docId, next);
        pendingScroll.current = true;
      }),
    [client, ui],
  );
  useLayoutEffect(() => {
    if (!pendingScroll.current) return;
    pendingScroll.current = false;
    const element = tree.current;
    const selected = new Set(selectionIds);
    const index = shown.findIndex((row) => selected.has(row.id));
    if (element === null || index < 0) return;
    const visibleTop = element.scrollTop;
    const visibleBottom = visibleTop + element.clientHeight;
    const anyVisible = shown.some((row, at) => {
      const top = at * ROW_HEIGHT;
      return selected.has(row.id) && top >= visibleTop && top + ROW_HEIGHT <= visibleBottom;
    });
    if (!anyVisible) {
      element.scrollTop = Math.max(0, index * ROW_HEIGHT - (element.clientHeight - ROW_HEIGHT) / 2);
    }
  });

  // A rename of a node that no longer exists closes (section 9).
  const renaming = useStore(ui, (state) => state.renaming);
  useEffect(() => {
    if (renaming !== null && !layers.byId.has(renaming)) ui.getState().setRenaming(null);
  }, [renaming, layers.byId, ui]);

  // FR-12: a click on the empty area below the rows clears the selection.
  const onClick = (event: MouseEvent<HTMLDivElement>) => {
    const target = event.target as Element;
    if (target.closest('[role="row"]') !== null) return;
    if (selectionIds.length > 0) select([]);
  };
  // FR-17: F2 on the focused row starts renaming it.
  const onKeyDownCapture = (event: KeyboardEvent<HTMLDivElement>) => {
    press.current = null;
    if (event.key !== "F2" || readOnly) return;
    const id = rowOf(event.target);
    if (id === null) return;
    event.preventDefault();
    event.stopPropagation();
    ui.getState().setRenaming(id);
  };

  // The rename field lies over its row but outside the tree grid, whose cells would take
  // its arrow keys (FR-18).
  const [overlay, setOverlay] = useState<HTMLDivElement | null>(null);
  const context = useMemo(() => ({ client, readOnly, overlay }), [client, readOnly, overlay]);
  if (layers.rows.length === 0) {
    return <p className={styles.empty}>{t("editor.layers.empty")}</p>;
  }
  return (
    <LayersContext value={context}>
      <div
        ref={setOverlay}
        className={styles.frame}
        onKeyDownCapture={onKeyDownCapture}
        onPointerDownCapture={onPointerDownCapture}
      >
        <Virtualizer layout={ListLayout} layoutOptions={{ rowSize: ROW_HEIGHT }}>
          <Tree
            ref={tree}
            aria-label={t("layers.tree")}
            className={styles.tree ?? ""}
            items={items}
            selectionMode="multiple"
            selectionBehavior="replace"
            selectedKeys={selectedKeys}
            onSelectionChange={onSelectionChange}
            expandedKeys={expandedKeys}
            onExpandedChange={onExpandedChange}
            onClick={onClick}
          >
            {renderItem}
          </Tree>
        </Virtualizer>
      </div>
    </LayersContext>
  );
}

/** The node of the row that holds `target`, if any. */
function rowOf(target: EventTarget | null): NodeId | null {
  if (!(target instanceof Element)) return null;
  return target.closest('[role="row"]')?.getAttribute("data-key") ?? null;
}

/** One tree item; recursive for expanded rows. Stable, so that the tree caches items. */
function renderItem(item: LayerItem) {
  const { row } = item;
  return (
    <TreeItem
      id={item.id}
      textValue={row.name}
      aria-label={rowName(row)}
      hasChildItems={row.hasChildren}
      className={styles.row ?? ""}
    >
      <TreeItemContent>
        {({ isSelected, isExpanded: open, level }) => (
          <RowContent row={row} selected={isSelected} open={open} level={level} />
        )}
      </TreeItemContent>
      <Collection items={item.children}>{renderItem}</Collection>
    </TreeItem>
  );
}

interface RowContentProps {
  row: LayerRow;
  selected: boolean;
  open: boolean;
  level: number;
}

/** A row's content (FR-2): expander, kind icon, name or rename field, lock and visibility. */
const RowContent = memo(function RowContent({ row, selected, open, level }: RowContentProps) {
  const { client, readOnly } = usePanel();
  const { ui } = useServices();
  use(RowRenderProbe)?.(row.id);
  const dimmed = useStore(client.viewModels.layerTree, (state) => hiddenInTree(state.byId, row.id));
  const renaming = useStore(ui, (state) => state.renaming === row.id);
  const KindIcon = row.kind === "group" && open ? FolderOpen : KIND_ICONS[row.kind];

  // FR-15, FR-16: the row's node alone, or the whole selection when the row is selected.
  const toggle = (patch: { visible: boolean } | { locked: boolean }) => {
    const ids = selected ? undefined : [row.id];
    client
      .dispatch({ type: "SetProps", ...(ids === undefined ? {} : { ids }), patch })
      .catch(() => undefined);
  };
  const startRename = () => {
    if (!readOnly) ui.getState().setRenaming(row.id);
  };

  return (
    <div
      className={cx(styles.content, dimmed && styles.dimmed)}
      style={{
        paddingInlineStart: `calc(${String(Math.min(level - 1, 8))} * var(--layers-indent))`,
      }}
    >
      {row.hasChildren ? (
        <Button slot="chevron" className={cx(styles.chevron, open && styles.open)}>
          <ChevronRight aria-hidden size="1em" />
        </Button>
      ) : (
        <span className={styles.chevron} />
      )}
      <KindIcon aria-hidden size="1em" className={styles.kind} />
      {/* Double-click is the pointer twin of F2 on the row (FR-17), which keyboards use. */}
      {/* eslint-disable-next-line jsx-a11y/no-static-element-interactions */}
      <span
        className={cx(styles.name, renaming && styles.renaming)}
        title={row.name}
        // A layer's name is document content, not interface text.
        translate="no"
        onDoubleClick={startRename}
      >
        {row.name}
        {renaming && <RenameField row={row} />}
      </span>
      <Button
        className={cx(styles.toggle, row.locked && styles.on)}
        aria-label={t(row.locked ? "layers.unlock" : "layers.lock", { name: row.name })}
        isDisabled={readOnly}
        onPress={() => {
          toggle({ locked: !row.locked });
        }}
      >
        {row.locked ? <Lock aria-hidden size="1em" /> : <LockOpen aria-hidden size="1em" />}
      </Button>
      <Button
        className={cx(styles.toggle, !row.visible && styles.on)}
        aria-label={t(row.visible ? "layers.hide" : "layers.show", { name: row.name })}
        isDisabled={readOnly}
        onPress={() => {
          toggle({ visible: !row.visible });
        }}
      >
        {row.visible ? <Eye aria-hidden size="1em" /> : <EyeOff aria-hidden size="1em" />}
      </Button>
    </div>
  );
});

/** FR-17, FR-18: the name in a text field; `Enter` or blur commits, `Escape` cancels. */
function RenameField({ row }: { row: LayerRow }) {
  const { client, overlay } = usePanel();
  const { ui } = useServices();
  const [draft, setDraft] = useState(row.name);
  const [place, setPlace] = useState<CSSProperties>({});
  const anchor = useRef<HTMLSpanElement>(null);
  const done = useRef(false);
  // The field covers the name it edits, also while the list scrolls (section 8).
  useLayoutEffect(() => {
    if (overlay === null) return;
    const follow = () => {
      const name = anchor.current?.parentElement;
      if (name == null) return;
      const box = name.getBoundingClientRect();
      const frame = overlay.getBoundingClientRect();
      setPlace({
        insetBlockStart: box.top - frame.top,
        insetInlineStart: box.left - frame.left,
        inlineSize: Math.max(box.width, 48),
        blockSize: box.height,
      });
    };
    follow();
    overlay.addEventListener("scroll", follow, true);
    return () => {
      overlay.removeEventListener("scroll", follow, true);
    };
  }, [overlay]);
  const rowElement = () =>
    overlay?.querySelector<HTMLElement>(`[role="row"][data-key="${CSS.escape(row.id)}"]`) ?? null;
  const finish = (commit: boolean, refocus: boolean) => {
    if (done.current) return;
    done.current = true;
    const name = draft.trim();
    if (commit && name !== "" && name !== row.name) {
      client.dispatch({ type: "SetProps", ids: [row.id], patch: { name } }).catch(() => undefined);
    }
    const target = refocus ? rowElement() : null;
    ui.getState().setRenaming(null);
    target?.focus();
  };
  const field = (
    <div className={styles.rename} style={place}>
      <TextField
        label={t("layers.rename")}
        hideLabel
        compact
        // The user asked to rename, so focus moves into the field (FR-17).
        // eslint-disable-next-line jsx-a11y/no-autofocus
        autoFocus
        value={draft}
        onChange={setDraft}
        onFocus={(event) => {
          event.target.select();
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") finish(true, true);
          if (event.key === "Escape") finish(false, true);
        }}
        onBlur={() => {
          finish(true, false);
        }}
      />
    </div>
  );
  return (
    <span ref={anchor} hidden>
      {overlay !== null && createPortal(field, overlay)}
    </span>
  );
}
