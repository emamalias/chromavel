// The engine development panel, `/dev/engine` (SPEC-ENG-003 section 8, "Development panel"):
// the layer tree, selection, history and document information from the client's view-model
// stores, a control for each initial command, and the bridge inspector. It holds no
// document data of its own: it renders the stores and sends commands. Development and
// test-hooks builds only.

import {
  type Command,
  type EngineClient,
  EngineRequestError,
  type LayerRow,
  type NodeId,
} from "@chromavel/engine-client";
import { Button, Slider, TOAST_TIMEOUT_MS, toastQueue, ToggleButton, Toolbar } from "@chromavel/ui";
import { type CSSProperties, type ReactNode, useRef } from "react";
import { useStore } from "zustand";
import type { StoreApi } from "zustand/vanilla";

import { useServices } from "../app/services";
import { useScreen } from "../app/useScreen";
import { errorMessage, labelMessage } from "../i18n/messages";
import styles from "./EngineRoute.module.css";
import { INSPECTOR_LIMIT, type InspectorState } from "./inspector";
import { t } from "./messages";

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section className={styles.section} aria-labelledby={id}>
      <h2 id={id} className={styles.sectionTitle}>
        {title}
      </h2>
      {children}
    </section>
  );
}

/** Sends a command; a rejection is shown as a toast with its catalog message. */
function useRun(client: EngineClient): (command: Command) => void {
  return (command) => {
    client.dispatch(command).catch((reason: unknown) => {
      const title =
        reason instanceof EngineRequestError ? errorMessage(reason.error) : String(reason);
      toastQueue.add({ title }, { timeout: TOAST_TIMEOUT_MS });
    });
  };
}

const CONTAINERS = new Set<LayerRow["kind"]>(["artboard", "group"]);

/** Where a new layer goes: the first selected container, else the first artboard. */
function insertParent(rows: readonly LayerRow[], selected: readonly NodeId[]): NodeId | null {
  const byId = new Map(rows.map((row) => [row.id, row]));
  const container = selected.find((id) => {
    const row = byId.get(id);
    return row !== undefined && CONTAINERS.has(row.kind);
  });
  return container ?? rows.find((row) => row.kind === "artboard")?.id ?? null;
}

function DocumentSection({ client }: { client: EngineClient }) {
  const info = useStore(client.viewModels.documentInfo, (state) => state.state);
  return (
    <Section id="engine-document" title={t("engine.document")}>
      {info === null ? (
        <p className={styles.muted}>{t("engine.noDocument")}</p>
      ) : (
        <dl className={styles.facts}>
          <dt>{t("engine.fact.name")}</dt>
          <dd>{info.name}</dd>
          <dt>{t("engine.fact.revision")}</dt>
          <dd>{info.revision}</dd>
          <dt>{t("engine.fact.readOnly")}</dt>
          <dd>{info.readOnly ? t("engine.yes") : t("engine.no")}</dd>
          <dt>{t("engine.fact.pages")}</dt>
          <dd>{info.pages.map((page) => page.name).join(", ")}</dd>
          <dt>{t("engine.fact.artboards")}</dt>
          <dd>{info.artboards.map((artboard) => artboard.name).join(", ")}</dd>
        </dl>
      )}
    </Section>
  );
}

function CommandsSection({ client }: { client: EngineClient }) {
  const run = useRun(client);
  const rows = useStore(client.viewModels.layerTree, (state) => state.rows);
  const selected = useStore(client.viewModels.selection, (state) => state.state.ids);
  // The ID of the active opacity interaction, if any; a counter, not document data.
  const interaction = useRef({ next: 1, active: null as number | null });
  const insert = (group: boolean) => {
    const parent = insertParent(rows, selected);
    if (parent === null) {
      toastQueue.add({ title: t("engine.noParent") }, { timeout: TOAST_TIMEOUT_MS });
      return;
    }
    run({
      type: "InsertNode",
      node: group
        ? { name: t("engine.groupName"), kind: "group" }
        : {
            name: t("engine.ellipse"),
            kind: "shape",
            geometry: { type: "ellipse" },
            size: [120, 80],
          },
      parent: { node: parent },
    });
  };
  return (
    <Section id="engine-commands" title={t("engine.commands")}>
      <Toolbar label={t("engine.commands")}>
        <Button
          onPress={() => {
            run({
              type: "NewDocument",
              name: t("engine.newDocument.name"),
              pageName: t("engine.newDocument.page"),
              artboardName: t("engine.newDocument.artboard"),
              artboardSize: [1080, 1080],
            });
          }}
        >
          {t("engine.newDocument")}
        </Button>
        <Button
          onPress={() => {
            insert(false);
          }}
        >
          {t("engine.insertEllipse")}
        </Button>
        <Button
          onPress={() => {
            insert(true);
          }}
        >
          {t("engine.insertGroup")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "DeleteNodes" });
          }}
        >
          {t("engine.delete")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Group", name: t("engine.groupName") });
          }}
        >
          {t("engine.group")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Ungroup" });
          }}
        >
          {t("engine.ungroup")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Duplicate" });
          }}
        >
          {t("engine.duplicate")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Reorder", to: { type: "Front" } });
          }}
        >
          {t("engine.front")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Reorder", to: { type: "Forward" } });
          }}
        >
          {t("engine.forward")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Reorder", to: { type: "Backward" } });
          }}
        >
          {t("engine.backward")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Reorder", to: { type: "Back" } });
          }}
        >
          {t("engine.back")}
        </Button>
        <Button
          onPress={() => {
            run({ type: "Select", ids: [], mode: "Replace" });
          }}
        >
          {t("engine.selectNone")}
        </Button>
      </Toolbar>
      {/* Dragging previews the opacity through an interaction; releasing commits it. */}
      <Slider
        label={t("engine.opacity")}
        minValue={0}
        maxValue={1}
        step={0.01}
        defaultValue={1}
        onChange={(value) => {
          const state = interaction.current;
          if (state.active === null) {
            state.active = state.next;
            state.next += 1;
            run({ type: "BeginInteraction", interaction: state.active });
          }
          run({ type: "UpdateInteraction", interaction: state.active, patch: { opacity: value } });
        }}
        onChangeEnd={() => {
          const state = interaction.current;
          if (state.active === null) return;
          run({ type: "CommitInteraction", interaction: state.active });
          state.active = null;
        }}
      />
    </Section>
  );
}

function LayersSection({ client }: { client: EngineClient }) {
  const run = useRun(client);
  const rows = useStore(client.viewModels.layerTree, (state) => state.rows);
  const selected = useStore(client.viewModels.selection, (state) => state.state.ids);
  return (
    <Section id="engine-layers" title={t("engine.layers")}>
      {rows.length === 0 ? (
        <p className={styles.muted}>{t("engine.noLayers")}</p>
      ) : (
        <ul className={styles.layers} aria-labelledby="engine-layers">
          {rows.map((row) => (
            <li
              key={row.id}
              className={styles.layer}
              style={{ "--depth": row.depth } as CSSProperties}
            >
              <ToggleButton
                label={t("engine.layer", {
                  name: row.name,
                  kind: t("engine.kind", { kind: row.kind }),
                })}
                isSelected={selected.includes(row.id)}
                onChange={() => {
                  run({ type: "Select", ids: [row.id], mode: "Toggle" });
                }}
              />
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}

function SelectionSection({ client }: { client: EngineClient }) {
  const selection = useStore(client.viewModels.selection, (state) => state.state);
  const bounds = selection.bounds;
  return (
    <Section id="engine-selection" title={t("engine.selection")}>
      <p className={styles.muted}>{t("engine.selected", { count: selection.ids.length })}</p>
      {bounds === null ? null : (
        <p className={styles.muted}>
          {t("engine.bounds", {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width,
            height: bounds.height,
          })}
        </p>
      )}
    </Section>
  );
}

function HistorySection({ client }: { client: EngineClient }) {
  const run = useRun(client);
  const history = useStore(client.viewModels.history, (state) => state.state);
  return (
    <Section id="engine-history" title={t("engine.history")}>
      <Toolbar label={t("engine.history")}>
        <Button
          isDisabled={!history.canUndo}
          onPress={() => {
            run({ type: "Undo" });
          }}
        >
          {history.undoLabel === undefined
            ? t("engine.undo")
            : t("engine.undoLabel", { label: labelMessage(history.undoLabel) })}
        </Button>
        <Button
          isDisabled={!history.canRedo}
          onPress={() => {
            run({ type: "Redo" });
          }}
        >
          {history.redoLabel === undefined
            ? t("engine.redo")
            : t("engine.redoLabel", { label: labelMessage(history.redoLabel) })}
        </Button>
      </Toolbar>
    </Section>
  );
}

function InspectorSection({ inspector }: { inspector: StoreApi<InspectorState> }) {
  const records = useStore(inspector, (state) => state.records);
  return (
    <Section id="engine-inspector" title={t("engine.inspector")}>
      <table className={styles.table}>
        <caption>{t("engine.inspector.caption", { limit: INSPECTOR_LIMIT })}</caption>
        <thead>
          <tr>
            <th scope="col">{t("engine.inspector.seq")}</th>
            <th scope="col">{t("engine.inspector.direction")}</th>
            <th scope="col">{t("engine.inspector.kind")}</th>
            <th scope="col">{t("engine.inspector.id")}</th>
            <th scope="col">{t("engine.inspector.detail")}</th>
            <th scope="col">{t("engine.inspector.time")}</th>
          </tr>
        </thead>
        <tbody>
          {[...records].reverse().map((record) => (
            <tr key={record.seq}>
              <td>{record.seq}</td>
              <td>
                {record.direction === "sent"
                  ? t("engine.inspector.sent")
                  : t("engine.inspector.received")}
              </td>
              <td>{record.kind}</td>
              <td>{record.id ?? ""}</td>
              <td>{record.detail ?? ""}</td>
              <td>
                {record.roundTripMs === null
                  ? ""
                  : t("engine.inspector.ms", { value: record.roundTripMs.toFixed(1) })}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </Section>
  );
}

export function EngineRoute() {
  const title = t("engine.title");
  const heading = useScreen(title);
  const { client, inspector } = useServices();
  return (
    <main className={styles.page}>
      <h1 ref={heading} tabIndex={-1} className={styles.title}>
        {title}
      </h1>
      <p className={styles.intro}>{t("engine.intro")}</p>
      {client === null ? (
        <p className={styles.muted}>{t("engine.unavailable")}</p>
      ) : (
        <>
          <CommandsSection client={client} />
          <div className={styles.columns}>
            <LayersSection client={client} />
            <div className={styles.columns}>
              <SelectionSection client={client} />
              <HistorySection client={client} />
              <DocumentSection client={client} />
            </div>
          </div>
        </>
      )}
      {inspector === null ? null : <InspectorSection inspector={inspector} />}
    </main>
  );
}
