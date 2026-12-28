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
