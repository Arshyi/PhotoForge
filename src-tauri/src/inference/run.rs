//! Running an installed model over one layer's pixels, for the interface.
//!
//! [`runtime`](super::runtime) knows how to run a model over an image. This module
//! decides whether that may happen: which models can be run at all, whether the
//! input, the working memory and the result fit the budget, whether the file is
//! still the one that was installed, and how a long run is watched and stopped.
//! It holds no lock and touches no document, so the caller can run it on a worker.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use serde::Serialize;

use super::model::{Capability, ModelDescriptor};
use super::ModelRegistry;
use crate::error::AppError;
use crate::pixel::PixelBuffer;

/// The one run that may be in progress, as the interface sees it.
///
/// A model run takes the CPU job gate and can take minutes, so there is one at a
/// time: a second is refused rather than queued behind the first.
#[derive(Debug, Default)]
pub struct RunState {
    running: AtomicBool,
    cancel: AtomicBool,
    done: AtomicU32,
    total: AtomicU32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunProgress {
    pub running: bool,
    pub tiles_done: u32,
    pub tiles_total: u32,
}

impl RunState {
    /// Claims the slot until the returned claim is dropped.
    pub fn claim(self: &Arc<Self>) -> Result<RunClaim, AppError> {
        self.running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| {
                AppError::InvalidOperation(
                    "a model is already running; wait for it or cancel it".into(),
                )
            })?;
        self.cancel.store(false, Ordering::Release);
        self.done.store(0, Ordering::Release);
        self.total.store(0, Ordering::Release);
        Ok(RunClaim(Arc::clone(self)))
    }

    /// Asks the run in progress to stop before its next tile.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    /// Whether the last claimed run was asked to stop, which it may have been too
    /// late for the runtime to notice.
    pub fn cancel_requested(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    pub fn progress(&self) -> RunProgress {
        RunProgress {
            running: self.running.load(Ordering::Acquire),
            tiles_done: self.done.load(Ordering::Acquire),
            tiles_total: self.total.load(Ordering::Acquire),
        }
    }
}

/// Holds the run slot; releases it however the run ends.
#[derive(Debug)]
pub struct RunClaim(Arc<RunState>);

impl RunClaim {
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.0.cancel
    }

    pub fn report(&self, done: u32, total: u32) {
        self.0.total.store(total, Ordering::Release);
        self.0.done.store(done, Ordering::Release);
    }
}

impl Drop for RunClaim {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::Release);
    }
}

/// Why this model cannot be run from the interface, if it cannot.
///
/// This runs a model that takes a picture in and gives a picture out. A
/// segmentation model gives a mask, which [`segment`](super::segment) handles,
/// and an inpainting model needs one as input; neither is that.
pub fn refusal(descriptor: &ModelDescriptor) -> Option<&'static str> {
    match descriptor.capability {
        Capability::Segmentation => {
            return Some("A selection model is run with Select subject, in the Selections panel.")
        }
        Capability::Inpainting => return Some("Inpainting models cannot be run yet."),
        _ => {}
    }
    if descriptor.input_channels != 3 || descriptor.output_channels != 3 {
        return Some("Only models that take and return three colour channels can be run yet.");
    }
    None
}

/// What a run may use, measured by the caller before it starts.
#[derive(Debug, Clone, Copy)]
pub struct RunRoom {
    /// The most one job may peak at, less what the session already holds.
    pub job_bytes: u64,
    /// What is left in the layer store for the result.
    pub store_bytes: u64,
}

impl RunRoom {
    /// The room left when the session already holds `held` bytes of layer pixels.
    pub fn with_held(held: u64) -> Self {
        Self {
            job_bytes: crate::resources::max_job_bytes().saturating_sub(held),
            store_bytes: crate::resources::max_store_bytes().saturating_sub(held),
        }
    }
}

/// Runs the installed model `model_id` over `source`.
///
/// The result has the source's kind of pixel (8-bit or linear float) and is the
/// model's `scale` times larger on each side. Everything that can be refused is
/// refused before the model file is read, so a run that cannot finish does not
/// start. `progress` is told the tiles done and the tiles there are.
#[cfg(feature = "inference")]
pub fn run_on_pixels(
    registry: &ModelRegistry,
    model_id: &str,
    source: &PixelBuffer,
    room: RunRoom,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<PixelBuffer, AppError> {
    use crate::color::FloatImage;

    let descriptor = registry.get(model_id).ok_or_else(|| {
        AppError::InvalidOperation(format!("no model with the id {model_id} is installed"))
    })?;
    if let Some(reason) = refusal(&descriptor) {
        return Err(AppError::InvalidOperation(reason.into()));
    }

    let (width, height) = source.dimensions();
    let out_width = width
        .checked_mul(descriptor.scale)
        .ok_or(AppError::OutOfMemoryRisk)?;
    let out_height = height
        .checked_mul(descriptor.scale)
        .ok_or(AppError::OutOfMemoryRisk)?;
    crate::layers::validate_dimensions(out_width, out_height)?;

    let eight_bit = matches!(source, PixelBuffer::EncodedSrgba8(_));
    let in_pixels = u64::from(width) * u64::from(height);
    let out_pixels = u64::from(out_width) * u64::from(out_height);
    let stored = out_pixels * if eight_bit { 4 } else { 16 };
    if stored > room.store_bytes {
        return Err(AppError::ResourceBudget {
            required: stored,
            limit: room.store_bytes,
        });
    }
    // An 8-bit layer is held twice over while it runs: a float copy goes in, and
    // the float result is turned back into bytes.
    let conversions = if eight_bit {
        in_pixels * 16 + out_pixels * 4
    } else {
        0
    };
    let working = descriptor.run_working_bytes(width, height)?;
    let available = room.job_bytes.saturating_sub(conversions);
    if working > available {
        return Err(AppError::ResourceBudget {
            required: working.saturating_add(conversions),
            limit: room.job_bytes,
        });
    }

    // Hashes the file again: the result must come from the bytes that were installed.
    let (path, descriptor) = registry.resolve_file(model_id)?;
    crate::image_processing::high_precision::check_cancel(Some(cancel))?;
    let model = super::runtime::load(&path, descriptor)?;
    let input = match source {
        PixelBuffer::EncodedSrgba8(image) => Arc::new(FloatImage::from_rgba8(image)?),
        PixelBuffer::LinearRgbaF32(image) => Arc::clone(image),
    };
    let output = model.run_image_reporting(&input, Some(cancel), available, progress)?;
    Ok(if eight_bit {
        output.to_rgba8().into()
    } else {
        output.into()
    })
}

/// A build without a runtime says so rather than pretending to run.
#[cfg(not(feature = "inference"))]
pub fn run_on_pixels(
    _registry: &ModelRegistry,
    _model_id: &str,
    _source: &PixelBuffer,
    _room: RunRoom,
    _cancel: &AtomicBool,
    _progress: &mut dyn FnMut(u32, u32),
) -> Result<PixelBuffer, AppError> {
    Err(AppError::InvalidOperation(
        "this build has no inference runtime compiled in".into(),
    ))
}

#[cfg(all(test, feature = "inference"))]
mod tests {
    use super::super::model::{ModelColorSpace, ModelFormat, Normalization};
    use super::super::onnx_fixture;
    use super::*;
    use crate::color::{FloatImage, FloatRgba};
    use image::{Rgba, RgbaImage};

    fn descriptor(id: &str, capability: Capability, channels: u32) -> ModelDescriptor {
        ModelDescriptor {
            id: id.into(),
            name: "Fixture".into(),
            version: "1".into(),
            architecture: "test".into(),
            capability,
            format: ModelFormat::Onnx,
            color_space: ModelColorSpace::LinearSrgb,
            normalization: Normalization::UnitRange,
            preprocessing: None,
            input_channels: channels,
            output_channels: channels,
            scale: 1,
            tile_size: 32,
            tile_overlap: 4,
            file_bytes: 0,
            sha256: String::new(),
            license: "authored for tests".into(),
            source: "authored for tests".into(),
        }
    }

    /// A store holding one model that computes `y = x * 0.5 + 0.25`.
    fn store(capability: Capability, channels: u32) -> (tempfile::TempDir, ModelRegistry) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("source.onnx");
        std::fs::write(&file, onnx_fixture::scale_and_offset(32, 32, 0.5, 0.25)).unwrap();
        let registry = ModelRegistry::new(folder.path().join("store"));
        registry
            .import(&file, descriptor("half", capability, channels))
            .unwrap();
        (folder, registry)
    }

    const ROOM: RunRoom = RunRoom {
        job_bytes: 1 << 30,
        store_bytes: 1 << 30,
    };

    fn float_source(width: u32, height: u32) -> PixelBuffer {
        FloatImage::blank(width, height, FloatRgba::new(0.2, 0.4, 0.8, 0.5))
            .unwrap()
            .into()
    }

    fn run(
        registry: &ModelRegistry,
        source: &PixelBuffer,
        room: RunRoom,
    ) -> Result<PixelBuffer, AppError> {
        run_on_pixels(
            registry,
            "half",
            source,
            room,
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
    }

    #[test]
    fn a_float_layer_stays_float_and_reports_every_tile() {
        let (_folder, registry) = store(Capability::Denoise, 3);
        let mut seen = Vec::new();
        // 70 x 40 with 32-pixel tiles 28 apart: origins 0, 28, 38 across and 0, 8 down.
        let result = run_on_pixels(
            &registry,
            "half",
            &float_source(70, 40),
            ROOM,
            &AtomicBool::new(false),
            &mut |done, total| seen.push((done, total)),
        )
        .unwrap();
        let PixelBuffer::LinearRgbaF32(image) = result else {
            panic!("a float layer came back as 8-bit");
        };
        assert_eq!(image.dimensions(), (70, 40));
        let pixel = image.get(35, 20).unwrap();
        assert!((pixel.red - 0.35).abs() < 1e-5, "red {}", pixel.red);
        assert!((pixel.blue - 0.65).abs() < 1e-5, "blue {}", pixel.blue);
        assert!((pixel.alpha - 0.5).abs() < 1e-6);
        assert_eq!(
            seen,
            (0..=6).map(|done| (done, 6)).collect::<Vec<_>>(),
            "progress starts at none of six and counts each"
        );
    }

    #[test]
    fn an_8_bit_layer_stays_8_bit() {
        let (_folder, registry) = store(Capability::Denoise, 3);
        let source: PixelBuffer = RgbaImage::from_pixel(8, 8, Rgba([0, 128, 255, 200])).into();
        let PixelBuffer::EncodedSrgba8(image) = run(&registry, &source, ROOM).unwrap() else {
            panic!("an 8-bit layer came back as float");
        };
        // The fixture works in linear light: decode, halve, add a quarter, encode.
        let expected = |byte: u8| {
            let linear = crate::color::srgb_decode(f32::from(byte) / 255.0) * 0.5 + 0.25;
            (crate::color::srgb_encode(linear) * 255.0).round() as u8
        };
        assert_eq!(
            image.get_pixel(3, 3).0,
            [expected(0), expected(128), expected(255), 200]
        );
    }

    #[test]
    fn what_cannot_fit_is_refused_before_the_file_is_read() {
        let (_folder, registry) = store(Capability::Denoise, 3);
        // With the file gone, reaching it would be a different error.
        std::fs::remove_file(registry.directory().join("half.onnx")).unwrap();
        let source = float_source(64, 64);
        let no_store = RunRoom {
            store_bytes: 64 * 64 * 16 - 1,
            ..ROOM
        };
        assert!(matches!(
            run(&registry, &source, no_store),
            Err(AppError::ResourceBudget { .. })
        ));
        let no_job = RunRoom {
            job_bytes: 1024,
            ..ROOM
        };
        assert!(matches!(
            run(&registry, &source, no_job),
            Err(AppError::ResourceBudget { .. })
        ));
    }

    #[test]
    fn a_cancelled_run_stops_between_tiles() {
        let (_folder, registry) = store(Capability::Denoise, 3);
        let cancel = AtomicBool::new(false);
        let mut reports = 0;
        let result = run_on_pixels(
            &registry,
            "half",
            &float_source(96, 96),
            ROOM,
            &cancel,
            &mut |done, _| {
                reports += 1;
                if done == 2 {
                    cancel.store(true, Ordering::Release);
                }
            },
        );
        assert!(matches!(result, Err(AppError::RenderCancelled)));
        assert_eq!(reports, 3, "nothing ran after the cancel: 0, 1, 2");
    }

    #[test]
    fn models_the_runtime_cannot_honour_are_refused() {
        for (capability, channels) in [
            (Capability::Segmentation, 3),
            (Capability::Inpainting, 3),
            (Capability::Denoise, 1),
        ] {
            let (_folder, registry) = store(capability, channels);
            assert!(
                matches!(
                    run(&registry, &float_source(8, 8), ROOM),
                    Err(AppError::InvalidOperation(_))
                ),
                "{capability:?} with {channels} channels was run"
            );
        }
    }

    #[test]
    fn a_file_that_changed_since_import_is_refused() {
        let (_folder, registry) = store(Capability::Denoise, 3);
        std::fs::write(
            registry.directory().join("half.onnx"),
            onnx_fixture::scale_and_offset(32, 32, 1.0, 0.0),
        )
        .unwrap();
        let error = run(&registry, &float_source(8, 8), ROOM).unwrap_err();
        assert!(error.to_string().contains("hash"), "{error}");
    }

    #[test]
    fn only_one_run_holds_the_slot_and_it_is_released() {
        let state = Arc::new(RunState::default());
        let claim = state.claim().unwrap();
        assert!(state.claim().is_err());
        claim.report(2, 5);
        state.cancel();
        assert!(claim.cancel_flag().load(Ordering::Acquire));
        assert_eq!(
            state.progress(),
            RunProgress {
                running: true,
                tiles_done: 2,
                tiles_total: 5
            }
        );
        drop(claim);
        assert!(!state.progress().running);
        let again = state.claim().unwrap();
        assert!(
            !again.cancel_flag().load(Ordering::Acquire),
            "a new run must not start already cancelled"
        );
        assert_eq!(state.progress().tiles_total, 0);
    }
}
