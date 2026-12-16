//! Colors, paints and strokes (SPEC-ENG-001 section 6).
//!
//! Values are not checked on construction: ranges are invariants of the
//! document (I-6), checked by validation and by the ops that change a document.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A color in sRGB with straight (non-premultiplied) alpha, each component
/// in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(as = "[f32; 4]"))]
pub struct Color {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Color {
    /// Opaque black.
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    /// Opaque white.
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);

    /// A color from its red, green, blue and alpha components.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// A color from 8-bit components, as in `#D9D9D9FF`.
    #[must_use]
    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        let unit = |v: u8| f32::from(v) / 255.0;
        Self::new(unit(r), unit(g), unit(b), unit(a))
    }

    /// Red component.
    #[must_use]
    pub const fn r(self) -> f32 {
        self.r
    }

    /// Green component.
    #[must_use]
    pub const fn g(self) -> f32 {
        self.g
    }

    /// Blue component.
    #[must_use]
    pub const fn b(self) -> f32 {
        self.b
    }

    /// Alpha component (straight, not premultiplied).
    #[must_use]
    pub const fn a(self) -> f32 {
        self.a
    }

    /// The components as `[r, g, b, a]`.
    #[must_use]
    pub const fn components(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// How an area or a stroke is painted. Gradients arrive in M5.1, image and
/// pattern paints in M5.9.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(as = "PaintRepr"))]
pub enum Paint {
    /// A single color.
    Solid(Color),
}

/// Shape at the open ends of a stroked line.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineCap {
    /// Ends exactly at the end point.
    #[default]
    Butt,
    /// A half circle beyond the end point.
    Round,
    /// A half square beyond the end point.
    Square,
}

/// Shape where two stroked segments meet.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineJoin {
    /// A sharp corner, cut to a bevel beyond the miter limit.
    #[default]
    Miter,
    /// A rounded corner.
    Round,
    /// A corner cut straight across.
    Bevel,
}

/// A solid, center-aligned stroke. Alignment and dashes arrive in M5.1.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    paint: Paint,
    width: f64,
    cap: LineCap,
    join: LineJoin,
    miter_limit: f64,
}

impl Stroke {
    /// Default miter limit, as a multiple of the stroke width.
    pub const DEFAULT_MITER_LIMIT: f64 = 4.0;

    /// A stroke with butt caps, miter joins and the default miter limit.
    #[must_use]
    pub fn new(paint: Paint, width: f64) -> Self {
        Self {
            paint,
            width,
            cap: LineCap::default(),
            join: LineJoin::default(),
            miter_limit: Self::DEFAULT_MITER_LIMIT,
        }
    }

    /// The same stroke with another cap.
    #[must_use]
    pub fn with_cap(mut self, cap: LineCap) -> Self {
        self.cap = cap;
        self
    }

    /// The same stroke with another join.
    #[must_use]
    pub fn with_join(mut self, join: LineJoin) -> Self {
        self.join = join;
        self
    }

    /// The same stroke with another miter limit (at least 1).
    #[must_use]
    pub fn with_miter_limit(mut self, miter_limit: f64) -> Self {
        self.miter_limit = miter_limit;
        self
    }

    /// The paint of the stroke.
    #[must_use]
    pub fn paint(&self) -> &Paint {
        &self.paint
    }

    /// Width in local units, centered on the outline.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Cap at open ends.
    #[must_use]
    pub fn cap(&self) -> LineCap {
        self.cap
    }

    /// Join between segments.
    #[must_use]
    pub fn join(&self) -> LineJoin {
        self.join
    }

    /// Miter limit, as a multiple of the stroke width.
    #[must_use]
    pub fn miter_limit(&self) -> f64 {
        self.miter_limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_rgba8_maps_to_unit_range() {
        assert_eq!(Color::from_rgba8(0, 0, 0, 255), Color::BLACK);
        assert_eq!(Color::from_rgba8(255, 255, 255, 255), Color::WHITE);
        // The default shape fill, #D9D9D9 (SPEC-ENG-001 defaults).
        let gray = Color::from_rgba8(0xD9, 0xD9, 0xD9, 0xFF);
        assert!((gray.r() - 217.0 / 255.0).abs() < f32::EPSILON);
        assert_eq!(gray.components()[..3], [gray.r(); 3]);
    }

    #[test]
    fn stroke_defaults_follow_the_specification() {
        let stroke = Stroke::new(Paint::Solid(Color::BLACK), 2.0);
        assert_eq!(stroke.cap(), LineCap::Butt);
        assert_eq!(stroke.join(), LineJoin::Miter);
        assert!((stroke.miter_limit() - 4.0).abs() < f64::EPSILON);
        assert!((stroke.width() - 2.0).abs() < f64::EPSILON);
        assert_eq!(stroke.paint(), &Paint::Solid(Color::BLACK));

        let round = stroke
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Bevel)
            .with_miter_limit(1.5);
        assert_eq!(
            (round.cap(), round.join()),
            (LineCap::Round, LineJoin::Bevel)
        );
        assert!((round.miter_limit() - 1.5).abs() < f64::EPSILON);
    }
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for Color {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Color".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "sRGB components and straight alpha, each 0 to 1.",
            "type": "array",
            "items": { "type": "number" },
            "minItems": 4,
            "maxItems": 4
        })
    }
}

impl Serialize for Color {
    /// As `[r, g, b, a]`, each with its shortest digits.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.components().map(crate::wire::shortest).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let [r, g, b, a] = <[f32; 4]>::deserialize(d)?;
        Ok(Self::new(r, g, b, a))
    }
}

/// A paint as written: a tagged union.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(rename = "Paint"))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum PaintRepr {
    Solid { color: Color },
}

#[cfg(feature = "schema")]
impl schemars::JsonSchema for Paint {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Paint".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        PaintRepr::json_schema(generator)
    }
}

impl Serialize for Paint {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match *self {
            Self::Solid(color) => PaintRepr::Solid { color }.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for Paint {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match PaintRepr::deserialize(d)? {
            PaintRepr::Solid { color } => Ok(Self::Solid(color)),
        }
    }
}
