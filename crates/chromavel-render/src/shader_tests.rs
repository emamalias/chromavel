//! Every shader (the compositor's and the spike's) parses, validates under the WebGL2 baseline capabilities and
//! translates to GLSL ES 3.0 (coding standards, "Shaders").

use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

const SHADERS: [(&str, &str); 3] = [
    ("quad.wgsl", include_str!("shaders/quad.wgsl")),
    ("spike/scene.wgsl", include_str!("spike/shaders/scene.wgsl")),
    ("spike/post.wgsl", include_str!("spike/shaders/post.wgsl")),
];

#[test]
fn shaders_translate_to_glsl_es_300() {
    for (name, source) in SHADERS {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|error| panic!("{name}: {}", error.emit_to_string(source)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|error| panic!("{name}: {}", error.emit_to_string(source)));
        for entry_point in &module.entry_points {
            let options = glsl::Options {
                version: glsl::Version::Embedded {
                    version: 300,
                    is_webgl: true,
                },
                ..glsl::Options::default()
            };
            let pipeline_options = glsl::PipelineOptions {
                shader_stage: entry_point.stage,
                entry_point: entry_point.name.clone(),
                multiview: None,
            };
            let mut output = String::new();
            glsl::Writer::new(
                &mut output,
                &module,
                &info,
                &options,
                &pipeline_options,
                naga::proc::BoundsCheckPolicies::default(),
            )
            .and_then(|mut writer| writer.write())
            .unwrap_or_else(|error| panic!("{name} {}: {error}", entry_point.name));
            assert!(output.starts_with("#version 300 es"), "{name}");
        }
    }
}
