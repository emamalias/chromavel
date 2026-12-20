// The properties panel (SPEC-EDT-006): the editor's right panel, generated from the parameter
// sets the engine registers. One section per entry of `SelectionState.schemas`, one control per
// parameter of the kind its schema declares, with the value, mixed state, choices and notes the
// view model reports (FR-1, FR-2, FR-16). It has no code for a particular set or parameter
// (TR-6) and keeps no copy of a value (TR-5); every edit is an engine command (edit.ts).
// Values alone update at most every 100 ms (FR-31), and a control renders only when its own
// value changes (TR-4).

import type {
  DocumentInfo,
  EngineClient,
  Label,
  ParamSchema,
  ParamSpec,
  ParamValue,
  SelectionState,
} from "@chromavel/engine-client";
import {
  ColorField,
  NumberField,
  parseHex,
  type Rgba,
  Select,
  SelectItem,
  Slider,
  Switch,
  TriangleAlert,
} from "@chromavel/ui";
import { createContext, memo, use, useEffect, useId, useMemo, useRef, useState } from "react";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import { labelMessage, messageOr, t } from "../../i18n/messages";
import { paramEdit } from "./edit";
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
  return (
    <div className={styles.sections}>
      {selection.schemas.map((id) => {
        const schema = schemas?.get(id);
        return schema === undefined ? null : (
          <Section
            key={id}
            schema={schema}
            selection={selection}
            document={document}
            client={client}
          />
        );
      })}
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
  client,
}: ControlProps) {
  use(ControlRenderProbe)?.(spec.id);
  const { ui } = useServices();
  const edit = useMemo(() => paramEdit(client, spec.id), [client, spec.id]);
  const noteId = useId();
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
      {field}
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
}

/** A number field, and the slider beside it when the schema asks for one (FR-16). */
function NumberControl({
  kind,
  label,
  name,
  value,
  mixed,
  disabled,
  edit,
  onInvalid,
}: NumberControlProps) {
  const [sliding, setSliding] = useState<number | null>(null);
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
    />
  );
  if (!kind.slider) return field;
  return (
    <div className={styles.withSlider}>
      {field}
      <Slider
        label={name}
        labelHidden
        value={sliding ?? value ?? kind.min}
        minValue={kind.min}
        maxValue={kind.max}
        step={kind.step}
        isDisabled={disabled}
        onChange={(next) => {
          if (sliding === null) edit.begin();
          setSliding(next);
          edit.change(next);
        }}
        onChangeEnd={() => {
          setSliding(null);
          edit.end(false);
        }}
      />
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
