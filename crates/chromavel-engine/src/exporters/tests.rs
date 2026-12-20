//! The registry, option validation, limits and estimates (SPEC-EXP-001 T-9,
//! and T-13's registry part).

use chromavel_core::{BlendMode, ExtensionMap, NodeKind, ParentRef, ShapeData, ShapeGeometry};
use proptest::prelude::*;

use super::*;
use crate::protocol::{Command, ErrorParam, NewNode, ParamSpec, ParamUnit, Query, SessionConfig};
use crate::session::{SequentialHost, Session};

const PNG: &str = "chromavel.export.png";
const JPEG: &str = "chromavel.export.jpeg";
const QUALITY: &str = "chromavel.export.jpeg.quality";
const BACKGROUND: &str = "chromavel.export.jpeg.background";
const TRANSPARENT: &str = "chromavel.export.png.transparent";
const COMPRESSION: &str = "chromavel.export.png.compression";

/// A session with a document of one artboard of `size`, and the artboard.
fn with_artboard(size: [f64; 2]) -> (Session, NodeId) {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: size,
            background: None,
        })
        .unwrap()
        .created[0];
    (session, artboard)
}

fn request(artboard: NodeId, scale: f64, format: &str, options: Params) -> ExportRequest {
    ExportRequest {
        target: ExportTarget::Artboard { id: artboard },
        scale,
        format: format.to_owned(),
        options,
    }
}

fn check(session: &Session, request: &ExportRequest) -> Result<[u32; 2], EngineError> {
    session
        .exporters()
        .check(
            request,
            session.document().unwrap(),
            &ExportLimits::default(),
        )
        .map(|checked| checked.size)
}

fn code(result: Result<[u32; 2], EngineError>) -> (String, Option<ErrorParam>) {
    let error = result.unwrap_err();
    let option = error
        .params
        .and_then(|params| params.get("option").cloned());
    (error.code, option)
}

fn option(id: &str, value: ParamValue) -> Params {
    Params::from([(id.to_owned(), value)])
}

fn param(error: &EngineError, name: &str) -> ErrorParam {
    error.params.as_ref().unwrap()[name].clone()
}

fn text(value: &str) -> Option<ErrorParam> {
    Some(ErrorParam::Text(value.to_owned()))
}

#[test]
fn t13_list_exporters_gives_png_then_jpeg() {
    let (session, _) = with_artboard([100.0, 100.0]);
    let Ok(QueryResult::Exporters { exporters }) = session.query(&Query::ListExporters) else {
        panic!("expected the exporters");
    };
    let summary: Vec<_> = exporters
        .iter()
        .map(|e| {
            (
                e.id.as_str(),
                e.media_type.as_str(),
                e.extension.as_str(),
                e.alpha,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (PNG, "image/png", "png", true),
            (JPEG, "image/jpeg", "jpg", false)
        ]
    );
    for exporter in &exporters {
        assert_eq!(exporter.schema.id, exporter.id);
        // A default for every option, and nothing else.
        let ids: Vec<_> = exporter.schema.params.iter().map(|p| &p.id).collect();
        let defaults: Vec<_> = exporter.defaults.keys().collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(sorted, defaults);
    }
    assert_eq!(
        exporters[0].defaults,
        Params::from([
            (TRANSPARENT.to_owned(), ParamValue::Bool(false)),
            (
                COMPRESSION.to_owned(),
                ParamValue::Text("balanced".to_owned())
            ),
        ])
    );
    assert_eq!(
        exporters[1].defaults,
        Params::from([
            (QUALITY.to_owned(), ParamValue::Number(90.0)),
            (BACKGROUND.to_owned(), ParamValue::Color([1.0; 4])),
        ])
    );
    // Allowed without a document.
    let empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert!(matches!(
        empty.query(&Query::ListExporters),
        Ok(QueryResult::Exporters { .. })
    ));
}

/// A third format registered by a test (T-13): the raw pixels, with one
/// option.
#[derive(Debug)]
pub(crate) struct RawExporter;

impl Exporter for RawExporter {
    fn id(&self) -> &str {
        "test.export.raw"
    }
    fn media_type(&self) -> &str {
        "application/octet-stream"
    }
    fn extension(&self) -> &str {
        "raw"
    }
    fn options_schema(&self) -> ParamSchema {
        ParamSchema {
            id: "test.export.raw".to_owned(),
            params: vec![ParamSpec {
                id: "test.export.raw.header".to_owned(),
                kind: ParamKind::Toggle,
                wide: false,
                default: None,
            }],
            switch: None,
            group: None,
        }
    }
    fn defaults(&self) -> Params {
        option("test.export.raw.header", ParamValue::Bool(true))
    }
    fn alpha(&self) -> bool {
        true
    }
    fn input(&self) -> ExportInput {
        ExportInput::Raster
    }
    fn raster_plan(&self, _: &Params) -> RasterPlan {
        RasterPlan::default()
    }
    fn estimate(&self, size: [u32; 2], _: &Params) -> u64 {
        u64::from(size[0]) * u64::from(size[1]) * 4
    }
    fn encode(&self, image: RasterImage, options: &Params) -> Result<Vec<u8>, EngineError> {
        let mut out = Vec::new();
        if toggle(options, "test.export.raw.header") {
            out.extend(image.width.to_le_bytes());
            out.extend(image.height.to_le_bytes());
        }
        out.extend(image.pixels);
        Ok(out)
    }
}

#[test]
fn t13_a_third_exporter_is_listed_and_estimated_without_other_changes() {
    let (mut session, artboard) = with_artboard([10.0, 5.0]);
    session.register_exporter(Box::new(RawExporter)).unwrap();
    // Its ID is taken now.
    assert_eq!(
        session
            .register_exporter(Box::new(RawExporter))
            .unwrap_err()
            .code,
        codes::PARAM_DUPLICATE
    );
    let Ok(QueryResult::Exporters { exporters }) = session.query(&Query::ListExporters) else {
        panic!("expected the exporters");
    };
    let ids: Vec<_> = exporters.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, [PNG, JPEG, "test.export.raw"]);
    let estimate = session
        .query(&Query::EstimateExport {
            request: request(artboard, 2.0, "test.export.raw", Params::new()),
        })
        .unwrap();
    assert_eq!(
        estimate,
        QueryResult::ExportEstimate {
            size: Some([20, 10]),
            bytes: Some(800),
            max_scale: Some(4.0),
            error: None,
        }
    );
    // Its option is validated by its schema.
    let wrong = request(
        artboard,
        1.0,
        "test.export.raw",
        option("test.export.raw.header", ParamValue::Number(1.0)),
    );
    assert_eq!(
        code(check(&session, &wrong)),
        (
            codes::EXPORT_INVALID_OPTIONS.to_owned(),
            text("test.export.raw.header")
        )
    );
}

#[test]
fn t9_defaults_fill_in_and_valid_options_pass() {
    let (session, artboard) = with_artboard([100.0, 50.0]);
    let registry = session.exporters();
    let (_, options) = registry
        .options(JPEG, &option(QUALITY, ParamValue::Number(42.0)))
        .unwrap();
    assert_eq!(options[QUALITY], ParamValue::Number(42.0));
    assert_eq!(options[BACKGROUND], ParamValue::Color([1.0; 4]));
    for (format, options) in [
        (PNG, option(TRANSPARENT, ParamValue::Bool(true))),
        (
            PNG,
            option(COMPRESSION, ParamValue::Text("small".to_owned())),
        ),
        (JPEG, option(QUALITY, ParamValue::Number(1.0))),
        (JPEG, option(QUALITY, ParamValue::Number(100.0))),
        (
            JPEG,
            option(BACKGROUND, ParamValue::Color([0.2, 0.4, 0.6, 1.0])),
        ),
    ] {
        assert_eq!(
            check(&session, &request(artboard, 1.0, format, options)),
            Ok([100, 50])
        );
    }
}

#[test]
fn t9_invalid_options_name_the_option() {
    let (session, artboard) = with_artboard([100.0, 50.0]);
    let cases = [
        (
            JPEG,
            option("chromavel.export.jpeg.bogus", ParamValue::Bool(true)),
            "chromavel.export.jpeg.bogus",
        ),
        (
            JPEG,
            option(TRANSPARENT, ParamValue::Bool(true)),
            TRANSPARENT,
        ),
        (JPEG, option(QUALITY, ParamValue::Number(0.0)), QUALITY),
        (JPEG, option(QUALITY, ParamValue::Number(101.0)), QUALITY),
        (JPEG, option(QUALITY, ParamValue::Number(89.5)), QUALITY),
        (JPEG, option(QUALITY, ParamValue::Number(f64::NAN)), QUALITY),
        (JPEG, option(QUALITY, ParamValue::Bool(true)), QUALITY),
        (
            JPEG,
            option(BACKGROUND, ParamValue::Color([1.0, 1.0, 1.0, 0.5])),
            BACKGROUND,
        ),
        (
            JPEG,
            option(BACKGROUND, ParamValue::Color([1.5, 1.0, 1.0, 1.0])),
            BACKGROUND,
        ),
        (
            PNG,
            option(TRANSPARENT, ParamValue::Number(1.0)),
            TRANSPARENT,
        ),
        (
            PNG,
            option(COMPRESSION, ParamValue::Text("best".to_owned())),
            COMPRESSION,
        ),
        (
            PNG,
            option(COMPRESSION, ParamValue::Bool(false)),
            COMPRESSION,
        ),
    ];
    for (format, options, name) in cases {
        assert_eq!(
            code(check(&session, &request(artboard, 1.0, format, options))),
            (codes::EXPORT_INVALID_OPTIONS.to_owned(), text(name)),
            "{name}"
        );
    }
    for scale in [0.49, 4.01, f64::NAN, f64::INFINITY, -1.0, 0.0] {
        assert_eq!(
            code(check(
                &session,
                &request(artboard, scale, PNG, Params::new())
            )),
            (codes::EXPORT_INVALID_OPTIONS.to_owned(), text("scale")),
            "scale {scale}"
        );
    }
}

#[test]
fn t9_unknown_formats_and_targets_have_their_codes() {
    let (mut session, artboard) = with_artboard([100.0, 50.0]);
    assert_eq!(
        code(check(
            &session,
            &request(artboard, 1.0, "chromavel.export.tiff", Params::new())
        ))
        .0,
        codes::EXPORT_UNKNOWN_FORMAT
    );
    let shape = session
        .dispatch(Command::InsertNode {
            node: NewNode {
                name: "Box".to_owned(),
                transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                visible: true,
                locked: false,
                kind: NodeKind::Shape(ShapeData::new(
                    ShapeGeometry::Rectangle {
                        corner_radii: [0.0; 4],
                    },
                    Size::new(10.0, 10.0),
                )),
                extensions: ExtensionMap::new(),
            },
            parent: ParentRef::Node(artboard),
            index: None,
        })
        .unwrap()
        .created[0];
    for target in [shape, NodeId::from_raw(42)] {
        assert_eq!(
            code(check(&session, &request(target, 1.0, PNG, Params::new()))).0,
            codes::EXPORT_TARGET_NOT_FOUND
        );
    }
}

#[test]
fn t9_sizes_round_up_except_near_whole_numbers() {
    let cases = [
        ([1080.0, 1350.0], 1.0, [1080, 1350]),
        ([1080.0, 1350.0], 1.1, [1188, 1485]),
        ([1050.0, 10.0], 1.7, [1785, 17]),
        ([100.5, 33.3], 1.0, [101, 34]),
        ([100.5, 33.3], 2.0, [201, 67]),
        ([1.0, 1.0], 0.5, [1, 1]),
        ([0.25, 3.0], 0.5, [1, 2]),
    ];
    for (size, scale, expected) in cases {
        assert_eq!(
            output_size(Size::new(size[0], size[1]), scale),
            Some(expected),
            "{size:?} at {scale}"
        );
    }
}

#[test]
fn t9_the_limits_are_held_with_their_params() {
    let limits = ExportLimits::default();
    // Per side: 16,384 passes, 16,385 does not.
    let (session, artboard) = with_artboard([4096.0, 100.0]);
    assert_eq!(
        check(&session, &request(artboard, 4.0, PNG, Params::new())),
        Ok([16_384, 400])
    );
    let (session, artboard) = with_artboard([4096.25, 100.0]);
    let error = check(&session, &request(artboard, 4.0, PNG, Params::new())).unwrap_err();
    assert_eq!(error.code, codes::EXPORT_TOO_LARGE);
    assert_eq!(error.severity, Severity::Warning);
    assert_eq!(param(&error, "width"), ErrorParam::Number(16_385.0));
    assert_eq!(param(&error, "height"), ErrorParam::Number(400.0));
    assert_eq!(param(&error, "maxSide"), ErrorParam::Number(16_384.0));
    assert_eq!(param(&error, "maxPixels"), ErrorParam::Number(67_108_864.0));
    assert_eq!(param(&error, "maxScale"), ErrorParam::Number(3.99));
    // Pixels: 8,192 × 8,192 is the limit; one more row is not.
    let (session, artboard) = with_artboard([4096.0, 4096.0]);
    assert_eq!(
        check(&session, &request(artboard, 2.0, PNG, Params::new())),
        Ok([8192, 8192])
    );
    let (session, artboard) = with_artboard([4096.0, 4096.5]);
    assert_eq!(
        check(&session, &request(artboard, 2.0, PNG, Params::new()))
            .unwrap_err()
            .code,
        codes::EXPORT_TOO_LARGE
    );
    assert_eq!(max_scale(Size::new(4096.0, 4096.5), &limits), Some(1.99));
    // No scale from 0.5 fits: no `maxScale`.
    let (session, artboard) = with_artboard([40_000.0, 10.0]);
    let error = check(&session, &request(artboard, 0.5, PNG, Params::new())).unwrap_err();
    assert_eq!(error.code, codes::EXPORT_TOO_LARGE);
    assert!(!error.params.unwrap().contains_key("maxScale"));
    assert_eq!(max_scale(Size::new(40_000.0, 10.0), &limits), None);
    // A small artboard reaches the largest scale.
    assert_eq!(max_scale(Size::new(1080.0, 1350.0), &limits), Some(4.0));
    // Smaller limits, as tests construct them.
    let small = ExportLimits {
        max_side: 100,
        max_pixels: 5_000,
        tile: 64,
    };
    assert_eq!(max_scale(Size::new(100.0, 100.0), &small), Some(0.7));
}

#[test]
fn t9_estimate_export_answers_size_error_max_scale_and_bytes() {
    let (session, artboard) = with_artboard([1000.0, 500.0]);
    let estimate =
        |request: ExportRequest| session.query(&Query::EstimateExport { request }).unwrap();
    // PNG: 0.5 bytes per pixel, × 1.25 with transparency, × 1.6 fast, × 0.95 small.
    let bytes = |format, options, scale| match estimate(request(artboard, scale, format, options)) {
        QueryResult::ExportEstimate { bytes, .. } => bytes,
        other => panic!("{other:?}"),
    };
    assert_eq!(bytes(PNG, Params::new(), 1.0), Some(250_000));
    assert_eq!(
        bytes(PNG, option(TRANSPARENT, ParamValue::Bool(true)), 1.0),
        Some(312_500)
    );
    assert_eq!(
        bytes(
            PNG,
            option(COMPRESSION, ParamValue::Text("fast".to_owned())),
            2.0
        ),
        Some(1_600_000)
    );
    assert_eq!(
        bytes(
            PNG,
            option(COMPRESSION, ParamValue::Text("small".to_owned())),
            1.0
        ),
        Some(237_500)
    );
    // JPEG: linear between the qualities of section 6.
    for (quality, per_pixel) in [
        (1.0, 0.03),
        (50.0, 0.1),
        (75.0, 0.15),
        (90.0, 0.3),
        (100.0, 0.8),
        (95.0, 0.55),
        (25.0, 0.03 + 0.07 * 24.0 / 49.0),
    ] {
        let expected = (500_000.0_f64 * per_pixel).round();
        assert_eq!(
            bytes(JPEG, option(QUALITY, ParamValue::Number(quality)), 1.0).map(|b| b as f64),
            Some(expected),
            "quality {quality}"
        );
    }
    // A valid request.
    assert_eq!(
        estimate(request(artboard, 2.0, PNG, Params::new())),
        QueryResult::ExportEstimate {
            size: Some([2000, 1000]),
            bytes: Some(1_000_000),
            max_scale: Some(4.0),
            error: None,
        }
    );
    // Invalid options: the size and largest scale, no bytes, the error.
    let QueryResult::ExportEstimate {
        size,
        bytes,
        max_scale,
        error,
    } = estimate(request(
        artboard,
        1.0,
        JPEG,
        option(QUALITY, ParamValue::Number(0.0)),
    ))
    else {
        panic!("expected an estimate");
    };
    assert_eq!(
        (size, bytes, max_scale),
        (Some([1000, 500]), None, Some(4.0))
    );
    assert_eq!(error.unwrap().code, codes::EXPORT_INVALID_OPTIONS);
    // An invalid scale: no size.
    let QueryResult::ExportEstimate { size, error, .. } =
        estimate(request(artboard, 9.0, PNG, Params::new()))
    else {
        panic!("expected an estimate");
    };
    assert_eq!(size, None);
    assert_eq!(error.unwrap().code, codes::EXPORT_INVALID_OPTIONS);
    // An unknown target: nothing but the error.
    assert_eq!(
        estimate(request(NodeId::from_raw(7), 1.0, PNG, Params::new())),
        QueryResult::ExportEstimate {
            size: None,
            bytes: None,
            max_scale: None,
            error: Some(
                EngineError::new(codes::EXPORT_TARGET_NOT_FOUND, Severity::Error)
                    .with_debug(NodeId::from_raw(7).to_string())
            ),
        }
    );
    // Too large: the size, the largest scale and the error.
    let (session, artboard) = with_artboard([10_000.0, 10.0]);
    let QueryResult::ExportEstimate {
        size,
        bytes,
        max_scale,
        error,
    } = session
        .query(&Query::EstimateExport {
            request: request(artboard, 2.0, PNG, Params::new()),
        })
        .unwrap()
    else {
        panic!("expected an estimate");
    };
    assert_eq!(
        (size, bytes, max_scale),
        (Some([20_000, 20]), None, Some(1.63))
    );
    assert_eq!(error.unwrap().code, codes::EXPORT_TOO_LARGE);
    // Without a document.
    let empty = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    assert_eq!(
        empty
            .query(&Query::EstimateExport {
                request: request(artboard, 1.0, PNG, Params::new()),
            })
            .unwrap_err()
            .code,
        codes::NO_DOCUMENT
    );
}

#[test]
fn the_exporters_encode_their_formats() {
    let registry = builtin();
    let image = RasterImage {
        width: 2,
        height: 1,
        pixels: vec![255, 0, 0, 255, 0, 64, 0, 128],
    };
    let png = registry.get(PNG).unwrap();
    let bytes = png.encode(image.clone(), &png.defaults()).unwrap();
    assert_eq!(bytes[1..4], *b"PNG");
    let jpeg = registry.get(JPEG).unwrap();
    let bytes = jpeg.encode(image.clone(), &jpeg.defaults()).unwrap();
    assert_eq!(bytes[..2], [0xFF, 0xD8]);
    // Plans: only PNG's `transparent` leaves the artboard's background out.
    assert!(!png.raster_plan(&png.defaults()).omit_artboard_background);
    assert!(
        png.raster_plan(&option(TRANSPARENT, ParamValue::Bool(true)))
            .omit_artboard_background
    );
    assert!(!jpeg.raster_plan(&jpeg.defaults()).omit_artboard_background);
    // A wrong buffer is an encode failure, not a panic.
    let wrong = RasterImage {
        width: 3,
        pixels: image.pixels,
        ..image
    };
    assert_eq!(
        png.encode(wrong, &png.defaults()).unwrap_err().code,
        codes::EXPORT_ENCODE_FAILED
    );
}

/// Arbitrary option values.
fn value() -> impl Strategy<Value = ParamValue> {
    prop_oneof![
        any::<f64>().prop_map(ParamValue::Number),
        (-10.0..200.0_f64).prop_map(ParamValue::Number),
        any::<bool>().prop_map(ParamValue::Bool),
        "[a-z]{0,8}".prop_map(ParamValue::Text),
        prop::array::uniform4(any::<f32>()).prop_map(ParamValue::Color),
        prop::array::uniform4(0.0..=1.0_f32).prop_map(ParamValue::Color),
    ]
}

fn option_id() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(QUALITY.to_owned()),
        Just(BACKGROUND.to_owned()),
        Just(TRANSPARENT.to_owned()),
        Just(COMPRESSION.to_owned()),
        "[a-z.]{0,24}",
    ]
}

proptest! {
    /// T-9: arbitrary requests never panic and fail only with export codes.
    #[test]
    fn t9_arbitrary_requests_never_panic(
        width in prop_oneof![0.0..20_000.0_f64, any::<f64>()],
        height in prop_oneof![0.0..20_000.0_f64, any::<f64>()],
        scale in prop_oneof![0.0..5.0_f64, any::<f64>()],
        format in prop_oneof![Just(PNG.to_owned()), Just(JPEG.to_owned()), "[a-z.]{0,20}"],
        options in prop::collection::btree_map(option_id(), value(), 0..4),
        real_target in any::<bool>(),
    ) {
        let size = Size::new(width, height);
        let _ = output_size(size, scale);
        let _ = max_scale(size, &ExportLimits::default());
        let (session, artboard) = with_artboard([100.0, 80.0]);
        let target = if real_target { artboard } else { NodeId::from_raw(3) };
        let request = request(target, scale, &format, options);
        if let Err(error) = check(&session, &request) {
            prop_assert!(
                [
                    codes::EXPORT_TARGET_NOT_FOUND,
                    codes::EXPORT_INVALID_OPTIONS,
                    codes::EXPORT_UNKNOWN_FORMAT,
                    codes::EXPORT_TOO_LARGE,
                ]
                .contains(&error.code.as_str()),
                "{}",
                error.code
            );
        }
        let estimate = session.query(&Query::EstimateExport { request });
        let answered = matches!(estimate, Ok(QueryResult::ExportEstimate { .. }));
        prop_assert!(answered);
    }
}

#[test]
fn the_jpeg_quality_is_a_whole_number_with_a_slider() {
    let jpeg = builtin();
    let schema = jpeg.get(JPEG).unwrap().options_schema();
    assert!(matches!(
        schema.params[0].kind,
        ParamKind::Number {
            unit: ParamUnit::None,
            slider: true,
            precision: 0,
            ..
        }
    ));
}

fn encode_job(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    format: &str,
) -> crate::protocol::HostRequest {
    crate::protocol::HostRequest::Job {
        job: crate::protocol::Job::EncodeImage {
            width,
            height,
            pixels,
            format: format.to_owned(),
            options: Params::new(),
        },
    }
}

fn run_job(
    request: crate::protocol::HostRequest,
    registry: &ExporterRegistry,
) -> crate::protocol::HostReply {
    let mut store = crate::assets::MemoryStore::new();
    crate::jobs::run_with(
        request,
        &mut store,
        &chromavel_imaging::Limits::default(),
        registry,
    )
}

fn failed_code(reply: &crate::protocol::HostReply) -> &str {
    match reply {
        crate::protocol::HostReply::Failed { error } => &error.code,
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn tr7_the_encode_job_checks_its_buffer_size_and_format_before_encoding() {
    let builtin = builtin();
    // The defaults fill in the options the job leaves out.
    let reply = run_job(encode_job(2, 1, vec![255; 8], PNG), &builtin);
    let crate::protocol::HostReply::Encoded { bytes } = reply else {
        panic!("expected a file, got {reply:?}");
    };
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    for (request, what) in [
        (encode_job(2, 1, vec![255; 7], PNG), "a short buffer"),
        (encode_job(2, 1, vec![255; 9], PNG), "a long buffer"),
        (encode_job(0, 1, Vec::new(), PNG), "an empty size"),
        (
            encode_job(16_385, 1, vec![0; 16_385 * 4], PNG),
            "a side above the limit",
        ),
        (
            encode_job(1, 1, vec![0; 4], "chromavel.export.gif"),
            "an unknown format",
        ),
    ] {
        assert_eq!(
            failed_code(&run_job(request, &builtin)),
            codes::EXPORT_ENCODE_FAILED,
            "{what}"
        );
    }
    // Options are checked against the schema.
    let mut options = Params::new();
    options.insert(QUALITY.to_owned(), ParamValue::Number(0.0));
    let request = crate::protocol::HostRequest::Job {
        job: crate::protocol::Job::EncodeImage {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
            format: JPEG.to_owned(),
            options,
        },
    };
    assert_eq!(
        failed_code(&run_job(request, &builtin)),
        codes::EXPORT_ENCODE_FAILED
    );
}

#[test]
fn t13_a_third_exporter_encodes_through_the_job_with_its_registry() {
    let mut registry = builtin();
    registry.register(Box::new(RawExporter)).unwrap();
    let reply = run_job(
        encode_job(1, 1, vec![1, 2, 3, 4], "test.export.raw"),
        &registry,
    );
    assert_eq!(
        reply,
        crate::protocol::HostReply::Encoded {
            bytes: vec![1, 0, 0, 0, 1, 0, 0, 0, 1, 2, 3, 4]
        }
    );
    // The built-in registry alone does not know it.
    assert_eq!(
        failed_code(&run_job(
            encode_job(1, 1, vec![0; 4], "test.export.raw"),
            &builtin()
        )),
        codes::EXPORT_ENCODE_FAILED
    );
}
