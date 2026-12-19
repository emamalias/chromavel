// SPEC-EXP-001 T-14: a fixed picture with transparency, and the SHA-256 of its
// files from the export encoders. Included by the encoder tests natively
// (`src/encode/tests.rs`) and by `chromavel-wasm`'s tests in WebAssembly, so
// that both builds are held to the same bytes. The including file names the
// crate as `imaging`.

/// The SHA-256 of [`determinism_files`]: PNG fast, balanced and small, then
/// JPEG at qualities 50 and 95.
const DETERMINISM_HASHES: [&str; 5] = [
    "dfdc8e24a1eb0283d3a0f8212c91d7bf8eeb18a0698e11bda8bc585f0aad7d9b",
    "fed3e4ff6b19bced45d3b695bc53e894be54acc0a1acdd4cc9f6df12b502e8d1",
    "091187829116c73d14ca542825ff8252d41ffe940a2b7eba92cb0deb45ce16e5",
    "78ce806b8df4e1abc48d3c38a01de623d9887b987f1acfe0728cffc5ff9974bf",
    "33f4f3c584d3d316b9f7937f15889ffa20b7d4c9c4d99bade21ce44692d058d7",
];

/// A premultiplied 40 × 30 picture whose alpha takes many values.
fn determinism_picture() -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..30_u32 {
        for x in 0..40_u32 {
            let a = (x * 7 + y * 13) % 256;
            for straight in [(x * 5) % 256, (y * 9) % 256, (x + y) % 256] {
                pixels.push(u8::try_from((straight * a + 127) / 255).unwrap_or(u8::MAX));
            }
            pixels.push(u8::try_from(a).unwrap_or(u8::MAX));
        }
    }
    pixels
}

/// The picture's files, in the order of [`DETERMINISM_HASHES`].
fn determinism_files() -> Vec<Vec<u8>> {
    let mut files = Vec::new();
    for compression in [
        imaging::PngCompression::Fast,
        imaging::PngCompression::Balanced,
        imaging::PngCompression::Small,
    ] {
        let options = imaging::PngOptions {
            compression,
            keep_alpha: false,
        };
        files.push(imaging::encode_png_image(40, 30, determinism_picture(), &options).unwrap());
    }
    for quality in [50, 95] {
        let options = imaging::JpegOptions {
            quality,
            background: [255; 3],
        };
        files.push(imaging::encode_jpeg_image(40, 30, determinism_picture(), &options).unwrap());
    }
    files
}

/// The SHA-256 of each file, as lowercase hexadecimal.
fn determinism_hashes() -> Vec<String> {
    determinism_files()
        .iter()
        .map(|file| imaging::hash(file).to_string())
        .collect()
}
