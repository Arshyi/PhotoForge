//! Making a selection with an installed segmentation model.
//!
//! Unlike the image models, which work tile by tile at the picture's own size, a
//! selection model looks at the whole picture at once: the picture is stretched
//! to the model's square input, run through it once, and the answer is stretched
//! back. So a mask's edges are no finer than that input size allows, and a
//! larger input than the model was made for gives a worse answer, not a finer
//! one.
//!
//! The result is coverage for the existing mask engine. Nothing here touches
//! pixels of the document.

// Without a runtime only the refusals are reachable.
#![cfg_attr(not(feature = "inference"), allow(dead_code))]

use image::imageops::{self, FilterType};
use image::{GrayImage, Luma, RgbaImage};

use super::model::{Capability, ModelColorSpace, ModelDescriptor, Normalization, Preprocessing};
use super::run::RunRoom;
use super::ModelRegistry;
use crate::color::srgb_decode;
use crate::error::AppError;

/// A model whose strongest answer is below this found nothing to select.
const NOTHING_FOUND_BELOW: f32 = 0.1;
/// How far outside 0 to 1 an answer may stray (a resizing layer can overshoot)
/// before it is taken not to be coverage at all.
const COVERAGE_SLACK: f32 = 0.25;
/// ImageNet's mean and deviation, red, green and blue.
const IMAGENET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const IMAGENET_DEVIATION: [f32; 3] = [0.229, 0.224, 0.225];

/// Working memory per pixel of the model's input.
///
/// `ModelDescriptor::estimated_bytes` counts little more than the input and
/// output, and these models hold far more between their layers: the largest
/// peak measured was about 2,350 bytes per input pixel (u2netp at 320).
const BYTES_PER_INPUT_PIXEL: u64 = 2_560;
/// Working memory per pixel of the picture from here on: the copy the model's
/// input is made from, its transparency and the mask.
///
/// Rendering that picture costs far more and is not counted, here or by the
/// other tools that sample it: at 19.7 megapixels the process peaked near
/// 820 MB for the magic wand and for this alike.
const BYTES_PER_PICTURE_PIXEL: u64 = 12;

/// Why this model cannot make a selection, if it cannot.
pub fn mask_refusal(descriptor: &ModelDescriptor) -> Option<&'static str> {
    if descriptor.capability != Capability::Segmentation {
        return Some("Only a selection model can select a subject.");
    }
    if descriptor.input_channels != 3 || descriptor.output_channels != 1 {
        return Some(
            "Only selection models that take three colour channels and return one can be run. \
             Remove it and add it again.",
        );
    }
    if descriptor.preprocessing.is_none() {
        return Some(
            "This model was added without saying how to prepare the picture for it. Remove it \
             and add it again.",
        );
    }
    None
}

/// The installed model `model_id`, if this build can make a selection with it.
pub fn selection_model(
    registry: &ModelRegistry,
    model_id: &str,
) -> Result<ModelDescriptor, AppError> {
    if !super::runtime_compiled() {
        return Err(AppError::InvalidOperation(
            "this build has no inference runtime compiled in".into(),
        ));
    }
    let descriptor = registry.get(model_id).ok_or_else(|| {
        AppError::InvalidOperation(format!("no model with the id {model_id} is installed"))
    })?;
    match mask_refusal(&descriptor) {
        Some(reason) => Err(AppError::InvalidOperation(reason.into())),
        None => Ok(descriptor),
    }
}

/// What selecting in a `width` by `height` picture with this model may peak at.
fn working_bytes(descriptor: &ModelDescriptor, width: u32, height: u32) -> u64 {
    let side = u64::from(descriptor.tile_size);
    let inside_the_model = side
        .saturating_mul(side)
        .saturating_mul(BYTES_PER_INPUT_PIXEL);
    let weights = descriptor.file_bytes.saturating_mul(4);
    let picture = u64::from(width)
        .saturating_mul(u64::from(height))
        .saturating_mul(BYTES_PER_PICTURE_PIXEL);
    inside_the_model
        .saturating_add(weights)
        .saturating_add(picture)
}

/// Puts a picture with transparency over white, so that colours nobody can see
/// do not reach the model. Returns the transparency where some of the picture is
/// wholly clear, so that none of that is selected.
fn flatten(picture: &mut RgbaImage) -> Option<GrayImage> {
    let clear = picture.pixels().any(|pixel| pixel.0[3] == 0).then(|| {
        GrayImage::from_fn(picture.width(), picture.height(), |x, y| {
            Luma([picture.get_pixel(x, y).0[3]])
        })
    });
    for pixel in picture.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        if alpha == 255 {
            continue;
        }
        for channel in &mut pixel.0[..3] {
            let over_white = u32::from(*channel) * alpha + 255 * (255 - alpha);
            *channel = ((over_white + 127) / 255) as u8;
        }
        pixel.0[3] = 255;
    }
    clear
}

/// The model's input: the picture stretched to its square, as three planes in
/// the values the descriptor says it takes.
fn prepare(picture: &RgbaImage, descriptor: &ModelDescriptor) -> Vec<f32> {
    let side = descriptor.tile_size;
    let small = imageops::resize(picture, side, side, FilterType::Lanczos3);
    let value = |byte: u8| {
        let value = f32::from(byte) / 255.0;
        match descriptor.color_space {
            ModelColorSpace::EncodedSrgb => value,
            ModelColorSpace::LinearSrgb => srgb_decode(value),
        }
    };
    let imagenet = descriptor.preprocessing == Some(Preprocessing::ImageNet);
    let brightest = if imagenet {
        small
            .pixels()
            .flat_map(|pixel| [pixel.0[0], pixel.0[1], pixel.0[2]])
            .map(value)
            .fold(1e-6, f32::max)
    } else {
        1.0
    };

    let plane = (side as usize) * (side as usize);
    let mut input = vec![0.0f32; 3 * plane];
    for (index, pixel) in small.pixels().enumerate() {
        for channel in 0..3 {
            let value = value(pixel.0[channel]);
            input[channel * plane + index] = if imagenet {
                (value / brightest - IMAGENET_MEAN[channel]) / IMAGENET_DEVIATION[channel]
            } else {
                match descriptor.normalization {
                    Normalization::UnitRange => value,
                    Normalization::SignedUnitRange => value * 2.0 - 1.0,
                }
            };
        }
    }
    input
}

/// Coverage at the picture's size from the model's square of answers.
fn coverage(
    values: &[f32],
    descriptor: &ModelDescriptor,
    width: u32,
    height: u32,
) -> Result<GrayImage, AppError> {
    let side = descriptor.tile_size;
    let refuse = |why: &str| Err(AppError::InvalidOperation(why.into()));
    if values.len() != (side as usize) * (side as usize) {
        return refuse("the model's answer is not the size of its input");
    }
    if values.iter().any(|value| !value.is_finite()) {
        return refuse("the model's answer is not a number, so nothing was selected");
    }
    let lowest = values.iter().copied().fold(f32::INFINITY, f32::min);
    let highest = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    if lowest < -COVERAGE_SLACK || highest > 1.0 + COVERAGE_SLACK {
        return refuse(
            "the model's answer is not coverage from 0 to 1, so it is probably not a selection \
             model",
        );
    }
    if highest < NOTHING_FOUND_BELOW {
        return refuse("the model found no subject, so the selection is unchanged");
    }
    // U²-Net's convention, as `rembg` applies it: stretch the answer to the full
    // range. Other models' answers are taken as they are.
    let (from, span) =
        if descriptor.preprocessing == Some(Preprocessing::ImageNet) && highest - lowest > 1e-6 {
            (lowest, highest - lowest)
        } else {
            (0.0, 1.0)
        };
    let small = GrayImage::from_fn(side, side, |x, y| {
        let value = values[(y as usize) * (side as usize) + x as usize];
        Luma([(((value - from) / span).clamp(0.0, 1.0) * 255.0).round() as u8])
    });
    Ok(imageops::resize(
        &small,
        width,
        height,
        FilterType::Triangle,
    ))
}

/// Runs the selection model `model_id` over `picture`, returning coverage of the
/// picture's own size.
///
/// What can be refused is refused before the model file is read. `check` is asked
/// between the slow steps whether to go on; the single run of the model cannot be
/// interrupted.
#[cfg(feature = "inference")]
pub fn select(
    registry: &ModelRegistry,
    model_id: &str,
    mut picture: RgbaImage,
    room: RunRoom,
    check: &dyn Fn() -> Result<(), AppError>,
) -> Result<GrayImage, AppError> {
    let descriptor = selection_model(registry, model_id)?;
    let (width, height) = picture.dimensions();
    let required = working_bytes(&descriptor, width, height);
    if required > room.job_bytes {
        return Err(AppError::ResourceBudget {
            required,
            limit: room.job_bytes,
        });
    }
    // Hashes the file again: the mask must come from the bytes that were installed.
    let (path, descriptor) = registry.resolve_file(model_id)?;
    check()?;
    let model = super::runtime::load(&path, descriptor)?;
    check()?;
    let clear = flatten(&mut picture);
    let input = prepare(&picture, model.descriptor());
    drop(picture);
    let values = model.run_once(input)?;
    check()?;
    let mut mask = coverage(&values, model.descriptor(), width, height)?;
    if let Some(alpha) = clear {
        for (selected, alpha) in mask.pixels_mut().zip(alpha.pixels()) {
            if alpha.0[0] == 0 {
                selected.0[0] = 0;
            }
        }
    }
    Ok(mask)
}

/// A build without a runtime says so rather than pretending to run.
#[cfg(not(feature = "inference"))]
pub fn select(
    registry: &ModelRegistry,
    model_id: &str,
    _picture: RgbaImage,
    _room: RunRoom,
    _check: &dyn Fn() -> Result<(), AppError>,
) -> Result<GrayImage, AppError> {
    // `selection_model` refuses every model in this build.
    selection_model(registry, model_id)?;
    Err(AppError::InvalidOperation(
        "this build has no inference runtime compiled in".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::model::ModelFormat;
    use super::*;
    use image::Rgba;

    fn descriptor(preprocessing: Preprocessing, normalization: Normalization) -> ModelDescriptor {
        ModelDescriptor {
            id: "select".into(),
            name: "Fixture".into(),
            version: "1".into(),
            architecture: "test".into(),
            capability: Capability::Segmentation,
            format: ModelFormat::Onnx,
            color_space: ModelColorSpace::EncodedSrgb,
            normalization,
            preprocessing: Some(preprocessing),
            input_channels: 3,
            output_channels: 1,
            scale: 1,
            tile_size: 32,
            tile_overlap: 0,
            file_bytes: 4096,
            sha256: "a".repeat(64),
            license: "authored for tests".into(),
            source: "authored for tests".into(),
        }
    }

    fn close(found: f32, wanted: f32) {
        assert!((found - wanted).abs() < 1e-4, "{found} is not {wanted}");
    }

    #[test]
    fn each_preparation_gives_the_model_its_own_values() {
        let picture = RgbaImage::from_pixel(50, 20, Rgba([128, 64, 0, 255]));
        let plane = 32 * 32;

        let unit = prepare(
            &picture,
            &descriptor(Preprocessing::Plain, Normalization::UnitRange),
        );
        assert_eq!(unit.len(), 3 * plane);
        close(unit[0], 128.0 / 255.0);
        close(unit[plane], 64.0 / 255.0);
        close(unit[2 * plane], 0.0);

        let signed = prepare(
            &picture,
            &descriptor(Preprocessing::Plain, Normalization::SignedUnitRange),
        );
        close(signed[0], 128.0 / 255.0 * 2.0 - 1.0);
        close(signed[2 * plane], -1.0);

        // The brightest value in the picture is 128, so it counts as one.
        let imagenet = prepare(
            &picture,
            &descriptor(Preprocessing::ImageNet, Normalization::UnitRange),
        );
        close(imagenet[0], (1.0 - 0.485) / 0.229);
        close(imagenet[plane], (0.5 - 0.456) / 0.224);
        close(imagenet[2 * plane], (0.0 - 0.406) / 0.225);

        // A model that works in linear light is given decoded values.
        let linear = ModelDescriptor {
            color_space: ModelColorSpace::LinearSrgb,
            ..descriptor(Preprocessing::Plain, Normalization::UnitRange)
        };
        close(prepare(&picture, &linear)[0], srgb_decode(128.0 / 255.0));
    }

    #[test]
    fn a_black_picture_does_not_divide_by_nothing() {
        let picture = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 255]));
        let input = prepare(
            &picture,
            &descriptor(Preprocessing::ImageNet, Normalization::UnitRange),
        );
        assert!(input.iter().all(|value| value.is_finite()));
    }

    /// The left half of the answer is `low` and the right half `high`.
    fn halves(low: f32, high: f32) -> Vec<f32> {
        (0..32 * 32)
            .map(|index| if index % 32 < 16 { low } else { high })
            .collect()
    }

    fn ends(mask: &GrayImage) -> (u8, u8) {
        (
            mask.get_pixel(0, 0).0[0],
            mask.get_pixel(mask.width() - 1, mask.height() - 1).0[0],
        )
    }

    #[test]
    fn the_answer_is_stretched_to_the_picture_and_only_u2net_to_the_full_range() {
        let plain = descriptor(Preprocessing::Plain, Normalization::UnitRange);
        let mask = coverage(&halves(0.2, 0.6), &plain, 100, 30).unwrap();
        assert_eq!(mask.dimensions(), (100, 30));
        assert_eq!(ends(&mask), (51, 153));

        let u2net = descriptor(Preprocessing::ImageNet, Normalization::UnitRange);
        let mask = coverage(&halves(0.2, 0.6), &u2net, 100, 30).unwrap();
        assert_eq!(ends(&mask), (0, 255));
        // A flat answer has no range to stretch.
        let mask = coverage(&halves(0.6, 0.6), &u2net, 8, 8).unwrap();
        assert_eq!(ends(&mask), (153, 153));
    }

    #[test]
    fn answers_that_are_not_a_selection_are_refused_and_say_why() {
        let plain = descriptor(Preprocessing::Plain, Normalization::UnitRange);
        for (values, why) in [
            (halves(0.0, 0.09), "no subject"),
            (halves(-6.0, 4.0), "not coverage"),
            (halves(0.0, 2.0), "not coverage"),
            (halves(0.0, f32::NAN), "not a number"),
            (vec![0.5; 100], "size of its input"),
        ] {
            let error = coverage(&values, &plain, 8, 8).unwrap_err().to_string();
            assert!(error.contains(why), "{error} does not say {why}");
        }
        // Just enough to count, and a little overshoot, are both kept.
        assert_eq!(
            ends(&coverage(&halves(0.0, 0.1), &plain, 8, 8).unwrap()),
            (0, 26)
        );
        assert_eq!(
            ends(&coverage(&halves(-0.1, 1.2), &plain, 8, 8).unwrap()),
            (0, 255)
        );
    }

    #[test]
    fn transparency_is_flattened_onto_white_and_remembered_only_where_it_is_total() {
        let mut opaque = RgbaImage::from_pixel(4, 4, Rgba([10, 20, 30, 255]));
        assert!(flatten(&mut opaque).is_none());
        assert_eq!(opaque.get_pixel(0, 0).0, [10, 20, 30, 255]);

        let mut faint = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 51]));
        assert!(flatten(&mut faint).is_none(), "nothing is wholly clear");
        assert_eq!(faint.get_pixel(0, 0).0, [204, 204, 204, 255]);

        let mut clear = RgbaImage::from_pixel(4, 4, Rgba([200, 0, 0, 255]));
        clear.put_pixel(1, 2, Rgba([200, 0, 0, 0]));
        let alpha = flatten(&mut clear).expect("one clear pixel");
        assert_eq!(alpha.get_pixel(1, 2).0, [0]);
        assert_eq!(alpha.get_pixel(0, 0).0, [255]);
        assert_eq!(clear.get_pixel(1, 2).0, [255, 255, 255, 255]);
    }

    #[test]
    fn a_model_that_cannot_select_says_why() {
        let good = descriptor(Preprocessing::Plain, Normalization::UnitRange);
        assert_eq!(mask_refusal(&good), None);
        for (bad, why) in [
            (
                ModelDescriptor {
                    capability: Capability::Denoise,
                    ..good.clone()
                },
                "Only a selection model",
            ),
            (
                ModelDescriptor {
                    output_channels: 3,
                    ..good.clone()
                },
                "return one",
            ),
            (
                ModelDescriptor {
                    preprocessing: None,
                    ..good.clone()
                },
                "add it again",
            ),
        ] {
            let reason = mask_refusal(&bad).expect("refused");
            assert!(reason.contains(why), "{reason}");
        }
    }
}

/// The whole path through the runtime, with a model the tests author: each output
/// pixel is the mean of the input's three channels, so a light subject on a dark
/// ground is selected.
#[cfg(all(test, feature = "inference"))]
mod run_tests {
    use super::super::model::ModelFormat;
    use super::super::onnx_fixture;
    use super::*;
    use image::Rgba;
    use std::cell::Cell;

    const ROOM: RunRoom = RunRoom {
        job_bytes: 1 << 30,
        store_bytes: 1 << 30,
    };

    fn descriptor(id: &str, normalization: Normalization, side: u32) -> ModelDescriptor {
        ModelDescriptor {
            id: id.into(),
            name: "Fixture".into(),
            version: "1".into(),
            architecture: "test".into(),
            capability: Capability::Segmentation,
            format: ModelFormat::Onnx,
            color_space: ModelColorSpace::EncodedSrgb,
            normalization,
            preprocessing: Some(Preprocessing::Plain),
            input_channels: 3,
            output_channels: 1,
            scale: 1,
            tile_size: side,
            tile_overlap: 0,
            file_bytes: 0,
            sha256: String::new(),
            license: "authored for tests".into(),
            source: "authored for tests".into(),
        }
    }

    fn install(model: &[u8], descriptor: ModelDescriptor) -> (tempfile::TempDir, ModelRegistry) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("source.onnx");
        std::fs::write(&file, model).unwrap();
        let registry = ModelRegistry::new(folder.path().join("store"));
        registry.import(&file, descriptor).unwrap();
        (folder, registry)
    }

    /// The mean of the channels, for a model taking 0 to 1.
    fn mean_model() -> (tempfile::TempDir, ModelRegistry) {
        install(
            &onnx_fixture::mean_of_channels(32, 32, 1.0, 0.0),
            descriptor("select", Normalization::UnitRange, 32),
        )
    }

    /// A white block at x 40..70, y 8..32 on black, 80 by 48: not square.
    fn block() -> RgbaImage {
        RgbaImage::from_fn(80, 48, |x, y| {
            if (40..70).contains(&x) && (8..32).contains(&y) {
                Rgba([255, 255, 255, 255])
            } else {
                Rgba([0, 0, 0, 255])
            }
        })
    }

    fn run(registry: &ModelRegistry, picture: RgbaImage) -> Result<GrayImage, AppError> {
        select(registry, "select", picture, ROOM, &|| Ok(()))
    }

    fn at(mask: &GrayImage, x: u32, y: u32) -> u8 {
        mask.get_pixel(x, y).0[0]
    }

    #[test]
    fn the_subject_comes_back_where_it_is_in_a_picture_that_is_not_square() {
        let (_folder, registry) = mean_model();
        let mask = run(&registry, block()).unwrap();
        assert_eq!(mask.dimensions(), (80, 48));
        for (x, y) in [(55, 20), (44, 12), (65, 27)] {
            assert!(at(&mask, x, y) > 240, "{x},{y} is {}", at(&mask, x, y));
        }
        // The mirrored and transposed places are not selected.
        for (x, y) in [(25, 20), (55, 42), (34, 20), (76, 20), (55, 2), (2, 2)] {
            assert!(at(&mask, x, y) < 15, "{x},{y} is {}", at(&mask, x, y));
        }
    }

    #[test]
    fn a_model_taking_signed_values_is_given_them() {
        // y = mean / 2 + 1/2 turns -1..1 back into 0..1. Fed 0..1 instead, the
        // black ground would come back half selected.
        let (_folder, registry) = install(
            &onnx_fixture::mean_of_channels(32, 32, 0.5, 0.5),
            descriptor("select", Normalization::SignedUnitRange, 32),
        );
        let mask = run(&registry, block()).unwrap();
        assert!(at(&mask, 55, 20) > 240);
        assert!(at(&mask, 2, 2) < 15, "ground is {}", at(&mask, 2, 2));
    }

    #[test]
    fn what_is_wholly_transparent_is_never_selected() {
        let (_folder, registry) = mean_model();
        let mut picture = block();
        // Clear the right half of the block. Flattened onto white it looks
        // selected to the model, and must still not be.
        for y in 8..32 {
            for x in 55..70 {
                picture.put_pixel(x, y, Rgba([255, 255, 255, 0]));
            }
        }
        let mask = run(&registry, picture).unwrap();
        assert!(at(&mask, 46, 20) > 240);
        for (x, y) in [(55, 8), (62, 20), (69, 31)] {
            assert_eq!(at(&mask, x, y), 0, "{x},{y}");
        }
    }

    #[test]
    fn a_picture_with_nothing_in_it_is_said_to_be_so() {
        let (_folder, registry) = mean_model();
        let black = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 255]));
        let error = run(&registry, black).unwrap_err().to_string();
        assert!(error.contains("no subject"), "{error}");
    }

    #[test]
    fn what_cannot_be_run_is_refused_before_the_file_is_read() {
        let (_folder, registry) = mean_model();
        // With the file gone, reaching it would be a different error.
        std::fs::remove_file(registry.directory().join("select.onnx")).unwrap();
        let needed = working_bytes(&registry.get("select").unwrap(), 80, 48);
        let short = RunRoom {
            job_bytes: needed - 1,
            ..ROOM
        };
        assert!(matches!(
            select(&registry, "select", block(), short, &|| Ok(())),
            Err(AppError::ResourceBudget { .. })
        ));
        let absent = select(&registry, "absent", block(), ROOM, &|| Ok(()));
        assert!(matches!(absent, Err(AppError::InvalidOperation(_))));
    }

    #[test]
    fn a_run_asked_to_stop_stops_at_the_next_step() {
        let (_folder, registry) = mean_model();
        for stop_at in 1..=3 {
            let asked = Cell::new(0);
            let result = select(&registry, "select", block(), ROOM, &|| {
                asked.set(asked.get() + 1);
                if asked.get() == stop_at {
                    Err(AppError::MaskCancelled)
                } else {
                    Ok(())
                }
            });
            assert!(matches!(result, Err(AppError::MaskCancelled)), "{stop_at}");
            assert_eq!(asked.get(), stop_at, "nothing ran after the stop");
        }
    }

    #[test]
    fn a_model_added_with_the_wrong_input_size_is_told_the_right_one() {
        let (_folder, registry) = install(
            &onnx_fixture::mean_of_channels(32, 32, 1.0, 0.0),
            descriptor("select", Normalization::UnitRange, 64),
        );
        let error = run(&registry, block()).unwrap_err().to_string();
        assert!(error.contains("32 × 32"), "{error}");

        // A model that leaves its size open takes what it is given.
        let (_folder, registry) = install(
            &onnx_fixture::mean_of_channels(-1, -1, 1.0, 0.0),
            descriptor("select", Normalization::UnitRange, 64),
        );
        assert!(run(&registry, block()).is_ok());
    }

    /// MediaPipe's selfie export is like this, and could not be loaded without
    /// setting its hints aside.
    #[test]
    fn a_model_whose_shape_hints_contradict_it_still_runs() {
        let (_folder, registry) = install(
            &onnx_fixture::mean_of_channels_with_a_contradicting_hint(32, 32),
            descriptor("select", Normalization::UnitRange, 32),
        );
        assert!(at(&run(&registry, block()).unwrap(), 55, 20) > 240);
    }

    #[test]
    fn a_file_that_will_not_load_is_refused_in_the_words_of_the_form() {
        let mut bytes = vec![0x08u8];
        bytes.extend_from_slice(&[0xff; 64]);
        let (_folder, registry) =
            install(&bytes, descriptor("select", Normalization::UnitRange, 32));
        let error = run(&registry, block()).unwrap_err().to_string();
        assert!(error.contains("for this input size"), "{error}");
    }

    #[test]
    fn an_answer_of_the_wrong_shape_is_refused() {
        // Three planes where a selection model gives one.
        let (_folder, registry) = install(
            &onnx_fixture::scale_and_offset(32, 32, 0.5, 0.25),
            descriptor("select", Normalization::UnitRange, 32),
        );
        let error = run(&registry, block()).unwrap_err().to_string();
        assert!(error.contains("[1, 1, 32, 32]"), "{error}");
    }

    #[test]
    fn a_file_that_changed_since_import_is_refused() {
        let (_folder, registry) = mean_model();
        std::fs::write(
            registry.directory().join("select.onnx"),
            onnx_fixture::mean_of_channels(32, 32, 0.5, 0.5),
        )
        .unwrap();
        let error = run(&registry, block()).unwrap_err().to_string();
        assert!(error.contains("hash"), "{error}");
    }
}
