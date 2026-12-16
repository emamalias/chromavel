//! Golden-image comparison (M1.6; testing-strategy.md, "Golden image tests").
//!
//! A rendered image is compared with a reference PNG under `tests/golden/` using a
//! [`Tolerance`]. On failure, the expected, actual and difference images are written to
//! `target/golden/<name>/` for inspection; CI uploads that directory. References are
//! written only when the test's name is listed in `CHROMAVEL_GOLDEN_UPDATE`, which
//! `just golden-update <name>` sets.

use std::fmt;
use std::path::{Path, PathBuf};

use chromavel_engine::render::Image;

use crate::image_file::{self, ImageFileError};

/// Environment variable naming the references to regenerate, separated by commas.
pub const UPDATE_VARIABLE: &str = "CHROMAVEL_GOLDEN_UPDATE";

/// How far an image may differ from its reference and still pass.
///
/// A pixel *differs* when any channel differs by more than `channel`. The comparison
/// passes when at most `pixel_share` of the pixels differ and no channel of any pixel
/// differs by more than `max_channel`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// Per-channel difference, in 8-bit code values, that a pixel may have without counting as differing.
    pub channel: u8,
    /// Share of pixels, 0 to 1, that may differ.
    pub pixel_share: f64,
    /// Largest per-channel difference allowed anywhere.
    pub max_channel: u8,
}

impl Tolerance {
    /// The software adapter of the references (Lavapipe). With the pinned version the
    /// output is identical; other Lavapipe versions differ by one code value on a few
    /// edge pixels (M1.6 calibration: 21 of 65,536), so that much is allowed.
    pub const SAME_BACKEND: Self = Self {
        channel: 0,
        pixel_share: 0.001,
        max_channel: 1,
    };

    /// Another backend, adapter or browser than the reference. Edges are anti-aliased
    /// since the shape producer (M2.6), so backends differ only in how they sample and
    /// blend them: M2.6 calibration, rotated shapes in Chromium on SwiftShader, up to 439
    /// of 65,536 pixels (0.67%) by up to 10 code values (TD-30).
    pub const CROSS_BACKEND: Self = Self {
        channel: 2,
        pixel_share: 0.01,
        max_channel: 16,
    };

    /// Another backend for the M1.4 spike scene, whose quads are not anti-aliased:
    /// edge pixels may flip entirely between rasterizers (M1.6 calibration: 24 of
    /// 65,536 pixels in Chromium on SwiftShader, by up to 165). Removed with the spike
    /// (TD-35).
    pub const UNALIASED_EDGES: Self = Self {
        channel: 2,
        pixel_share: 0.001,
        max_channel: 255,
    };
}

/// The measured difference between two images of the same size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    /// Pixels compared.
    pub pixels: usize,
    /// Pixels with a channel difference above the tolerance's `channel`.
    pub differing_pixels: usize,
    /// Largest per-channel difference.
    pub max_channel: u8,
}

impl Difference {
    /// Whether the difference is within `tolerance`.
    #[must_use]
    pub fn passes(&self, tolerance: Tolerance) -> bool {
        #[expect(
            clippy::cast_precision_loss,
            reason = "pixel counts are far below 2^52"
        )]
        let share = self.differing_pixels as f64 / self.pixels.max(1) as f64;
        share <= tolerance.pixel_share && self.max_channel <= tolerance.max_channel
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} of {} pixels differ, largest channel difference {}",
            self.differing_pixels, self.pixels, self.max_channel
        )
    }
}

/// Compares `actual` with `expected`; `None` if their sizes differ.
#[must_use]
pub fn compare(expected: &Image, actual: &Image, tolerance: Tolerance) -> Option<Difference> {
    if (expected.width, expected.height) != (actual.width, actual.height)
        || expected.rgba.len() != actual.rgba.len()
    {
        return None;
    }
    let mut difference = Difference {
        pixels: expected.rgba.len() / 4,
        differing_pixels: 0,
        max_channel: 0,
    };
    for (left, right) in expected
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(actual.rgba.as_chunks::<4>().0)
    {
        let largest = pixel_difference(left, right);
        difference.max_channel = difference.max_channel.max(largest);
        if largest > tolerance.channel {
            difference.differing_pixels += 1;
        }
    }
    Some(difference)
}

fn pixel_difference(left: &[u8; 4], right: &[u8; 4]) -> u8 {
    left.iter()
        .zip(right)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

/// An image showing where `actual` differs from `expected`: the reference faded to a
/// dark grey, differences within `tolerance.channel` in yellow and beyond it in magenta,
/// brighter the larger they are. Both images must have the same size.
#[must_use]
pub fn difference_image(expected: &Image, actual: &Image, tolerance: Tolerance) -> Image {
    let rgba = expected
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(actual.rgba.as_chunks::<4>().0)
        .flat_map(|(left, right)| {
            let largest = pixel_difference(left, right);
            // Small differences must still be visible: one code value shows at 128.
            let strength = u8::try_from(127 + u32::from(largest) * 8)
                .unwrap_or(u8::MAX)
                .max(128);
            if largest == 0 {
                let [r, g, b, _] = *left;
                let grey = u8::try_from((u32::from(r) + u32::from(g) + u32::from(b)) / 12)
                    .unwrap_or(u8::MAX);
                [grey, grey, grey, 255]
            } else if largest <= tolerance.channel {
                [strength, strength, 0, 255]
            } else {
                [strength, 0, strength, 255]
            }
        })
        .collect();
    Image {
        width: expected.width,
        height: expected.height,
        rgba,
    }
}

/// Why a golden comparison failed.
#[derive(Debug)]
pub enum GoldenFailure {
    /// No reference exists yet.
    MissingReference {
        /// Where the reference is expected.
        path: PathBuf,
    },
    /// The image differs from the reference beyond the tolerance, or in size.
    Mismatch {
        /// The difference, or `None` if the sizes differ.
        difference: Option<Difference>,
        /// The directory holding `expected.png`, `actual.png` and `difference.png`.
        output: PathBuf,
    },
    /// A file could not be read or written.
    File(ImageFileError),
}

impl fmt::Display for GoldenFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingReference { path } => write!(
                formatter,
                "no reference at {}; create it with `just golden-update <name>`",
                path.display()
            ),
            Self::Mismatch {
                difference: Some(difference),
                output,
            } => write!(
                formatter,
                "{difference}; see the images in {}",
                output.display()
            ),
            Self::Mismatch {
                difference: None,
                output,
            } => write!(
                formatter,
                "the image size differs from the reference; see the images in {}",
                output.display()
            ),
            Self::File(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for GoldenFailure {}

impl From<ImageFileError> for GoldenFailure {
    fn from(error: ImageFileError) -> Self {
        Self::File(error)
    }
}

/// Where references and failure output live.
#[derive(Clone, Debug)]
pub struct Harness {
    /// Directory of the reference PNGs.
    pub references: PathBuf,
    /// Directory for failure output, one subdirectory per test.
    pub output: PathBuf,
    /// Names whose references are rewritten instead of compared.
    pub update: Vec<String>,
}

impl Harness {
    /// The repository's harness: references in `tests/golden/`, output in
    /// `target/golden/`, and the names to update from [`UPDATE_VARIABLE`].
    #[must_use]
    pub fn for_repository() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Self {
            references: root.join("tests/golden"),
            output: root.join("target/golden"),
            update: std::env::var(UPDATE_VARIABLE)
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }

    /// Compares `actual` with the reference `name`, or rewrites the reference if `name`
    /// is to be updated. On a mismatch, writes the expected, actual and difference
    /// images to the output directory.
    ///
    /// # Errors
    ///
    /// [`GoldenFailure`] if the reference is missing, the image differs beyond
    /// `tolerance`, or a file cannot be read or written.
    pub fn check(
        &self,
        name: &str,
        actual: &Image,
        tolerance: Tolerance,
    ) -> Result<Difference, GoldenFailure> {
        let reference = self.references.join(format!("{name}.png"));
        let output = self.output.join(name);
        // Stale output from an earlier failure would mislead.
        let _ = std::fs::remove_dir_all(&output);
        if self.update.iter().any(|update| update == name) {
            create_dir(&self.references)?;
            image_file::write_png(&reference, actual)?;
        }
        if !reference.exists() {
            return Err(GoldenFailure::MissingReference { path: reference });
        }
        let expected = image_file::read_png(&reference)?;
        let difference = compare(&expected, actual, tolerance);
        if let Some(difference) = difference
            && difference.passes(tolerance)
        {
            return Ok(difference);
        }
        create_dir(&output)?;
        image_file::write_png(&output.join("expected.png"), &expected)?;
        image_file::write_png(&output.join("actual.png"), actual)?;
        if difference.is_some() {
            image_file::write_png(
                &output.join("difference.png"),
                &difference_image(&expected, actual, tolerance),
            )?;
        }
        Err(GoldenFailure::Mismatch { difference, output })
    }
}

fn create_dir(path: &Path) -> Result<(), ImageFileError> {
    std::fs::create_dir_all(path).map_err(|source| ImageFileError::Io {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 16 × 16 gradient, opaque.
    fn gradient() -> Image {
        let rgba = (0..16_u8)
            .flat_map(|y| (0..16_u8).flat_map(move |x| [x * 16, y * 16, 128, 255]))
            .collect();
        Image {
            width: 16,
            height: 16,
            rgba,
        }
    }

    fn with_pixels_changed(image: &Image, count: usize, change: i16) -> Image {
        let mut changed = image.clone();
        for pixel in changed.rgba.as_chunks_mut::<4>().0.iter_mut().take(count) {
            pixel[2] = u8::try_from(i16::from(pixel[2]) + change).unwrap();
        }
        changed
    }

    fn harness(name: &str) -> Harness {
        let root =
            std::env::temp_dir().join(format!("chromavel-golden-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Harness {
            references: root.join("references"),
            output: root.join("output"),
            update: Vec::new(),
        }
    }

    #[test]
    fn an_identical_image_passes_every_tolerance() {
        let image = gradient();
        let difference = compare(&image, &image, Tolerance::SAME_BACKEND).unwrap();
        assert_eq!(difference.differing_pixels, 0);
        assert!(difference.passes(Tolerance::SAME_BACKEND));
        assert!(difference.passes(Tolerance::CROSS_BACKEND));
    }

    #[test]
    fn a_one_shade_change_fails_the_same_backend_tolerance() {
        let image = gradient();
        let difference = compare(
            &image,
            &with_pixels_changed(&image, 1, 1),
            Tolerance::SAME_BACKEND,
        )
        .unwrap();
        assert_eq!(difference.differing_pixels, 1);
        assert!(!difference.passes(Tolerance::SAME_BACKEND));
    }

    #[test]
    fn differences_within_the_channel_tolerance_pass_across_backends() {
        let image = gradient();
        let difference = compare(
            &image,
            &with_pixels_changed(&image, 256, 2),
            Tolerance::CROSS_BACKEND,
        )
        .unwrap();
        assert_eq!(difference.differing_pixels, 0);
        assert!(difference.passes(Tolerance::CROSS_BACKEND));
    }

    #[test]
    fn the_differing_pixel_budget_is_a_share_of_all_pixels() {
        let tolerance = Tolerance {
            channel: 0,
            pixel_share: 2.0 / 256.0,
            max_channel: 255,
        };
        let image = gradient();
        let within = compare(&image, &with_pixels_changed(&image, 2, 50), tolerance).unwrap();
        let beyond = compare(&image, &with_pixels_changed(&image, 3, 50), tolerance).unwrap();
        assert!(within.passes(tolerance));
        assert!(!beyond.passes(tolerance));
    }

    #[test]
    fn the_largest_channel_difference_is_capped() {
        let tolerance = Tolerance {
            channel: 0,
            pixel_share: 1.0,
            max_channel: 16,
        };
        let image = gradient();
        assert!(
            compare(&image, &with_pixels_changed(&image, 1, 16), tolerance)
                .unwrap()
                .passes(tolerance)
        );
        assert!(
            !compare(&image, &with_pixels_changed(&image, 1, 17), tolerance)
                .unwrap()
                .passes(tolerance)
        );
    }

    #[test]
    fn images_of_different_sizes_do_not_compare() {
        let image = gradient();
        let smaller = Image {
            width: 8,
            height: 8,
            rgba: image.rgba[..256].to_vec(),
        };
        assert_eq!(compare(&image, &smaller, Tolerance::CROSS_BACKEND), None);
    }

    #[test]
    fn the_difference_image_marks_changes_by_tolerance() {
        let image = gradient();
        let changed = with_pixels_changed(&with_pixels_changed(&image, 2, 1), 1, 9);
        let difference = difference_image(&image, &changed, Tolerance::CROSS_BACKEND);
        let pixels = difference.rgba.as_chunks::<4>().0;
        assert_eq!(pixels[0], [207, 0, 207, 255], "beyond tolerance: magenta");
        assert_eq!(pixels[1], [135, 135, 0, 255], "within tolerance: yellow");
        assert_eq!(pixels[2][0], pixels[2][1], "unchanged: grey");
    }

    #[test]
    fn a_mismatch_writes_expected_actual_and_difference_images() {
        let mut harness = harness("mismatch");
        let image = gradient();
        harness.update = vec!["scene".to_owned()];
        harness
            .check("scene", &image, Tolerance::SAME_BACKEND)
            .unwrap();
        harness.update.clear();

        let failure = harness
            .check(
                "scene",
                &with_pixels_changed(&image, 4, 1),
                Tolerance::SAME_BACKEND,
            )
            .unwrap_err();
        let GoldenFailure::Mismatch {
            difference: Some(difference),
            output,
        } = failure
        else {
            panic!("expected a mismatch, got {failure}");
        };
        assert_eq!(difference.differing_pixels, 4);
        for file in ["expected.png", "actual.png", "difference.png"] {
            assert!(output.join(file).exists(), "{file} missing");
        }
        // A passing run removes the output of the failed one.
        harness
            .check("scene", &image, Tolerance::SAME_BACKEND)
            .unwrap();
        assert!(!output.exists());
    }

    #[test]
    fn a_missing_reference_fails_and_is_not_created_without_the_flag() {
        let harness = harness("missing");
        let failure = harness
            .check("absent", &gradient(), Tolerance::SAME_BACKEND)
            .unwrap_err();
        assert!(matches!(failure, GoldenFailure::MissingReference { .. }));
        assert!(!harness.references.join("absent.png").exists());
    }

    #[test]
    fn only_listed_names_are_updated() {
        let mut harness = harness("update");
        harness.update = vec!["listed".to_owned()];
        let image = gradient();
        harness
            .check("listed", &image, Tolerance::SAME_BACKEND)
            .unwrap();
        assert!(harness.references.join("listed.png").exists());
        assert!(
            harness
                .check("unlisted", &image, Tolerance::SAME_BACKEND)
                .is_err()
        );
    }
}
