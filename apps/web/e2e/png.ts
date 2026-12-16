// A minimal PNG encoder for the browser tests' read-back images, so that `chromavel
// compare` can compare them with the golden references. Rendered pixels are
// premultiplied; PNG stores straight alpha, as `chromavel render` writes it.
import { crc32, deflateSync } from "node:zlib";

function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

/** Straight alpha from premultiplied, rounded to nearest; transparent pixels become 0. */
function unpremultiply(rgba: readonly number[]): Uint8Array {
  const out = new Uint8Array(rgba.length);
  for (let index = 0; index < rgba.length; index += 4) {
    const alpha = rgba[index + 3] ?? 0;
    for (let channel = 0; channel < 3; channel++) {
      const value = rgba[index + channel] ?? 0;
      out[index + channel] =
        alpha === 0 ? 0 : Math.min(255, Math.floor((value * 255 + Math.floor(alpha / 2)) / alpha));
    }
    out[index + 3] = alpha;
  }
  return out;
}

/** An 8-bit RGBA PNG of premultiplied pixels, rows top to bottom. */
export function encodePng(width: number, height: number, premultiplied: readonly number[]): Buffer {
  const straight = unpremultiply(premultiplied);
  const rows = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) {
    // Filter type 0 (none) at the start of each row.
    rows.set(straight.subarray(y * width * 4, (y + 1) * width * 4), y * (width * 4 + 1) + 1);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
