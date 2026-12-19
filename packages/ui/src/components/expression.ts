// Arithmetic in number fields (SPEC-EDT-006 FR-20): numbers, `+`, `-`, `*`, `/`, parentheses
// and leading signs, with the locale's decimal separator or a period, optionally followed by
// a unit. Nothing else is evaluated: no names, no functions. This is input handling, not
// property logic (TR-6).

/** The decimal separator of `locale`. */
function decimalSeparator(locale: string): string {
  return (
    new Intl.NumberFormat(locale).formatToParts(1.5).find((part) => part.type === "decimal")
      ?.value ?? "."
  );
}

/**
 * The value of `text` as an expression, or `null` when it is not one or its result is not
 * finite. `unit` (such as `°` or `%`) may follow the expression.
 */
export function evaluateExpression(text: string, locale: string, unit = ""): number | null {
  let source = text.trim();
  if (unit !== "" && source.endsWith(unit)) {
    source = source.slice(0, -unit.length).trim();
  }
  const separator = decimalSeparator(locale);
  if (separator !== ".") {
    source = source.split(separator).join(".");
  }
  // Spaces, including the narrow no-break space some locales format numbers with.
  source = source.replace(/[\s\u00a0\u202f]+/g, "");
  if (source === "" || !/^[0-9.+\-*/()]+$/.test(source)) {
    return null;
  }
  let position = 0;
  const peek = () => source[position];

  const number = (): number | null => {
    const match = /^(\d+\.?\d*|\.\d+)/.exec(source.slice(position));
    if (match === null) {
      return null;
    }
    position += match[0].length;
    return Number(match[0]);
  };

  const factor = (depth: number): number | null => {
    if (depth > 64) {
      return null;
    }
    const next = peek();
    if (next === "+" || next === "-") {
      position += 1;
      const value = factor(depth + 1);
      return value === null ? null : next === "-" ? -value : value;
    }
    if (next === "(") {
      position += 1;
      const value = expression(depth + 1);
      if (value === null || peek() !== ")") {
        return null;
      }
      position += 1;
      return value;
    }
    return number();
  };

  const term = (depth: number): number | null => {
    let value = factor(depth);
    while (value !== null && (peek() === "*" || peek() === "/")) {
      const operator = peek();
      position += 1;
      const right = factor(depth);
      if (right === null) {
        return null;
      }
      value = operator === "*" ? value * right : value / right;
    }
    return value;
  };

  const expression = (depth: number): number | null => {
    let value = term(depth);
    while (value !== null && (peek() === "+" || peek() === "-")) {
      const operator = peek();
      position += 1;
      const right = term(depth);
      if (right === null) {
        return null;
      }
      value = operator === "+" ? value + right : value - right;
    }
    return value;
  };

  const result = expression(0);
  if (result === null || position !== source.length || !Number.isFinite(result)) {
    return null;
  }
  return result;
}

/** `value` rounded to `precision` decimals, without a negative zero. */
export function roundTo(value: number, precision: number): number {
  const scale = 10 ** precision;
  const rounded = Math.round(value * scale) / scale;
  return rounded === 0 ? 0 : rounded;
}

/** `value` within `min` and `max`. */
export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}
