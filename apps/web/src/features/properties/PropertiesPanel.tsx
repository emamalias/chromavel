// The properties panel (SPEC-EDT-006): the editor's right panel, generated from the parameter
// sets the engine registers. One section per entry of `SelectionState.schemas`, one control per
// parameter of the kind its schema declares, with the value, mixed state, choices and notes the
// view model reports (FR-1, FR-2, FR-16). It has no code for a particular set or parameter
// (TR-6) and keeps no copy of a value (TR-5); every edit is an engine command (edit.ts).
// Values alone update at most every 100 ms (FR-31), and a control renders only when its own
// value changes (TR-4). Consecutive sets of one group are one section with resets, a
// hold-to-compare control and the unknown adjustments (SPEC-IMG-001 section 8, TR-16), driven by
// `ParamSchema.group`, `ParamSpec.default` and the view model alone.

import {
  type DocumentInfo,
  type EngineClient,
  EngineRequestError,
  type Label,
  type ParamSchema,
  type ParamSpec,
  type ParamValue,
  type SelectionState,
} from "@chromavel/engine-client";
import {
  Button,
  ColorField,
  IconButton,
  NumberField,
  parseHex,
  type Rgba,
  RotateCcw,
  Select,
  SelectItem,
  Slider,
  STEP_BURST_MS,
  Switch,
  Tooltip,
  TooltipTrigger,
  TriangleAlert,
  X,
} from "@chromavel/ui";
import { createContext, memo, use, useEffect, useId, useMemo, useRef, useState } from "react";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import { shortcutsFor } from "../../commands/registry";
import { formatShortcut } from "../../commands/shortcuts";
import { holdCompare, releaseCompare } from "../../editor/compare";
import { activeLocale } from "../../i18n/catalog";
import { labelMessage, type MessageId, messageOr, t } from "../../i18n/messages";
import { paramEdit, reportRejected } from "./edit";
import styles from "./Properties.module.css";
import { useThrottledSelection } from "./selection";

/** Built-in sets and parameters carry this prefix; their messages are keyed without it. */
const BUILT_IN = "chromavel.props.";

const short = (id: string) => (id.startsWith(BUILT_IN) ? id.slice(BUILT_IN.length) : id);

/** A section's heading (TR-11). */
export function sectionLabel(set: string): string {
  return messageOr(`properties.section.${short(set)}`, set);
}

/** A parameter's visible label and accessible name (TR-11). */
export function paramLabels(param: string): { label: string; name: string } {
  const label = messageOr(`properties.param.${short(param)}`, param);
  return { label, name: messageOr(`properties.param.${short(param)}.name`, label) };
}

/** A choice's label; font families and unknown choices show their value (TR-11). */
function choiceLabel(param: string, value: ParamValue): string {
  const text = String(value);
  return messageOr(`properties.choice.${short(param)}.${text}`, text);
}

const UNITS = { none: "", length: "", degrees: "°", percent: "%", stops: "" } as const;

/** Called with a parameter each time its control renders; set by the render-count tests. */
export const ControlRenderProbe = createContext<((param: string) => void) | null>(null);

/** Schemas are static for a session (`GetParamSchemas`): fetched once per client. */
const schemaCache = new WeakMap<EngineClient, Promise<Map<string, ParamSchema>>>();

function useSchemas(client: EngineClient): Map<string, ParamSchema> | null {
  const [schemas, setSchemas] = useState<Map<string, ParamSchema> | null>(null);
  useEffect(() => {
    let request = schemaCache.get(client);
    if (request === undefined) {
      request = client
        .query({ type: "GetParamSchemas" })
        .then((result) =>
          result.type === "ParamSchemas"
            ? new Map(result.schemas.map((schema) => [schema.id, schema]))
            : new Map<string, ParamSchema>(),
        );
      // A failed request is tried again by the next panel.
      request.catch(() => schemaCache.delete(client));
      schemaCache.set(client, request);
    }
    let live = true;
    request.then(
      (map) => {
        if (live) setSchemas(map);
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [client]);
  return schemas;
}

export function PropertiesPanel({ client }: { client: EngineClient }) {
  const document = useStore(client.viewModels.documentInfo, (state) => state.state);
  const selection = useThrottledSelection(client.viewModels.selection);
  const schemas = useSchemas(client);
  if (document === null || selection.ids.length === 0) {
    return <p className={styles.empty}>{t("editor.properties.empty")}</p>;
  }
  const runs = groupRuns(
    selection.schemas
      .map((id) => schemas?.get(id))
      .filter((schema): schema is ParamSchema => schema !== undefined),
  );
  const lastGrouped = runs.findLastIndex((run) => run.group !== undefined);
  const unknown = selection.unknownAdjustments;
  return (
    <div className={styles.sections}>
      {runs.map((run, index) =>
        run.group === undefined ? (
          run.schemas.map((schema) => (
            <Section
              key={schema.id}
              schema={schema}
              selection={selection}
              document={document}
              client={client}
            />
          ))
        ) : (
          <GroupSection
            key={run.schemas[0]?.id}
            group={run.group}
            schemas={run.schemas}
            unknown={index === lastGrouped ? unknown : []}
            selection={selection}
            document={document}
            client={client}
          />
        ),
      )}
      {lastGrouped === -1 && unknown.length > 0 && (
        <UnknownList ids={unknown} readOnly={document.readOnly} client={client} />
      )}
    </div>
  );
}

/** Consecutive schemas of one group, or one schema without a group. */
interface Run {
  group: string | undefined;
  schemas: ParamSchema[];
}

function groupRuns(schemas: ParamSchema[]): Run[] {
  const runs: Run[] = [];
  for (const schema of schemas) {
    const last = runs.at(-1);
    if (schema.group !== undefined && last?.group === schema.group) last.schemas.push(schema);
    else runs.push({ group: schema.group, schemas: [schema] });
  }
  return runs;
}

/** Whether a parameter shows the changed indicator: its value differs from its schema's
 * default, or is mixed (SPEC-IMG-001 section 8). */
function isChanged(spec: ParamSpec, selection: SelectionState): boolean {
  if (spec.default === undefined) return false;
  if (selection.mixed.includes(spec.id)) return true;
  const value = selection.common[spec.id];
  return typeof value === "number" && value !== spec.default;
}

interface GroupSectionProps {
  group: string;
  schemas: ParamSchema[];
  unknown: string[];
  selection: SelectionState;
  document: DocumentInfo;
  client: EngineClient;
}

/** One section for the consecutive sets of a group, with its heading's actions. */
function GroupSection({ group, schemas, unknown, selection, document, client }: GroupSectionProps) {
  const headingId = useId();
  const { ui } = useServices();
  const withDefaults = schemas.some((schema) =>
    schema.params.some((spec) => spec.default !== undefined),
  );
  const changed = schemas.some((schema) =>
    schema.params.some((spec) => isChanged(spec, selection)),
  );
  const resetAll = () => {
    client
      .dispatch({ type: "ResetAdjustments" })
      .then(() => {
        ui.getState().announce("adjustResetAll");
      })
      .catch((reason: unknown) => {
        rejected(reason);
      });
  };
  return (
    <section className={styles.section} aria-labelledby={headingId}>
      <div className={styles.heading}>
        <h3 id={headingId} className={styles.title}>
          {messageOr(`properties.group.${group}`, group)}
        </h3>
        {withDefaults && (
          <div className={styles.actions}>
            <CompareButton />
            <Button
              variant="quiet"
              isDisabled={document.readOnly}
              {...(changed ? {} : { "aria-disabled": true })}
              onPress={() => {
                if (changed) resetAll();
              }}
            >
              {t("properties.adjust.resetAll")}
            </Button>
          </div>
        )}
      </div>
      {schemas.map((schema) => (
        <SetGroup
          key={schema.id}
          schema={schema}
          selection={selection}
          document={document}
          client={client}
        />
      ))}
      {unknown.length > 0 && (
        <UnknownList ids={unknown} readOnly={document.readOnly} client={client} />
      )}
    </section>
  );
}

/** Raises the toast of a rejected command. */
function rejected(reason: unknown): void {
  if (reason instanceof EngineRequestError) reportRejected(reason.error);
}

/** One set of a group: a group of controls named by the set, with its reset. */
function SetGroup({ schema, selection, document, client }: SectionProps) {
  const nameId = useId();
  const { ui } = useServices();
  const name = sectionLabel(schema.id);
  const several = schema.params.length > 1;
  const changed = schema.params.some((spec) => isChanged(spec, selection));
  const resettable = schema.params.some((spec) => spec.default !== undefined);
  const reset = resettable ? (
    <IconButton
      label={t("properties.adjust.reset", { name })}
      icon={RotateCcw}
      isDisabled={document.readOnly}
      {...(changed ? {} : { unavailableReason: t("properties.adjust.resetUnavailable") })}
      onPress={() => {
        client
          .dispatch({ type: "ResetAdjustments", adjustment: schema.id })
          .then(() => {
            ui.getState().announce("adjustReset", { name });
          })
          .catch((reason: unknown) => {
            rejected(reason);
          });
      }}
    />
  ) : null;
  return (
    <div role="group" aria-labelledby={nameId} className={styles.set}>
      {several ? (
        <h4 id={nameId} className={styles.subtitle}>
          {name}
        </h4>
      ) : (
        <span id={nameId} hidden>
          {name}
        </span>
      )}
      {schema.params.map((spec, index) => (
        <div key={spec.id} className={styles.adjustRow}>
          <Control
            spec={spec}
            value={selection.common[spec.id]}
            mixed={selection.mixed.includes(spec.id)}
            choices={selection.choices[spec.id]}
            note={selection.notes[spec.id]}
            readOnly={document.readOnly}
            inHeading={false}
            changed={isChanged(spec, selection)}
            client={client}
          />
          {index === 0 && reset}
        </div>
      ))}
    </div>
  );
}

/** "Hold to compare": the selected images without adjustments while held (FR-22). */
function CompareButton() {
  const services = useServices();
  const pressed = useStore(services.ui, (state) => state.comparing);
  const command = services.commands.getCommand("view.showOriginal");
  const shortcut =
    command === undefined ? undefined : shortcutsFor(command, services.applePlatform)[0];
  const label = t("properties.adjust.compare");
  return (
    // A long press on a touch screen opens no context menu on it.
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions
    <span
      className={styles.compare}
      onContextMenu={(event) => {
        event.preventDefault();
      }}
    >
      <TooltipTrigger>
        <Button
          variant="quiet"
          aria-pressed={pressed}
          onPressStart={() => {
            holdCompare(services);
          }}
          onPressEnd={() => {
            releaseCompare(services);
          }}
          onBlur={() => {
            releaseCompare(services);
          }}
        >
          {label}
        </Button>
        <Tooltip>
          {shortcut === undefined
            ? label
            : t("properties.adjust.compareTooltip", {
                shortcut: formatShortcut(shortcut, services.applePlatform),
              })}
        </Tooltip>
      </TooltipTrigger>
    </span>
  );
}

interface UnknownListProps {
  ids: string[];
  readOnly: boolean;
  client: EngineClient;
}

/** The unknown adjustments of the selected images, each with its removal (FR-26). */
function UnknownList({ ids, readOnly, client }: UnknownListProps) {
  const headingId = useId();
  return (
    <div className={styles.unknown}>
      <h4 id={headingId} className={styles.subtitle}>
        {t("properties.adjust.unknown.list")}
      </h4>
      <ul aria-labelledby={headingId} className={styles.unknownList}>
        {ids.map((id) => (
          <li key={id} className={styles.unknownItem}>
            <span>{t("properties.adjust.unknown")}</span>
            <code className={styles.unknownId}>{id}</code>
            <IconButton
              label={t("properties.adjust.unknown.remove", { id })}
              icon={X}
              isDisabled={readOnly}
              onPress={() => {
                client
                  .dispatch({ type: "RemoveAdjustment", at: { id } })
                  .catch((reason: unknown) => {
                    rejected(reason);
                  });
              }}
            />
          </li>
        ))}
      </ul>
    </div>
  );
}

interface SectionProps {
  schema: ParamSchema;
  selection: SelectionState;
  document: DocumentInfo;
  client: EngineClient;
}

function Section({ schema, selection, document, client }: SectionProps) {
  const headingId = useId();
  const control = (spec: ParamSpec, inHeading = false) => (
    <Control
      key={spec.id}
      spec={spec}
      value={selection.common[spec.id]}
      mixed={selection.mixed.includes(spec.id)}
      choices={selection.choices[spec.id]}
      note={selection.notes[spec.id]}
      readOnly={document.readOnly}
      inHeading={inHeading}
      changed={false}
      client={client}
    />
  );
  const switchSpec = schema.params.find((spec) => spec.id === schema.switch);
  return (
    <section className={styles.section} aria-labelledby={headingId}>
      <div className={styles.heading}>
        <h3 id={headingId} className={styles.title}>
          {sectionLabel(schema.id)}
        </h3>
        {switchSpec !== undefined && control(switchSpec, true)}
      </div>
      <div className={styles.grid}>
        {schema.params.filter((spec) => spec !== switchSpec).map((spec) => control(spec))}
      </div>
    </section>
  );
}

interface ControlProps {
  spec: ParamSpec;
  /** The common value; `undefined` when mixed or when no node has one. */
  value: ParamValue | undefined;
  mixed: boolean;
  choices: ParamValue[] | undefined;
  note: Label | undefined;
  readOnly: boolean;
  inHeading: boolean;
  /** Whether the value differs from the schema's default or is mixed (SPEC-IMG-001). */
  changed: boolean;
  client: EngineClient;
}

function sameValue(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((item, index) => sameValue(item, b[index]));
  }
  if (typeof a === "object" && typeof b === "object" && a !== null && b !== null) {
    return JSON.stringify(a) === JSON.stringify(b);
  }
  return false;
}

/** TR-4: a control renders only when one of its own inputs changed. */
const Control = memo(ControlView, (before, after) =>
  (Object.keys(before) as (keyof ControlProps)[]).every((key) =>
    sameValue(before[key], after[key]),
  ),
);

function ControlView({
  spec,
  value,
  mixed,
  choices,
  note,
  readOnly,
  inHeading,
  changed,
  client,
}: ControlProps) {
  use(ControlRenderProbe)?.(spec.id);
  const { ui } = useServices();
  const edit = useMemo(() => paramEdit(client, spec.id), [client, spec.id]);
  const noteId = useId();
  const changedId = useId();
  const { label, name } = paramLabels(spec.id);
  const disabled = readOnly || (value === undefined && !mixed);
  const onInvalid = () => {
    ui.getState().announce("invalidValue", { name });
  };
  const noteText = note === undefined ? null : labelMessage(note);
  const { kind } = spec;
  let field;
  switch (kind.type) {
    case "number":
      field = (
        <NumberControl
          spec={spec}
          kind={kind}
          label={label}
          name={name}
          value={typeof value === "number" ? value : null}
          mixed={mixed}
          disabled={disabled}
          edit={edit}
          onInvalid={onInvalid}
          {...(changed ? { describedBy: changedId } : {})}
        />
      );
      break;
    case "toggle":
      field = (
        <Switch
          label={inHeading ? name : label}
          labelHidden={inHeading}
          isSelected={value === true}
          isIndeterminate={mixed}
          isDisabled={disabled}
          onChange={(selected) => {
            edit.commit(selected);
          }}
        />
      );
      break;
    case "color":
      field = (
        <ColorControl
          label={label}
          name={name}
          value={Array.isArray(value) ? value : null}
          alpha={kind.alpha}
          mixed={mixed}
          disabled={disabled}
          edit={edit}
          onInvalid={onInvalid}
        />
      );
      break;
    case "choice": {
      const options = choices ?? kind.choices;
      const shown =
        value !== undefined && !options.some((option) => sameValue(option, value))
          ? [...options, value]
          : options;
      field = (
        <Select
          label={label}
          aria-label={name}
          {...(noteText === null ? {} : { "aria-describedby": noteId })}
          placeholder={mixed ? t("properties.mixed") : ""}
          value={value === undefined ? null : String(value)}
          isDisabled={disabled}
          onChange={(key) => {
            const option = shown.find((candidate) => String(candidate) === key);
            if (option !== undefined && !sameValue(option, value)) edit.commit(option);
          }}
        >
          {shown.map((option) => (
            <SelectItem key={String(option)} id={String(option)}>
              {choiceLabel(spec.id, option)}
            </SelectItem>
          ))}
        </Select>
      );
      break;
    }
    default:
      // A kind this version does not know is skipped (T-13).
      return null;
  }
  if (inHeading) return field;
  return (
    <div className={spec.wide ? styles.wide : styles.cell}>
      {/* The indicator's place is kept whether it shows or not, so that the field is not
          mounted again (and does not lose focus) when the value leaves its default. */}
      {spec.default !== undefined ? (
        <div className={styles.indicated}>
          <span className={styles.changed} data-changed={changed || undefined} aria-hidden="true" />
          {field}
          {changed && (
            <span id={changedId} hidden>
              {t("properties.adjust.changed")}
            </span>
          )}
        </div>
      ) : (
        field
      )}
      {noteText !== null && (
        <p id={noteId} className={styles.note}>
          <TriangleAlert aria-hidden size="1em" />
          {noteText}
        </p>
      )}
    </div>
  );
}

type NumberKind = Extract<ParamSpec["kind"], { type: "number" }>;

interface NumberControlProps {
  spec: ParamSpec;
  kind: NumberKind;
  label: string;
  name: string;
  value: number | null;
  mixed: boolean;
  disabled: boolean;
  edit: ReturnType<typeof paramEdit>;
  onInvalid: () => void;
  /** The ID of the "Changed from default" description, while the indicator shows. */
  describedBy?: string;
}

/** The value as read by assistive technology: the sign as a word where the range has
 * negative values, the unit in words (SPEC-IMG-001 section 8). */
export function valueText(kind: NumberKind, value: number | null, mixed: boolean): string {
  if (mixed || value === null) return t("properties.mixed");
  const format = new Intl.NumberFormat(activeLocale(), {
    maximumFractionDigits: kind.precision,
  });
  const magnitude = Math.abs(value);
  const sign = kind.min >= 0 || value === 0 ? "plain" : value > 0 ? "plus" : "minus";
  const shown = sign === "plain" ? value : magnitude;
  return t(`properties.valueText.${kind.unit}.${sign}` as MessageId, {
    value: format.format(shown),
    count: shown,
  });
}

/** A number field, and the slider beside it when the schema asks for one (FR-16). The
 * "Changed from default" description is on the field, which comes first in the focus order:
 * on the slider, whose label is hidden, axe takes it for its only label (label-title-only). A drag on
 * the slider is one interaction; a run of key steps is one too, committed when the steps
 * pause or focus leaves; `Escape` cancels either; `Home` and a double-click on the thumb
 * set the default (SPEC-IMG-001 section 8). */
function NumberControl({
  spec,
  kind,
  label,
  name,
  value,
  mixed,
  disabled,
  edit,
  onInvalid,
  describedBy,
}: NumberControlProps) {
  const [sliding, setSliding] = useState<number | null>(null);
  // Whether a slider interaction is open, and the timer that commits a run of key steps.
  const open = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const stopTimer = () => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  };
  const finish = (cancelled: boolean) => {
    stopTimer();
    if (!open.current) return;
    open.current = false;
    setSliding(null);
    edit.end(cancelled);
  };
  useEffect(
    () => () => {
      finish(false);
    },
    // Commits an open run when the control goes away.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );
  const field = (
    <NumberField
      label={label}
      accessibleName={name}
      value={sliding ?? value}
      minValue={kind.min}
      maxValue={kind.max}
      step={kind.step}
      precision={kind.precision}
      unit={UNITS[kind.unit]}
      isMixed={mixed && sliding === null}
      mixedLabel={t("properties.mixed")}
      isDisabled={disabled}
      scrub
      invalidMessage={t("properties.invalid.number")}
      onInvalid={onInvalid}
      onChange={edit.commit}
      onEditStart={edit.begin}
      onEditChange={edit.change}
      onEditEnd={edit.end}
      {...(describedBy === undefined ? {} : { describedBy })}
    />
  );
  if (!kind.slider) return field;
  const reset = typeof spec.default === "number" ? spec.default : undefined;
  return (
    <div className={styles.withSlider}>
      {field}
      {/* Focus leaving the slider commits a run of key steps. */}
      {/* eslint-disable-next-line jsx-a11y/no-static-element-interactions */}
      <div
        className={styles.sliderCell}
        onBlur={() => {
          finish(false);
        }}
      >
        <Slider
          label={name}
          labelHidden
          value={sliding ?? value ?? reset ?? kind.min}
          minValue={kind.min}
          maxValue={kind.max}
          step={kind.step}
          isDisabled={disabled}
          valueText={valueText(kind, sliding ?? value, mixed && sliding === null)}
          {...(reset === undefined
            ? {}
            : {
                resetValue: reset,
                onReset: () => {
                  finish(false);
                  if (mixed || value !== reset) edit.commit(reset);
                },
              })}
          onChange={(next) => {
            if (!open.current) {
              open.current = true;
              edit.begin();
            }
            setSliding(next);
            edit.change(next);
          }}
          onChangeEnd={(_, source) => {
            if (source === "pointer") {
              finish(false);
              return;
            }
            stopTimer();
            timer.current = setTimeout(() => {
              finish(false);
            }, STEP_BURST_MS);
          }}
          onCancel={() => {
            finish(true);
          }}
        />
      </div>
    </div>
  );
}

interface ColorControlProps {
  label: string;
  name: string;
  value: Rgba | null;
  alpha: boolean;
  mixed: boolean;
  disabled: boolean;
  edit: ReturnType<typeof paramEdit>;
  onInvalid: () => void;
}

/** `#rrggbbaa`, as the recent colors are stored. */
function storedHex(color: Rgba): string {
  return `#${color
    .map((component) =>
      Math.round(Math.min(1, Math.max(0, component)) * 255)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
}

/** A color field whose committed colors join the recent colors (FR-26). */
function ColorControl({
  label,
  name,
  value,
  alpha,
  mixed,
  disabled,
  edit,
  onInvalid,
}: ColorControlProps) {
  const { preferences } = useServices();
  const stored = useStore(preferences, (state) => state.recentColors);
  const recent = useMemo(
    () =>
      stored
        .map((hex) => parseHex(hex))
        .filter((color): color is Rgba => color !== null && (alpha || color[3] === 1)),
    [stored, alpha],
  );
  const last = useRef<Rgba | null>(null);
  const remember = (color: Rgba) => {
    preferences.getState().addRecentColor(storedHex(color));
  };
  return (
    <ColorField
      label={label}
      accessibleName={name}
      swatchName={(hex) =>
        t("properties.color.swatch", { name, hex: hex ?? t("properties.mixed") })
      }
      labels={{
        hex: t("properties.color.hex", { name }),
        area: t("properties.color.area"),
        hue: t("properties.color.hue"),
        alpha: t("properties.color.alpha"),
        recent: t("properties.color.recent"),
      }}
      value={value}
      allowAlpha={alpha}
      isDisabled={disabled}
      isMixed={mixed}
      mixedLabel={t("properties.mixed")}
      invalidMessage={t("properties.invalid.color")}
      onInvalid={onInvalid}
      onChange={(color) => {
        edit.commit([...color]);
        remember(color);
      }}
      onEditStart={() => {
        last.current = null;
        edit.begin();
      }}
      onEditChange={(color) => {
        last.current = color;
        edit.change([...color]);
      }}
      onEditEnd={(cancelled) => {
        edit.end(cancelled);
        if (!cancelled && last.current !== null) remember(last.current);
        last.current = null;
      }}
      recentColors={recent}
    />
  );
}
