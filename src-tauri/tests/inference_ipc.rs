//! Running an installed model through the real command boundary: the names, the arguments the
//! interface sends, what comes back, and what is left alone when a run cannot happen.
//!
//! The model is one the test authors itself (`y = x * 0.5 + 0.25` in linear light), installed
//! into a temporary store: the person's own model folder is never read or written.
#![cfg(feature = "inference")]

use image::{Rgba, RgbaImage};
use photoforge_lib::application::AppState;
use photoforge_lib::color::{srgb_decode, srgb_encode};
use photoforge_lib::inference::{onnx_fixture, ModelRegistry};
use photoforge_lib::layers::{
    BlendMode, Layer, LayerContent, LayerDocument, LayerMetadata, LayerTransform,
};
use photoforge_lib::mask::{MaskBitmap, MaskSnapshot};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};

struct Harness {
    webview: WebviewWindow<MockRuntime>,
    app: tauri::App<MockRuntime>,
    folder: tempfile::TempDir,
}

impl Harness {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let state = AppState {
            models: Arc::new(ModelRegistry::new(folder.path().join("models"))),
            ..AppState::default()
        };
        let app = photoforge_lib::register_inference_commands(mock_builder())
            .manage(state)
            .build(mock_context(noop_assets()))
            .expect("mock application");
        let webview = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview");
        Self {
            webview,
            app,
            folder,
        }
    }

    fn call(&self, cmd: &str, body: Value) -> Result<Value, Value> {
        let response = tauri::test::get_ipc_response(
            &self.webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "http://tauri.localhost".parse().unwrap(),
                body: body.into(),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        );
        match response {
            Ok(payload) => Ok(payload.deserialize().expect("response is JSON")),
            Err(error) => Err(error),
        }
    }

    fn picture(&self, name: &str, colour: [u8; 4]) -> String {
        let path = self.folder.path().join(name);
        RgbaImage::from_pixel(40, 24, Rgba(colour))
            .save(&path)
            .unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Opens a picture and holds its pixels as a layer buffer: (document id, pixel id).
    fn open(&self, request_id: u64) -> (u64, String) {
        let path = self.picture("source.png", [0, 128, 255, 255]);
        let opened = self
            .call(
                "open_image",
                json!({ "path": path, "requestId": request_id }),
            )
            .expect("open");
        let layer = self
            .call("import_layer_image", json!({ "path": path }))
            .expect("import layer");
        (
            opened["documentId"].as_u64().expect("document id"),
            layer["pixelId"].as_str().expect("pixel id").to_string(),
        )
    }

    fn install(&self, id: &str, scale: u32, capability: &str) {
        let file = self.folder.path().join(format!("{id}.src.onnx"));
        std::fs::write(&file, onnx_fixture::scale_and_offset(32, 32, 0.5, 0.25)).unwrap();
        self.call(
            "import_inference_model",
            json!({ "request": {
                "path": file.to_string_lossy(),
                "id": id,
                "name": "Halve and lift",
                "version": "1",
                "architecture": "test",
                "capability": capability,
                "colorSpace": "linearSrgb",
                "normalization": "unitRange",
                "inputChannels": 3,
                "outputChannels": 3,
                "scale": scale,
                "tileSize": 32,
                "tileOverlap": 4,
                "license": "authored for tests",
                "source": "authored for tests"
            }}),
        )
        .expect("install the model");
    }

    fn pixel(&self, pixel_id: &str) -> [u8; 4] {
        let state = self.app.state::<AppState>();
        let store = state.layers.lock().unwrap();
        store.full(pixel_id).expect("buffer").get_pixel(20, 12).0
    }

    fn buffers(&self) -> u64 {
        let state = self.app.state::<AppState>();
        let store = state.layers.lock().unwrap();
        store.total_bytes()
    }
}

fn halved_and_lifted(byte: u8) -> u8 {
    let linear = srgb_decode(f32::from(byte) / 255.0) * 0.5 + 0.25;
    (srgb_encode(linear) * 255.0).round() as u8
}

#[test]
fn a_run_holds_a_new_buffer_with_the_models_result() {
    let harness = Harness::new();
    let (document_id, source) = harness.open(1);
    harness.install("lift", 1, "denoise");

    let result = harness
        .call(
            "run_inference_model",
            json!({ "modelId": "lift", "pixelId": source, "documentId": document_id }),
        )
        .expect("run");

    assert_eq!(
        (result["width"].as_u64(), result["height"].as_u64()),
        (Some(40), Some(24))
    );
    let new_id = result["pixelId"].as_str().unwrap();
    assert_ne!(new_id, source);
    assert_eq!(
        harness.pixel(new_id),
        [
            halved_and_lifted(0),
            halved_and_lifted(128),
            halved_and_lifted(255),
            255
        ]
    );
    // The layer it ran on is untouched.
    assert_eq!(harness.pixel(&source), [0, 128, 255, 255]);
    let progress = harness.call("inference_run_progress", json!({})).unwrap();
    assert_eq!(progress["running"], json!(false));
    assert_eq!(progress["tilesDone"], progress["tilesTotal"]);
    assert_eq!(
        progress["tilesTotal"],
        json!(2),
        "40 x 24 is two 32-pixel tiles"
    );
}

#[test]
fn a_run_for_a_picture_that_is_no_longer_open_holds_nothing() {
    let harness = Harness::new();
    let (document_id, source) = harness.open(1);
    harness.install("lift", 1, "denoise");
    let before = harness.buffers();

    let error = harness
        .call(
            "run_inference_model",
            json!({ "modelId": "lift", "pixelId": source, "documentId": document_id + 1 }),
        )
        .expect_err("a stale document id");
    assert!(error.to_string().contains("another picture"), "{error}");
    assert_eq!(harness.buffers(), before);
}

#[test]
fn an_unknown_model_and_an_unrunnable_one_are_refused() {
    let harness = Harness::new();
    let (document_id, source) = harness.open(1);
    harness.install("seg", 1, "segmentation");
    for model in ["absent", "seg"] {
        harness
            .call(
                "run_inference_model",
                json!({ "modelId": model, "pixelId": source, "documentId": document_id }),
            )
            .expect_err("refused");
    }
    // The slot is free again after a refusal.
    let progress = harness.call("inference_run_progress", json!({})).unwrap();
    assert_eq!(progress["running"], json!(false));
}

#[test]
fn a_result_can_be_opened_as_a_new_document_of_its_own_size() {
    let harness = Harness::new();
    let (document_id, source) = harness.open(1);
    harness.install("lift", 1, "denoise");

    let opened = harness
        .call(
            "open_inference_result",
            json!({
                "modelId": "lift",
                "pixelId": source,
                "documentId": document_id,
                "name": "source (lifted)",
                "requestId": 2
            }),
        )
        .expect("open the result");

    assert_eq!(opened["isCurrent"], json!(true));
    assert_eq!(
        (
            opened["canvasWidth"].as_u64(),
            opened["canvasHeight"].as_u64()
        ),
        (Some(40), Some(24))
    );
    assert_ne!(opened["documentId"].as_u64(), Some(document_id));
    assert_eq!(opened["metadata"]["filename"], json!("source (lifted)"));
    let layers = opened["document"]["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(
        harness.pixel(layers[0]["content"]["pixelId"].as_str().unwrap())[1],
        halved_and_lifted(128)
    );
}

#[test]
fn an_upscaled_result_is_a_document_of_the_larger_size() {
    let harness = Harness::new();
    let (document_id, source) = harness.open(1);
    let file = harness.folder.path().join("double.src.onnx");
    std::fs::write(&file, onnx_fixture::nearest_upscale(32, 32, 2)).unwrap();
    harness
        .call(
            "import_inference_model",
            json!({ "request": {
                "path": file.to_string_lossy(),
                "id": "double",
                "name": "Double",
                "version": "1",
                "architecture": "test",
                "capability": "superResolution",
                "colorSpace": "encodedSrgb",
                "normalization": "unitRange",
                "inputChannels": 3,
                "outputChannels": 3,
                "scale": 2,
                "tileSize": 32,
                "tileOverlap": 4,
                "license": "",
                "source": ""
            }}),
        )
        .expect("install the upscaler");

    let opened = harness
        .call(
            "open_inference_result",
            json!({
                "modelId": "double",
                "pixelId": source,
                "documentId": document_id,
                "name": "source (2x)",
                "requestId": 2
            }),
        )
        .expect("open the result");

    assert_eq!(
        (
            opened["canvasWidth"].as_u64(),
            opened["canvasHeight"].as_u64()
        ),
        (Some(80), Some(48))
    );
    let pixel_id = opened["document"]["layers"][0]["content"]["pixelId"]
        .as_str()
        .unwrap()
        .to_string();
    let state = harness.app.state::<AppState>();
    let store = state.layers.lock().unwrap();
    let result = store.full(&pixel_id).expect("buffer");
    assert_eq!(result.dimensions(), (80, 48));
    // Every pixel of a flat picture stays that colour, across the tile seams too.
    assert!(result.pixels().all(|pixel| pixel.0 == [0, 128, 255, 255]));
}

#[test]
fn a_refused_run_leaves_the_open_document_as_it_was() {
    let harness = Harness::new();
    let (document_id, source) = harness.open(1);
    harness.install("seg", 1, "segmentation");
    harness
        .call(
            "open_inference_result",
            json!({
                "modelId": "seg",
                "pixelId": source,
                "documentId": document_id,
                "name": "never",
                "requestId": 2
            }),
        )
        .expect_err("refused");
    // Still the same document, and its buffer is still there.
    assert_eq!(harness.pixel(&source), [0, 128, 255, 255]);
    harness.install("lift", 1, "denoise");
    harness
        .call(
            "run_inference_model",
            json!({ "modelId": "lift", "pixelId": source, "documentId": document_id }),
        )
        .expect("the first document is still the open one");
}

/// An 80 × 48 black picture with a white block, so neither side is the other.
/// Returns its path.
fn scene(harness: &Harness, name: &str, block_x: std::ops::Range<u32>) -> String {
    let path = harness.folder.path().join(name);
    RgbaImage::from_fn(80, 48, |x, y| {
        if block_x.contains(&x) && (8..32).contains(&y) {
            Rgba([255, 255, 255, 255])
        } else {
            Rgba([0, 0, 0, 255])
        }
    })
    .save(&path)
    .unwrap();
    path.to_string_lossy().into_owned()
}

/// Installs a selection model that answers with the mean of the channels.
fn install_selection(harness: &Harness, id: &str, preprocessing: Option<&str>) {
    let file = harness.folder.path().join(format!("{id}.src.onnx"));
    std::fs::write(&file, onnx_fixture::mean_of_channels(32, 32, 1.0, 0.0)).unwrap();
    let mut request = json!({
        "path": file.to_string_lossy(),
        "id": id,
        "name": "Bright parts",
        "version": "1",
        "architecture": "test",
        "capability": "segmentation",
        "colorSpace": "encodedSrgb",
        "normalization": "unitRange",
        "inputChannels": 3,
        "outputChannels": 1,
        "scale": 1,
        "tileSize": 32,
        "tileOverlap": 0,
        "license": "",
        "source": ""
    });
    if let Some(preprocessing) = preprocessing {
        request["preprocessing"] = json!(preprocessing);
    }
    harness
        .call("import_inference_model", json!({ "request": request }))
        .expect("install the selection model");
}

/// Opens the scene with its block on the right: (document id, background pixel id).
fn open_scene(harness: &Harness) -> (u64, String) {
    let path = scene(harness, "scene.png", 40..70);
    let opened = harness
        .call("open_image", json!({ "path": path, "requestId": 1 }))
        .expect("open");
    (
        opened["documentId"].as_u64().expect("document id"),
        opened["backgroundPixelId"]
            .as_str()
            .expect("background")
            .to_string(),
    )
}

/// What a `select_subject` call sends when nothing else is asked of it.
fn selection_request(document_id: u64, request_id: u64) -> Value {
    json!({
        "modelId": "bright",
        "mode": "replace",
        "base": null,
        "operations": [],
        "layerDocument": null,
        "documentId": document_id,
        "requestId": request_id
    })
}

fn select(harness: &Harness, request: Value) -> MaskBitmap {
    let result = harness.call("select_subject", request).expect("select");
    assert_eq!(result["isCurrent"], json!(true));
    serde_json::from_value::<MaskSnapshot>(result["mask"].clone())
        .expect("a mask")
        .decode()
        .expect("readable")
}

fn at(mask: &MaskBitmap, x: u32, y: u32) -> u8 {
    mask.coverage()[(y * mask.width() + x) as usize]
}

#[track_caller]
fn assert_selected(mask: &MaskBitmap, x: u32, y: u32, wanted: bool) {
    let found = at(mask, x, y);
    if wanted {
        assert!(found > 240, "{x},{y} should be selected and is {found}");
    } else {
        assert!(found < 15, "{x},{y} should be clear and is {found}");
    }
}

#[test]
fn select_subject_returns_a_mask_of_the_subject_the_size_of_the_picture() {
    let harness = Harness::new();
    let (document_id, _) = open_scene(&harness);
    install_selection(&harness, "bright", Some("none"));
    let buffers = harness.buffers();

    let mask = select(&harness, selection_request(document_id, 10));

    assert_eq!((mask.width(), mask.height()), (80, 48));
    assert_selected(&mask, 55, 20, true);
    assert_selected(&mask, 25, 20, false);
    assert_selected(&mask, 55, 42, false);
    // A selection, not a change to any picture.
    assert_eq!(harness.buffers(), buffers);
    let progress = harness.call("inference_run_progress", json!({})).unwrap();
    assert_eq!(progress["running"], json!(false));
}

#[test]
fn the_model_sees_the_picture_with_its_adjustments_and_geometry() {
    let harness = Harness::new();
    let (document_id, _) = open_scene(&harness);
    install_selection(&harness, "bright", Some("none"));

    // Mirrored, the block is on the left, and the mask with it.
    let mut request = selection_request(document_id, 10);
    request["operations"] = json!([{ "type": "reflect_horizontal" }]);
    let mask = select(&harness, request);
    assert_selected(&mask, 25, 20, true);
    assert_selected(&mask, 55, 20, false);

    // Turned a quarter, the mask has the turned picture's size.
    let mut request = selection_request(document_id, 11);
    request["operations"] = json!([{ "type": "rotate", "degrees": 90 }]);
    let mask = select(&harness, request);
    assert_eq!((mask.width(), mask.height()), (48, 80));

    // Brightened by half, the black ground is half grey, and the model says so.
    let mut request = selection_request(document_id, 12);
    request["operations"] = json!([{ "type": "brightness", "amount": 0.5 }]);
    let mask = select(&harness, request);
    assert_selected(&mask, 55, 20, true);
    assert!(
        (120..=136).contains(&at(&mask, 10, 40)),
        "{}",
        at(&mask, 10, 40)
    );
}

#[test]
fn the_model_sees_only_the_layers_that_are_visible() {
    let harness = Harness::new();
    let (document_id, background) = open_scene(&harness);
    install_selection(&harness, "bright", Some("none"));
    // A second layer over the first, with its block on the left instead.
    let above = harness
        .call(
            "import_layer_image",
            json!({ "path": scene(&harness, "above.png", 10..40) }),
        )
        .expect("a second layer")["pixelId"]
        .as_str()
        .unwrap()
        .to_string();
    let layer = |id: &str, pixel_id: &str, visible: bool| Layer {
        id: id.into(),
        name: id.into(),
        visible,
        locked: false,
        opacity: 1.0,
        blend_mode: BlendMode::Normal,
        transform: LayerTransform::default(),
        mask: None,
        collapsed: false,
        clipped: false,
        metadata: LayerMetadata::default(),
        raw: None,
        origin: None,
        content: LayerContent::Pixel {
            pixel_id: pixel_id.into(),
            width: 80,
            height: 48,
        },
    };
    for (request_id, above_visible, block_on_the_left) in [(10, true, true), (11, false, false)] {
        let document = LayerDocument {
            schema_version: photoforge_lib::layers::LAYER_SCHEMA_VERSION,
            precision: Default::default(),
            canvas_width: 80,
            canvas_height: 48,
            layers: vec![
                layer("below", &background, true),
                layer("above", &above, above_visible),
            ],
            smart_sources: Default::default(),
            active_layer_id: Some("below".into()),
        };
        let mut request = selection_request(document_id, request_id);
        request["layerDocument"] = serde_json::to_value(document).unwrap();
        let mask = select(&harness, request);
        assert_selected(&mask, 25, 20, block_on_the_left);
        assert_selected(&mask, 55, 20, !block_on_the_left);
    }
}

#[test]
fn the_subject_is_combined_with_the_selection_already_there() {
    let harness = Harness::new();
    let (document_id, _) = open_scene(&harness);
    install_selection(&harness, "bright", Some("none"));
    // Columns 55 to 79 are selected already: half the block, and ground beyond it.
    let existing = MaskSnapshot::encode(
        &MaskBitmap::from_coverage(
            80,
            48,
            (0..80 * 48)
                .map(|index| if index % 80 >= 55 { 255 } else { 0 })
                .collect(),
        )
        .unwrap(),
    );
    // What is left selected in: the block's left half, its right half, the
    // ground inside the old selection, and the ground outside both.
    for (request_id, mode, wanted) in [
        (10, "replace", [true, true, false, false]),
        (11, "add", [true, true, true, false]),
        (12, "subtract", [false, false, true, false]),
        (13, "intersect", [false, true, false, false]),
    ] {
        let mut request = selection_request(document_id, request_id);
        request["mode"] = json!(mode);
        request["base"] = serde_json::to_value(&existing).unwrap();
        let mask = select(&harness, request);
        for ((x, y), wanted) in [(46, 20), (62, 20), (76, 20), (10, 20)]
            .into_iter()
            .zip(wanted)
        {
            let found = at(&mask, x, y);
            assert_eq!(found > 127, wanted, "{mode}: {x},{y} is {found}");
        }
    }
}

#[test]
fn a_selection_that_cannot_be_made_says_why_and_leaves_the_model_free() {
    let harness = Harness::new();
    let (document_id, _) = open_scene(&harness);
    install_selection(&harness, "bright", Some("none"));
    install_selection(&harness, "unprepared", None);
    harness.install("lift", 1, "denoise");

    let why = |request: Value| {
        harness
            .call("select_subject", request)
            .expect_err("refused")
            .to_string()
    };
    for (request_id, model, said) in [
        (10, "absent", "no model with the id absent"),
        (11, "lift", "Only a selection model"),
        (12, "unprepared", "add it again"),
    ] {
        let mut request = selection_request(document_id, request_id);
        request["modelId"] = json!(model);
        let error = why(request);
        assert!(error.contains(said), "{model}: {error}");
    }

    // Another document than the open one.
    why(selection_request(document_id + 1, 13));

    // A black picture has no subject.
    let mut request = selection_request(document_id, 14);
    request["operations"] = json!([{ "type": "brightness", "amount": -1.0 }]);
    let error = why(request);
    assert!(error.contains("no subject"), "{error}");

    let progress = harness.call("inference_run_progress", json!({})).unwrap();
    assert_eq!(progress["running"], json!(false));
    select(&harness, selection_request(document_id, 15));
}

#[test]
fn one_model_runs_at_a_time() {
    let harness = Harness::new();
    let (document_id, _) = open_scene(&harness);
    install_selection(&harness, "bright", Some("none"));
    let running = harness.app.state::<AppState>().model_run.clone();
    let claim = running.claim().expect("free");

    let error = harness
        .call("select_subject", selection_request(document_id, 10))
        .expect_err("a model is running")
        .to_string();
    assert!(error.contains("already running"), "{error}");

    drop(claim);
    select(&harness, selection_request(document_id, 11));
}
