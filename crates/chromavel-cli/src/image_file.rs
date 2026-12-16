//! Reading and writing images as PNG files.
//!
//! Rendered images are premultiplied ([`Image`]); PNG stores straight alpha, so
//! writing un-premultiplies and reading premultiplies. Opaque pixels, which is every
//! pixel of the spike scene, are stored unchanged.

use std::fmt;
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use chromavel_engine::render::Image;

/// Why an image file could not be read or written. [`Self::code`] is stable.
#[derive(Debug)]
pub enum ImageFileError {
    /// The file could not be opened, created or written.
    Io {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The file is not a PNG this tool reads: 8-bit RGBA, RGB, grey or grey with alpha.
    Format {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        detail: String,
    },
}

impl ImageFileError {
    /// The stable error code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io { .. } => "image.io",
            Self::Format { .. } => "image.format",
        }
    }
}

impl fmt::Display for ImageFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "{}: {}: {source}", self.code(), path.display())
            }
            Self::Format { path, detail } => {
                write!(formatter, "{}: {}: {detail}", self.code(), path.display())
            }
        }
    }
}

impl std::error::Error for ImageFileError {}

/// Writes `image` to `path` as an 8-bit RGBA PNG.
///
/// # Errors
///
/// [`ImageFileError::Io`] if the file cannot be created or written.
pub fn write_png(path: &Path, image: &Image) -> Result<(), ImageFileError> {
    let file = File::create(path).map_err(|source| ImageFileError::Io {
        path: path.to_owned(),
        source,
    })?;
    encode_png(BufWriter::new(file), image).map_err(|source| ImageFileError::Io {
        path: path.to_owned(),
        source,
    })
}

/// Encodes `image` as an 8-bit RGBA PNG into `writer`.
///
/// # Errors
///
/// When `writer` fails.
pub fn encode_png<W: Write>(writer: W, image: &Image) -> std::io::Result<()> {
    let mut encoder = png::Encoder::new(writer, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let to_io = |error: png::EncodingError| match error {
        png::EncodingError::IoError(source) => source,
        other => std::io::Error::other(other),
    };
    let mut writer = encoder.write_header().map_err(to_io)?;
    writer
        .write_image_data(&unpremultiply(&image.rgba))
        .map_err(to_io)?;
    writer.finish().map_err(to_io)
}

/// Reads an 8-bit PNG from `path` as a premultiplied RGBA image.
///
/// # Errors
///
/// [`ImageFileError::Io`] if the file cannot be read; [`ImageFileError::Format`] if it
/// is not an 8-bit PNG in a supported colour type.
pub fn read_png(path: &Path) -> Result<Image, ImageFileError> {
    let format = |detail: String| ImageFileError::Format {
        path: path.to_owned(),
        detail,
    };
    let file = File::open(path).map_err(|source| ImageFileError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    // Palette and 16-bit images become 8-bit RGB(A) or grey.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| format(error.to_string()))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format("image too large".to_owned()))?;
    let mut buffer = vec![0; size];
    let frame = reader
        .next_frame(&mut buffer)
        .map_err(|error| format(error.to_string()))?;
    let data = buffer.get(..frame.buffer_size()).unwrap_or_default();
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[v, a]| [v, v, v, a])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        png::ColorType::Indexed => return Err(format("unexpanded palette".to_owned())),
    };
    Ok(Image {
        width: frame.width,
        height: frame.height,
        rgba: premultiply(&rgba),
    })
}

/// Straight alpha from premultiplied, rounded to nearest; transparent pixels become 0.
fn unpremultiply(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let channel = |value: u8| match a {
                0 => 0,
                255 => value,
                _ => {
                    let straight = (u32::from(value) * 255 + u32::from(a) / 2) / u32::from(a);
                    u8::try_from(straight).unwrap_or(u8::MAX)
                }
            };
            [channel(r), channel(g), channel(b), a]
        })
        .collect()
}

/// Premultiplied alpha from straight, rounded to nearest.
fn premultiply(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| {
            let channel = |value: u8| {
                let product = u32::from(value) * u32::from(a);
                u8::try_from((product + 127) / 255).unwrap_or(u8::MAX)
            };
            [channel(r), channel(g), channel(b), a]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join("chromavel-cli-tests");
        std::fs::create_dir_all(&directory).unwrap();
        directory.join(format!("{}-{name}", std::process::id()))
    }

    #[test]
    fn a_written_png_reads_back_identically() {
        let image = Image {
            width: 3,
            height: 2,
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, //
                10, 20, 30, 255, 0, 0, 0, 0, 64, 32, 16, 128,
            ],
        };
        let path = temp_path("round-trip.png");
        write_png(&path, &image).unwrap();
        assert_eq!(read_png(&path).unwrap(), image);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn opaque_pixels_are_stored_unchanged() {
        assert_eq!(unpremultiply(&[1, 2, 3, 255]), [1, 2, 3, 255]);
        assert_eq!(unpremultiply(&[64, 0, 128, 128]), [128, 0, 255, 128]);
        assert_eq!(unpremultiply(&[5, 5, 5, 0]), [0, 0, 0, 0]);
    }

    #[test]
    fn reading_a_missing_or_invalid_file_is_an_error() {
        let missing = read_png(Path::new("/nonexistent/chromavel.png")).unwrap_err();
        assert_eq!(missing.code(), "image.io");
        let path = temp_path("invalid.png");
        std::fs::write(&path, b"not a png").unwrap();
        assert_eq!(read_png(&path).unwrap_err().code(), "image.format");
        std::fs::remove_file(path).unwrap();
    }
}
