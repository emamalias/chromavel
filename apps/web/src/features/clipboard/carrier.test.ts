// SPEC-EDT-008 T-14: the carrier round-trips bytes of every value and size, escapes the
// text, and finds the attribute in HTML as browsers return it, without a DOM parser (this
// test runs without a document).
// @vitest-environment node
import { expect, test } from "vitest";

import {
  ATTRIBUTE,
  decodeBase64Url,
  encodeBase64Url,
  fromCarrier,
  MAX_ATTRIBUTE_LENGTH,
  toCarrier,
} from "./carrier";

function pattern(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  for (let index = 0; index < length; index++) bytes[index] = (index * 7 + (index >> 8)) & 0xff;
  return bytes;
}

test("bytes round-trip for sizes from 0 to 1 MiB and every byte value", () => {
  for (const length of [0, 1, 2, 3, 4, 5, 255, 256, 257, 1000, 65_537, 1024 * 1024]) {
    const bytes = pattern(length);
    expect(fromCarrier(toCarrier(bytes, "x"))).toEqual(bytes);
  }
  const every = Uint8Array.from({ length: 256 }, (_, index) => index);
  expect(fromCarrier(toCarrier(every, ""))).toEqual(every);
  expect(encodeBase64Url(new Uint8Array([251, 255]))).toBe("-_8");
  expect(encodeBase64Url(new TextEncoder().encode("hello"))).toBe("aGVsbG8");
});

test("the text is escaped and other applications see it", () => {
  const html = toCarrier(new Uint8Array([1]), `<b>"Tom" & 'Jerry'</b>`);
  expect(html).toBe(
    `<meta charset="utf-8"><span ${ATTRIBUTE}="AQ">&lt;b&gt;&quot;Tom&quot; &amp; &#39;Jerry&#39;&lt;/b&gt;</span>`,
  );
});

test("the attribute is found in HTML as browsers return it", () => {
  const bytes = pattern(40);
  const value = encodeBase64Url(bytes);
  const forms = [
    `<html><body><!--StartFragment--><meta charset="utf-8"><span ${ATTRIBUTE}="${value}">A</span><!--EndFragment--></body></html>`,
    `<span style="color: red" ${ATTRIBUTE}="${value}" class="x">A</span>`,
    `<span ${ATTRIBUTE}='${value}'>A</span>`,
    `<span ${ATTRIBUTE} = "${value}">A</span>`,
    `<span ${ATTRIBUTE}-other="x" ${ATTRIBUTE}="${value}">A</span>`,
  ];
  for (const html of forms) expect(fromCarrier(html)).toEqual(bytes);
});

test("HTML without a valid attribute gives null", () => {
  for (const html of [
    "",
    "<p>Hello</p>",
    `<span ${ATTRIBUTE}>A</span>`,
    `<span ${ATTRIBUTE}="ab+c">A</span>`,
    `<span ${ATTRIBUTE}="a">A</span>`,
    `<span ${ATTRIBUTE}="AR">A</span>`,
    `<span ${ATTRIBUTE}="AQ`,
  ]) {
    expect(fromCarrier(html)).toBeNull();
  }
  expect(decodeBase64Url("AB=")).toBeNull();
});

test("a value over the limit is not decoded", () => {
  const over = "A".repeat(MAX_ATTRIBUTE_LENGTH + 4);
  expect(fromCarrier(`<span ${ATTRIBUTE}="${over}">A</span>`)).toBeNull();
});

test("the module uses no DOM parser", () => {
  expect(typeof document).toBe("undefined");
});
