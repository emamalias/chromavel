//! SPEC-AST-001 T-9: probe and decode on mutated inputs never panic or hang.
//! Cases: `CHROMAVEL_PROPTEST_CASES`, default 256.

mod common;

use chromavel_imaging::{Limits, decode, probe};
use common::{animated_gif, encode, jpeg_with_orientation, quadrants};
use image::ImageFormat;
use proptest::prelude::*;

fn corpus() -> Vec<Vec<u8>> {
    let image = quadrants(24, 16);
    vec![
        encode(&image, ImageFormat::Png),
        encode(&image, ImageFormat::Jpeg),
        encode(&image, ImageFormat::WebP),
        encode(&image, ImageFormat::Gif),
        jpeg_with_orientation(&image, 6),
        animated_gif(),
    ]
}

#[derive(Clone, Debug)]
enum Mutation {
    Flip { at: usize, bits: u8 },
    Set { at: usize, value: u8 },
    Truncate { at: usize },
    Splice { at: usize, bytes: Vec<u8> },
}

fn mutation() -> impl Strategy<Value = Mutation> {
    prop_oneof![
        (any::<usize>(), 1..=255u8).prop_map(|(at, bits)| Mutation::Flip { at, bits }),
        (
            any::<usize>(),
            prop_oneof![Just(0u8), Just(0xFF), any::<u8>()]
        )
            .prop_map(|(at, value)| Mutation::Set { at, value }),
        any::<usize>().prop_map(|at| Mutation::Truncate { at }),
        (
            any::<usize>(),
            proptest::collection::vec(any::<u8>(), 1..16)
        )
            .prop_map(|(at, bytes)| Mutation::Splice { at, bytes }),
    ]
}

fn apply(bytes: &mut Vec<u8>, mutation: &Mutation) {
    if bytes.is_empty() {
        return;
    }
    match mutation {
        Mutation::Flip { at, bits } => {
            let i = at % bytes.len();
            bytes[i] ^= bits;
        }
        Mutation::Set { at, value } => {
            let i = at % bytes.len();
            bytes[i] = *value;
        }
        Mutation::Truncate { at } => bytes.truncate(at % bytes.len()),
        Mutation::Splice { at, bytes: insert } => {
            let i = at % bytes.len();
            bytes.splice(i..i, insert.iter().copied());
        }
    }
}

fn cases() -> u32 {
    std::env::var("CHROMAVEL_PROPTEST_CASES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(256)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn t9_mutated_images_never_panic(
        index in 0..6usize,
        mutations in proptest::collection::vec(mutation(), 1..6),
    ) {
        let mut bytes = corpus()[index].clone();
        for mutation in &mutations {
            apply(&mut bytes, mutation);
        }
        // Small limits keep each case fast and bound what a lying header can ask for.
        let limits = Limits {
            max_alloc: 64 << 20,
            max_side: 4_096,
            max_pixels: 4_096 * 4_096,
            ..Limits::default()
        };
        let _ = probe(&bytes, &limits);
        let _ = decode(&bytes, 64, &limits);
    }
}
