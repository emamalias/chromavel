// SPEC-EDT-006 T-10: evaluateExpression, and the hex codes of color fields (FR-20, FR-23).
import { expect, test } from "vitest";

import { formatHex, parseHex, sameColor } from "./color";
import { clamp, evaluateExpression, roundTo } from "./expression";

test("t10 numbers, the four operators with precedence, parentheses and leading signs", () => {
  expect(evaluateExpression("42", "en")).toBe(42);
  expect(evaluateExpression(" 120 + 16 ", "en")).toBe(136);
  expect(evaluateExpression("2+3*4", "en")).toBe(14);
  expect(evaluateExpression("(2+3)*4", "en")).toBe(20);
  expect(evaluateExpression("10-4-3", "en")).toBe(3);
  expect(evaluateExpression("100/4/5", "en")).toBe(5);
  expect(evaluateExpression("-5", "en")).toBe(-5);
  expect(evaluateExpression("+5", "en")).toBe(5);
  expect(evaluateExpression("-(2+3)", "en")).toBe(-5);
  expect(evaluateExpression("3*-2", "en")).toBe(-6);
  expect(evaluateExpression(".5", "en")).toBe(0.5);
});

test("t10 both decimal separators and a trailing unit", () => {
  expect(evaluateExpression("1.5", "en")).toBe(1.5);
  expect(evaluateExpression("1,5", "de")).toBe(1.5);
  expect(evaluateExpression("1.5", "de")).toBe(1.5);
  expect(evaluateExpression("1,5*2", "fr")).toBe(3);
  expect(evaluateExpression("45°", "en", "°")).toBe(45);
  expect(evaluateExpression("40 %", "en", "%")).toBe(40);
  expect(evaluateExpression("30+15°", "en", "°")).toBe(45);
});

test("t10 null for letters, an empty text, unbalanced parentheses and a division by zero", () => {
  for (const text of [
    "",
    "   ",
    "abc",
    "2+x",
    "Math.PI",
    "(2+3",
    "2+3)",
    "10/0",
    "0/0",
    "2++",
    "*2",
    "1e3",
    "1..2",
  ]) {
    expect(evaluateExpression(text, "en"), text).toBeNull();
  }
  expect(evaluateExpression("45°", "en")).toBeNull();
  // Deep nesting is refused instead of overflowing the stack.
  expect(evaluateExpression(`${"(".repeat(200)}1${")".repeat(200)}`, "en")).toBeNull();
});

test("t10 rounding and clamping", () => {
  expect(roundTo(1.236, 2)).toBe(1.24);
  expect(Object.is(roundTo(-0.0001, 2), 0)).toBe(true);
  expect(clamp(0, 1, 10)).toBe(1);
  expect(clamp(12, 1, 10)).toBe(10);
});

test("t12 hex codes of 3, 4, 6 and 8 digits, with and without #", () => {
  expect(parseHex("#fff")).toEqual([1, 1, 1, 1]);
  expect(parseHex("f008")).toEqual([1, 0, 0, 0x88 / 255]);
  expect(parseHex("#D9D9D9")).toEqual([0xd9 / 255, 0xd9 / 255, 0xd9 / 255, 1]);
  expect(parseHex("00000080")).toEqual([0, 0, 0, 0x80 / 255]);
  for (const text of ["", "#", "#ff", "#fffff", "#ggg", "red", "#1234567"]) {
    expect(parseHex(text), text).toBeNull();
  }
  expect(formatHex([0xd9 / 255, 0xd9 / 255, 0xd9 / 255, 1])).toBe("#D9D9D9");
  expect(formatHex([1, 0, 0, 0.5])).toBe("#FF000080");
  expect(sameColor([0.5, 0.5, 0.5, 1], [0.501, 0.5, 0.5, 1])).toBe(true);
  expect(sameColor([0.5, 0.5, 0.5, 1], [0.51, 0.5, 0.5, 1])).toBe(false);
});
