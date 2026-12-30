//! Select subject with published selection models.
//!
//! No model is committed or downloaded. Point `PHOTOFORGE_SEGMENTATION_MODELS` at a directory
//! holding `u2netp/u2netp.onnx`, `modnet/model.onnx` and `selfie/model.onnx` (the ones present are
//! run), and `PHOTOFORGE_SEGMENTATION_PICTURE` at a photograph of a person, head and shoulders in
//! the middle and background in the top corners. Without both the test does nothing, and says so.
//! With `PHOTOFORGE_SEGMENTATION_DUMP` set, each mask is left there as `<model>.png`.
//!
//! It checks that the person is selected and the corners are not. It does not measure how good the
//! edges are: look at the dumped masks for that.
#![cfg(feature = "inference")]

use photoforge_lib::inference::model::{
    Capability, ModelColorSpace, ModelDescriptor, ModelFormat, Normalization, Preprocessing,
};
use photoforge_lib::inference::run::RunRoom;
use photoforge_lib::inference::{segment, ModelRegistry};
use std::path::PathBuf;
use std::time::Instant;

struct Published {
    id: &'static str,
    file: &'static str,
    preprocessing: Preprocessing,
    normalization: Normalization,
    side: u32,
}

/// Each with the settings the Add model form's presets send.
const MODELS: [Published; 3] = [
    Published {
        id: "u2netp",
        file: "u2netp/u2netp.onnx",
        preprocessing: Preprocessing::ImageNet,
        normalization: Normalization::UnitRange,
        side: 320,
    },
    Published {
        id: "modnet",
        file: "modnet/model.onnx",
        preprocessing: Preprocessing::Plain,
        normalization: Normalization::SignedUnitRange,
        side: 512,
    },
    Published {
        id: "selfie",
        file: "selfie/model.onnx",
        preprocessing: Preprocessing::Plain,
        normalization: Normalization::UnitRange,
        side: 256,
    },
];

#[test]
fn published_models_select_the_person_and_not_the_corners() {
    let (Some(models), Some(picture)) = (
        std::env::var_os("PHOTOFORGE_SEGMENTATION_MODELS").map(PathBuf::from),
        std::env::var_os("PHOTOFORGE_SEGMENTATION_PICTURE").map(PathBuf::from),
    ) else {
        eprintln!("skipped: PHOTOFORGE_SEGMENTATION_MODELS and _PICTURE are not both set");
        return;
    };
    let dump = std::env::var_os("PHOTOFORGE_SEGMENTATION_DUMP").map(PathBuf::from);
    let picture = image::open(&picture).expect("the picture").into_rgba8();
    let (width, height) = picture.dimensions();
    let store = tempfile::tempdir().unwrap();
    let registry = ModelRegistry::new(store.path());

    let mut run = 0;
    for model in &MODELS {
        let file = models.join(model.file);
        if !file.is_file() {
            eprintln!("{}: not there, not run", model.id);
            continue;
        }
        registry
            .import(
                &file,
                ModelDescriptor {
                    id: model.id.into(),
                    name: model.id.into(),
                    version: "1".into(),
                    architecture: "published".into(),
                    capability: Capability::Segmentation,
                    format: ModelFormat::Onnx,
                    color_space: ModelColorSpace::EncodedSrgb,
                    normalization: model.normalization,
                    preprocessing: Some(model.preprocessing),
                    input_channels: 3,
                    output_channels: 1,
                    scale: 1,
                    tile_size: model.side,
                    tile_overlap: 0,
                    file_bytes: 0,
                    sha256: String::new(),
                    license: String::new(),
                    source: String::new(),
                },
            )
            .expect("import");
        let room = RunRoom::with_held(0);
        let started = Instant::now();
        let mask = segment::select(&registry, model.id, picture.clone(), room, &|| Ok(()))
            .unwrap_or_else(|error| panic!("{}: {error}", model.id));
        let seconds = started.elapsed().as_secs_f64();
        assert_eq!(mask.dimensions(), (width, height), "{}", model.id);
        let at = |x: f32, y: f32| {
            mask.get_pixel((x * width as f32) as u32, (y * height as f32) as u32)
                .0[0]
        };
        let selected = mask.pixels().filter(|pixel| pixel.0[0] > 127).count();
        eprintln!(
            "{}: {seconds:.2} s, {:.1}% of the picture selected",
            model.id,
            100.0 * selected as f64 / f64::from(width * height)
        );
        if let Some(dump) = &dump {
            mask.save(dump.join(format!("{}.png", model.id)))
                .expect("dump the mask");
        }
        for (x, y) in [(0.5, 0.5), (0.5, 0.75)] {
            assert!(
                at(x, y) > 200,
                "{}: the person at {x},{y}: {}",
                model.id,
                at(x, y)
            );
        }
        for (x, y) in [(0.04, 0.04), (0.96, 0.04)] {
            assert!(
                at(x, y) < 55,
                "{}: a corner at {x},{y}: {}",
                model.id,
                at(x, y)
            );
        }
        run += 1;
    }
    assert!(run > 0, "no model was found under {}", models.display());
}
