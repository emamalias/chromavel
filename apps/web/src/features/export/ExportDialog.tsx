// The export dialog (SPEC-EXP-001 FR-28 – FR-31, section 8): the format, the scale's presets
// and custom field, the chosen exporter's options generated from its schema, the summary
// from `EstimateExport` and the validity message; then, while the export runs, its
// progress with "Cancel export" and "Close"; and a failure's message. Adding an exporter or
// an option changes the dialog without a change here, beyond catalog messages.

import type {
  DocumentInfo,
  EngineClient,
  ExporterInfo,
  ExportRequest,
  ParamSpec,
  ParamValue,
  QueryResult,
} from "@chromavel/engine-client";
import {
  Button,
  ColorField,
  Dialog,
  DialogActions,
  Modal,
  NumberField,
  ProgressBar,
  Select,
  SelectItem,
  Slider,
  Switch,
  ToggleButton,
  ToggleButtonGroup,
} from "@chromavel/ui";
import {
  type KeyboardEvent,
  type SyntheticEvent,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import { activeLocale } from "../../i18n/catalog";
import { errorMessage, messageOr, t } from "../../i18n/messages";
import type { ExportPhase } from "../../stores/ui";
import { formatBytes } from "../projects/HomeNotes";
import { type ExportPickers, exportPickers, formatName, runExport } from "./deliver";
import styles from "./Export.module.css";
import {
  type ExportSettings,
  MAX_SCALE,
  MIN_SCALE,
  restoreSettings,
  SCALE_PRESETS,
  SCALE_STEP,
  validScale,
} from "./settings";

type Estimate = Extract<QueryResult, { type: "ExportEstimate" }>;

/** The selects always have a value once the exporters are known. */
const NO_PLACEHOLDER = "";

/** The summary's status region changes at most this often (section 8). */
export const SUMMARY_INTERVAL_MS = 1000;

export interface ExportDialogProps {
  /** The save picker; the browser's by default (tests give their own). */
  pickers?: ExportPickers;
  /** How often the summary may change; tests shorten it. */
  summaryInterval?: number;
}

/** The dialog while `exportOpen` holds in the ui store. */
export function ExportDialog(props: ExportDialogProps) {
  const { ui, client } = useServices();
  const open = useStore(ui, (state) => state.exportOpen);
  if (!open || client === null) return null;
  return <ExportDialogBody client={client} {...props} />;
}

/** The label of an option, keyed by its parameter ID (TR-13). */
function optionLabel(id: string): string {
  return messageOr(`export.param.${id}`, id.slice(id.lastIndexOf(".") + 1));
}

function choiceLabel(id: string, value: ParamValue): string {
  return messageOr(`export.choice.${id}.${String(value)}`, String(value));
}

function number(value: number): string {
  return new Intl.NumberFormat(activeLocale()).format(value);
}

function scaleText(scale: number): string {
  return t("export.scaleValue", { scale: number(scale) });
}

/** The summary of FR-28: "1,920 × 1,080 px · about 2.1 MB". */
function summaryText(estimate: Estimate | null): string {
  if (estimate?.size == null) return "";
  const [width, height] = estimate.size;
  const size = { width: number(width), height: number(height) };
  return estimate.bytes === null
    ? t("export.size", size)
    : t("export.summary", { ...size, bytes: formatBytes(estimate.bytes) });
}

/** `value`, changed at most once per `interval`: its last value is shown at the end. */
function useThrottled(value: string, interval: number): string {
  const [shown, setShown] = useState(value);
  const last = useRef(0);
  useEffect(() => {
    const wait = Math.max(0, last.current + interval - Date.now());
    const timer = setTimeout(() => {
      last.current = Date.now();
      setShown(value);
    }, wait);
    return () => {
      clearTimeout(timer);
    };
  }, [value, interval]);
  return shown;
}

/** The message of FR-29 for an estimate, or `null` while the request is valid. */
function validity(estimate: Estimate | null): string | null {
  const error = estimate?.error;
  if (error === undefined) return null;
  if (error.code === "export.too_large" && estimate?.max_scale === null) {
    return t("export.tooLargeAnyScale");
  }
  return errorMessage(error);
}

/** The request for the document's first artboard (FR-1), or `null` without one. */
function exportRequest(
  info: DocumentInfo | null,
  exporter: ExporterInfo | undefined,
  scale: number,
  options: Record<string, ParamValue> | undefined,
): ExportRequest | null {
  const artboard = info?.artboards[0];
  if (artboard === undefined || exporter === undefined) return null;
  return {
    target: { type: "Artboard", id: artboard.id },
    scale,
    format: exporter.id,
    ...(options !== undefined && { options }),
  };
}

function ExportDialogBody({
  client,
  pickers,
  summaryInterval = SUMMARY_INTERVAL_MS,
}: ExportDialogProps & { client: EngineClient }) {
  const { ui, preferences } = useServices();
  const exporting = useStore(ui, (state) => state.exporting);
  const info = useStore(client.viewModels.documentInfo, (model) => model.state);
  const [exporters, setExporters] = useState<ExporterInfo[] | null>(null);
  const [settings, setSettings] = useState<ExportSettings | null>(null);
  const [scaleInvalid, setScaleInvalid] = useState(false);
  const [estimate, setEstimate] = useState<Estimate | null>(null);
  const invalidId = useId();

  useEffect(() => {
    let live = true;
    client.listExporters().then(
      (list) => {
        if (!live) return;
        setExporters(list);
        setSettings(restoreSettings(list, preferences.getState().export));
      },
      () => {
        if (live) setExporters([]);
      },
    );
    return () => {
      live = false;
    };
  }, [client, preferences]);

  const exporter = exporters?.find((candidate) => candidate.id === settings?.format);
  const scale = settings?.scale ?? 1;
  const options = exporter === undefined ? undefined : settings?.options[exporter.id];
  const request = useMemo(
    () => exportRequest(info, exporter, scale, options),
    [info, exporter, scale, options],
  );

  // Every change asks for a new estimate (FR-28); an answer that is no longer current is dropped.
  useEffect(() => {
    if (request === null) return;
    let live = true;
    client.estimateExport(request).then(
      (result) => {
        if (live) setEstimate(result);
      },
      () => {
        if (live) setEstimate(null);
      },
    );
    return () => {
      live = false;
    };
  }, [client, request]);

  const summary = useThrottled(request === null ? "" : summaryText(estimate), summaryInterval);
  const running = exporting.phase === "running";
  const invalid = scaleInvalid ? t("export.invalidScale") : validity(estimate);
  const disabled = running || request === null || settings === null || invalid !== null;
  const missing = info !== null && (info.missingAssets.length > 0 || info.missingFonts.length > 0);

  const close = () => {
    if (ui.getState().exporting.phase === "failed")
      ui.getState().setExporting({ phase: "settings" });
    ui.getState().setExportOpen(false);
  };

  const submit = (event?: SyntheticEvent) => {
    event?.preventDefault();
    if (disabled || exporter === undefined) return;
    void runExport(
      { client, ui, preferences, pickers: pickers ?? exportPickers() },
      { request, exporter, designName: info?.name ?? "", settings },
    );
  };

  // `Enter` in a field exports (section 8). The fields commit their text on `Enter` and keep
  // the key, so the form is submitted after the render that holds the committed value.
  const form = useRef<HTMLFormElement>(null);
  const [submitTick, setSubmitTick] = useState(0);
  useEffect(() => {
    if (submitTick > 0) form.current?.requestSubmit();
  }, [submitTick]);
  const submitOnEnter = (event: KeyboardEvent<HTMLFormElement>) => {
    const target = event.target;
    if (
      event.key === "Enter" &&
      target instanceof HTMLInputElement &&
      target.type !== "checkbox" &&
      // Not from a popover of a field, which React bubbles to the form through its portal.
      event.currentTarget.contains(target)
    ) {
      setSubmitTick((tick) => tick + 1);
    }
  };

  const update = (change: (current: ExportSettings) => ExportSettings) => {
    setSettings((current) => (current === null ? current : change(current)));
  };
  const setScale = (next: number) => {
    setScaleInvalid(false);
    update((current) => ({ ...current, scale: next }));
  };
  const setOption = (id: string, value: ParamValue) => {
    if (exporter === undefined) return;
    update((current) => ({
      ...current,
      options: {
        ...current.options,
        [exporter.id]: { ...current.options[exporter.id], [id]: value },
      },
    }));
  };
  const preset = SCALE_PRESETS.find((candidate) => candidate === scale);

  return (
    <Modal
      isOpen
      onOpenChange={(isOpen) => {
        // `Escape` and "Close" hide the dialog; a running export goes on (section 8).
        if (!isOpen) close();
      }}
    >
      <Dialog title={t("export.title")}>
        {/* eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- `Enter` from its fields */}
        <form
          ref={form}
          onSubmit={submit}
          onKeyDown={submitOnEnter}
          className={styles.form}
          data-testid="export-dialog"
        >
          <Select
            label={t("export.format")}
            placeholder={NO_PLACEHOLDER}
            // The user asked to export: focus starts on the format (section 8). The select is
            // disabled until the exporters are known and while running, so it mounts again
            // when the settings can be changed, to take focus back from "Cancel export".
            key={exporters === null || running ? "disabled" : "enabled"}
            // eslint-disable-next-line jsx-a11y/no-autofocus
            autoFocus
            value={settings?.format ?? null}
            isDisabled={running || exporters === null}
            onChange={(key) => {
              if (typeof key === "string") update((current) => ({ ...current, format: key }));
            }}
          >
            {(exporters ?? []).map((candidate) => (
              <SelectItem key={candidate.id} id={candidate.id}>
                {formatName(candidate)}
              </SelectItem>
            ))}
          </Select>
          <div className={styles.scale}>
            <ToggleButtonGroup
              label={t("export.scale")}
              selectedKey={preset === undefined ? null : String(preset)}
              isDisabled={running}
              onChange={(key) => {
                setScale(Number(key));
              }}
            >
              {SCALE_PRESETS.map((value) => (
                <ToggleButton key={value} id={String(value)} label={scaleText(value)} />
              ))}
            </ToggleButtonGroup>
            <NumberField
              label={t("export.customScale")}
              value={scaleInvalid ? null : scale}
              minValue={MIN_SCALE}
              maxValue={MAX_SCALE}
              step={SCALE_STEP}
              precision={2}
              unit="×"
              isDisabled={running}
              isInvalid={scaleInvalid}
              onInvalid={() => {
                setScaleInvalid(true);
              }}
              onChange={(next) => {
                if (validScale(next)) setScale(next);
                else setScaleInvalid(true);
              }}
            />
          </div>
          {exporter !== undefined && options !== undefined && exporter.schema.params.length > 0 && (
            <div className={styles.options}>
              {exporter.schema.params.map((spec) => (
                <OptionControl
                  key={spec.id}
                  spec={spec}
                  value={options[spec.id]}
                  disabled={running}
                  onChange={(value) => {
                    setOption(spec.id, value);
                  }}
                />
              ))}
            </div>
          )}
          <p role="status" className={styles.summary} data-testid="export-summary">
            {summary}
          </p>
          {invalid !== null && (
            <p id={invalidId} className={styles.error} data-testid="export-invalid">
              {invalid}
            </p>
          )}
          {missing && <p className={styles.note}>{t("export.missingNote")}</p>}
          <RunningState exporting={exporting} />
          <p role="status" className={styles.visuallyHidden}>
            {running
              ? t("export.started")
              : exporting.phase === "settings" && exporting.cancelled === true
                ? t("export.cancelled")
                : ""}
          </p>
          <DialogActions>
            {running ? (
              <>
                <Button
                  // Keys keep React from reusing the settings' buttons, so this one mounts and
                  // takes focus: the fields are disabled while running, and focus stays in the
                  // dialog, where `Escape` closes it (section 8).
                  key="cancelExport"
                  onPress={exporting.cancel}
                  // eslint-disable-next-line jsx-a11y/no-autofocus
                  autoFocus
                >
                  {t("export.cancelExport")}
                </Button>
                <Button key="close" onPress={close}>
                  {t("export.close")}
                </Button>
              </>
            ) : (
              <>
                <Button key="cancel" onPress={close}>
                  {t("home.cancel")}
                </Button>
                <Button
                  key="export"
                  variant="primary"
                  type="submit"
                  isDisabled={disabled}
                  {...(invalid !== null && { "aria-describedby": invalidId })}
                >
                  {t("export.submit")}
                </Button>
              </>
            )}
          </DialogActions>
        </form>
      </Dialog>
    </Modal>
  );
}

/** The progress of a running export, or a failure's alert (section 8). */
function RunningState({ exporting }: { exporting: ExportPhase }) {
  if (exporting.phase === "failed") {
    return (
      <div role="alert" className={styles.failure}>
        <p>{exporting.message}</p>
        {exporting.download !== null && (
          <Button onPress={exporting.download}>{t("export.downloadInstead")}</Button>
        )}
      </div>
    );
  }
  if (exporting.phase !== "running") return null;
  const stage = t(`export.stage.${exporting.stage}`);
  const percent = new Intl.NumberFormat(activeLocale(), { style: "percent" }).format(
    exporting.fraction,
  );
  return (
    <ProgressBar
      label={t("export.progress")}
      valueText={t("export.progressValue", { stage, percent })}
      value={exporting.fraction * 100}
      isIndeterminate={exporting.stage !== "render"}
    />
  );
}

interface OptionControlProps {
  spec: ParamSpec;
  value: ParamValue | undefined;
  disabled: boolean;
  onChange: (value: ParamValue) => void;
}

/** The control of one option, by its kind (FR-28); a kind this version does not know is skipped. */
function OptionControl({ spec, value, disabled, onChange }: OptionControlProps) {
  const label = optionLabel(spec.id);
  const { kind } = spec;
  switch (kind.type) {
    case "number": {
      const field = (
        <NumberField
          label={label}
          value={typeof value === "number" ? value : null}
          minValue={kind.min}
          maxValue={kind.max}
          step={kind.step}
          precision={kind.precision}
          isDisabled={disabled}
          onChange={onChange}
        />
      );
      if (!kind.slider) return field;
      return (
        <div className={styles.withSlider}>
          {field}
          <Slider
            label={label}
            labelHidden
            value={typeof value === "number" ? value : kind.min}
            minValue={kind.min}
            maxValue={kind.max}
            step={kind.step}
            isDisabled={disabled}
            onChange={onChange}
          />
        </div>
      );
    }
    case "toggle":
      return (
        <Switch
          label={label}
          isSelected={value === true}
          isDisabled={disabled}
          onChange={onChange}
        />
      );
    case "color":
      return (
        <ColorField
          label={label}
          swatchName={(hex) => t("properties.color.swatch", { name: label, hex: hex ?? "" })}
          labels={{
            hex: t("properties.color.hex", { name: label }),
            area: t("properties.color.area"),
            hue: t("properties.color.hue"),
            alpha: t("properties.color.alpha"),
            recent: t("properties.color.recent"),
          }}
          value={Array.isArray(value) ? value : null}
          allowAlpha={kind.alpha}
          isDisabled={disabled}
          invalidMessage={t("properties.invalid.color")}
          onChange={(color) => {
            onChange([...color]);
          }}
        />
      );
    case "choice":
      return (
        <Select
          label={label}
          placeholder={NO_PLACEHOLDER}
          value={value === undefined ? null : String(value)}
          isDisabled={disabled}
          onChange={(key) => {
            const option = kind.choices.find((candidate) => String(candidate) === key);
            if (option !== undefined) onChange(option);
          }}
        >
          {kind.choices.map((option) => (
            <SelectItem key={String(option)} id={String(option)}>
              {choiceLabel(spec.id, option)}
            </SelectItem>
          ))}
        </Select>
      );
    default:
      return null;
  }
}
