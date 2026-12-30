# Local inference

PhotoForge can run a neural model you install yourself. It ships none, it
downloads none, and it is a complete editor without one.

## Optional means optional

A normal install has no models. In that state the model registry reports every
capability as unavailable with a reason, the Model Manager says so, and every
restoration tool in PhotoForge still works — they are all deterministic. A
build with neither the `gpu` nor the `inference` feature compiles and passes
its tests.

Two things are optional and reported separately, because they are different
problems with different fixes:

- whether an inference **runtime** is compiled into the build, and
- whether a **model** is installed.

## Runtime selection

Evaluated on evidence, not popularity, reviewed 2026-09-05.

| Candidate | Version | Licence | Native dependency | Notes |
| --- | --- | --- | --- | --- |
| **tract-onnx** (selected) | 0.23.6 | MIT OR Apache-2.0 | **None — pure Rust** | ONNX and NNEF inference, CPU only. Requires Rust 1.91. |
| ort | 2.0.0-rc.13 | MIT OR Apache-2.0 | ONNX Runtime | No stable release. `download-binaries` is in its default feature set, fetching a native runtime at build time. |
| candle | — | MIT OR Apache-2.0 | Optional CUDA | A framework rather than a general model loader; models are described in Rust per architecture. |
| wonnx | — | MIT OR Apache-2.0 | wgpu | GPU-first, less mature ONNX coverage. |

tract was selected because it adds **no native library**. A runtime that ships
DLLs has to be deliberately packaged and can otherwise be picked up from a
developer's PATH, which is exactly the failure mode a reproducible installer
must not have. It also means the CPU claim is unambiguous.

**tract is CPU only.** There is no GPU inference in PhotoForge and none is
claimed. The GPU work in Phase 11 is an unrelated compute path for wide blurs.

The dependency costs 251 crates and raises the crate's minimum Rust to 1.91.

## What runs, and what does not

The runtime is real and exercised end to end by the test suite: a minimal ONNX
model is authored in memory — protobuf written directly, no code generator, no
Python — written to a file, imported through PhotoForge's own import path, and
run over a whole image through the tiling code. It reproduces the graph's
arithmetic exactly.

**Four published models have been tried**: a 4x upscaler
([results below](#a-published-model-tried)) and three selection models
([results below](#three-selection-models-tried)). None ships and the application
downloads none. The other capabilities are architecturally supported; whether a
particular published model works is a question only its user can answer by
importing it.

| Capability | Architecture | Model shipped | Tested with a production model |
| --- | --- | --- | --- |
| Super resolution | Supported, integer scale from the descriptor | No | One, [below](#a-published-model-tried) |
| Denoise | Supported | No | No |
| Deblur | Supported | No | No |
| Artifact removal | Supported | No | No |
| Segmentation | [Select subject](#select-subject): makes a selection, not pixels | No | Three, [below](#three-selection-models-tried) |
| Face restoration | Declared | No | No |
| Inpainting | Declared; deliberately not implemented in Phase 12 | No | No |

## How an image reaches a model

This is for the models that change pixels. A selection model is fed differently: see
[Select subject](#select-subject).

1. **Colour.** The document is linear light. Almost every published imaging
   model was trained on gamma-encoded sRGB, so the conversion is explicit and
   driven by the model's own descriptor. A model that wants linear has to say
   so; nothing is assumed.
2. **Normalisation.** `[0,1]` or `[-1,1]`, from the descriptor.
3. **Tiles.** A 60 MP image is not one tensor. Tiles are the size the descriptor
   declares, overlap by the amount it declares, and are blended on a linear ramp
   so the join is a gradient rather than a line.
4. **Alpha** is carried *around* the model, not through it. An RGB model has no
   opinion about opacity and inventing one would be worse than preserving what
   the document already knows.
5. **Output shape** is checked against what the descriptor promised before a
   single value is read out, so a model that does not scale by the factor it
   claims is refused rather than producing a partly filled image.

## The model store

Models live in one directory PhotoForge owns (`%LOCALAPPDATA%\PhotoForge\inference-models`),
described by a manifest inside it. A stray file there is not a model until it has been imported.
An import and a removal are written so that what is installed is always what the manifest says,
and so that a hostile or merely unlucky input fails closed:

- **The file decides its identity.** Size and SHA-256 come from the bytes, not from the request,
  and they are those of the *installed copy*: the copy is hashed again and compared, so a source
  that changes between being inspected and being copied is refused with nothing left behind.
- **The id is a file name, so it is constrained like one.** Letters, digits, dash, underscore and
  dot; no leading dot; not a Windows device name (`con`, `nul`, `aux`, `prn`, `com1`-`com9`,
  `lpt1`-`lpt9`, with or without an extension); and two ids that differ only in letter case count
  as the same id, because the default Windows file system would store them as one file.
- **One import at a time.** Each hashes and copies up to 512 MB; a second one is refused with a
  message rather than queued, and the slot is released however the first ends. The commands run
  the work on a blocking thread, not on the async executor the other commands share.
- **No half states.** The copy is staged and renamed, the staging file is removed however the
  import ends, a manifest that cannot be written rolls the import back (no entry in memory, no
  orphan file; a file already in the store under that name is not deleted), and a model whose file
  cannot be deleted stays installed instead of being reported removed. Imports and removals
  publish the manifest one at a time, so neither can overwrite the other's change.
- **A run is sized before it is allocated.** A run over a `w` x `h` image needs about 32 bytes
  per *output* pixel plus the tile; `run_working_bytes` computes it with checked arithmetic and
  `run_image` refuses (`OutOfMemoryRisk`) above 4 GiB, because a failed allocation ends the
  process instead of returning an error. `run_image_within` takes a caller's own budget.

## Running a model

**Settings → Diagnostics → Local inference models.** *Add a model…* takes an `.onnx` file on
this machine and asks what the file cannot say: what the model does, its scale factor, its tile
size and overlap, the colour and value range it expects, and where it came from and under what
licence (both optional, shown as "not stated" when empty, and not checked).

A denoise, deblur, artifact removal, face restoration or super resolution model can then be run on
the selected pixel layer:

- **Same size** (denoise, deblur, artifact removal, face restoration): the result is added as a
  layer directly above the one it was made from, with that layer's position, mask, opacity and
  blend mode, and the original is hidden. It is one undo step.
- **Larger** (super resolution): placed in the old canvas the result would be shrunk back, so it
  opens as a new, unsaved document of its own size. The usual question about unsaved changes is
  asked before the run starts, not after it.

While a model runs, a dialog shows the tiles done and has a *Cancel* button (or Escape); the run
stops before its next tile, and a result that was finished anyway is dropped. One model runs at a time. The run is refused before the model file is
read if the result or its working memory would not fit the resource budget, and a result is
dropped if the document changed while it was being made.

### Limits

- A model run on a layer must take and return three colour channels. **Inpainting models can be
  installed but not run**: they need a mask as an input, and nothing gives them one yet.
- The model is fed values from 0 to 1, so **highlights brighter than white in a linear float
  layer are clipped** in the result. The original layer keeps them.
- The model runs on the layer's own pixels, not on the picture with its adjustment layers,
  mask or transform applied, and not on a selection.
- tract is CPU only and runs one tile at a time, so a large picture with a large model is slow.
- The model format does not describe itself. A wrong colour space or value range is not an
  error anybody can detect: it gives a wrong-looking picture.
- A picture smaller than the tile is padded by repeating its last row and column. With the model
  tried below this left blocky artefacts along the right and bottom edges. A picture at least as
  large as the tile on both sides is not padded.
- **One published model has been run.** The automated tests use small graphs they author
  themselves, and no result has been compared with another runtime.

### Select subject

**Selections panel → ✦ Select subject** selects the main subject of the picture with a selection
(segmentation) model you added. No layer changes. The result is a selection like any other: it is
combined with the one already there by the panel's mode (new, add, subtract or intersect), it is one
undo step, and it can be turned into a layer mask as usual. With more than one selection model
installed, a list beside the button chooses.

*Add a model…* with "What it does: Select subject" asks for the model's family and input size. The
file does not say how a picture has to be prepared for it, so the family does:

| Family | Preparation | Value range | Input size filled in |
| --- | --- | --- | --- |
| U²-Net (u2netp, u2net) | ImageNet mean and deviation | 0 to 1 | 320 |
| MODNet (portraits) | none | −1 to 1 | 512 |
| Values 0 to 1 (MediaPipe selfie) | none | 0 to 1 | 256 |

A file that states a fixed input size is refused at another one, with the size it wants.

What the model looks at is **the picture as shown**: the visible layers with their adjustments,
at the canvas size, whatever the selection tools' sampling setting is. That whole picture is
stretched to the model's square input, run through the model once, and the answer is stretched back.

- **Edges are only as fine as the model's input.** On a large photograph a 320-pixel mask is soft.
  A larger input than the model was made for gives a worse selection, not a finer one.
- Where the picture is wholly transparent nothing is selected. Partly transparent parts are shown to
  the model over white.
- If the model's strongest answer is under 0.1, "no subject" is reported and the selection is left as
  it was.
- There is no choosing an object by clicking on it, and no list of objects: one subject mask.
- Of the three models tried, MODNet did best on people near the camera. None of them gave a usable
  selection of a group of small, distant figures
  ([results](select-subject-results.md#five-more-photographs)).
- Layer edits are refused while the model looks. *Cancel* stops before the next step, but the single
  run of the model cannot be interrupted: its answer is thrown away.
- The wrong family gives a wrong or poor mask with no error, since nothing in the file says which it
  is.
- CPU only. The run is refused before the model file is read if 2,560 bytes per input pixel, four
  times the file and 12 bytes per picture pixel do not fit the resource budget. That figure is from
  measuring these models; another architecture could use more. It does not count rendering the
  picture the model looks at, and neither do the other tools that sample the picture: on a
  19.7-megapixel picture the magic wand and Select subject both took PhotoForge's process from
  about 260 MB to 820 MB ([why a render costs that](tiled-rendering.md#what-an-8-bit-source-costs)).

A selection model added by 0.16.0 does not say how to prepare the picture, so it is listed but not
used: remove it and add it again.

### A published model, tried

On 2026-12-29 a release build of `main` (f4c33ea) ran `realesr-general-x4v3`, the small
general-purpose upscaler from [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN)
(BSD-3-Clause). The ONNX file is a third-party conversion from
[jonathanst29/tinier-upscale-models](https://huggingface.co/jonathanst29/tinier-upscale-models)
(4,866,396 bytes, SHA-256
`924ebad6532777303582d4ce7811849b88869231a3ae7093e0f21200249df8d5`); the authors publish PyTorch
files, which PhotoForge refuses.

It was added as *Super resolution*, scale 4, tile 128, overlap 16, ordinary sRGB, 0 to 1, and run
in the window on a separate profile, with the file dialogs answered by the test harness
([`tools/validate`](../tools/validate/README.md)), on an Intel Core i7-12850HX.

| Input | Result | Tiles | Time |
| --- | --- | --- | --- |
| 210 x 184 | 840 x 736 | 4 | about 3 s |
| 225 x 157 | 900 x 628 | 4 | 3.0 s |
| 900 x 628 | 3600 x 2512 | 48 | 34.5 s |

PhotoForge's own process peaked at 413 MB of working set (WebView2's processes not counted). No
command returned an error, the average colour matched the input to within 2 levels and no tile
seam was visible.

**It removes fine detail.** A skin histology section (CC0) and a retina photograph (public
domain) were shrunk to a quarter of their width and height with bicubic resampling, upscaled 4x
and compared with the originals:

| Picture | The model, PSNR | Plain bicubic resize, PSNR |
| --- | --- | --- |
| Skin section | 20.96 dB | 21.57 dB |
| Retina | 33.57 dB | 41.15 dB |

The model's edges look sharper, but many fine blood vessels in the retina are gone and tissue
texture in the skin section is smoothed flat. **Do not use it where detail is evidence**
(microscopy, medical or measurement images). The model is built to remove noise, which is the
likely cause, but without a comparison against another runtime a fault in PhotoForge's engine is
not ruled out.

Not tried: ordinary photographs, which the model is made for; the authors' weaker-denoising
variant; cancelling a run of this model; any other computer.

### Three selection models, tried

On 2026-12-30 a release build ran these in the window, on a separate profile with the file dialogs
answered by the test harness ([`tools/validate`](../tools/validate/README.md)), on an Intel Core
i7-12850HX. None ships with PhotoForge and it downloads none.

| Model | File and source | Bytes | SHA-256 | Licence as published |
| --- | --- | --- | --- | --- |
| u2netp | `u2netp.onnx` from [rembg's v0.0.0 release](https://github.com/danielgatis/rembg/releases/tag/v0.0.0) | 4,574,861 | `309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8` | Apache-2.0 ([U-2-Net](https://github.com/xuebinqin/U-2-Net)) |
| MODNet | `onnx/model.onnx` from [Xenova/modnet](https://huggingface.co/Xenova/modnet) | 25,888,640 | `07c308cf0fc7e6e8b2065a12ed7fc07e1de8febb7dc7839d7b7f15dd66584df9` | Apache-2.0 |
| MediaPipe selfie | `onnx/model.onnx` from [onnx-community/mediapipe_selfie_segmentation](https://huggingface.co/onnx-community/mediapipe_selfie_segmentation) | 462,352 | `3241ac4ad8aa35bdaf33946776db29f7c283a413aa0b0dacb9483594b4531aad` | tagged Apache-2.0 |

The picture was one studio portrait at 512 × 600, and the same picture enlarged to 4096 × 4800
(which adds pixels, not detail). Times are from the click's command to its reply and include
loading the model. Memory is the peak working set of PhotoForge's own process (WebView2's processes
not counted), after the picture had opened and after selecting.

The table is one run of each model on the build that also has the renderer's memory fix
([tiled-rendering.md](tiled-rendering.md#what-an-8-bit-source-costs)). Before that fix the same
selections on the large picture peaked at 3,025 MB.

| Model | Input | 512 × 600 | 4096 × 4800 | Peak, 512 × 600 | Peak, 4096 × 4800 |
| --- | --- | --- | --- | --- | --- |
| u2netp | 320 | 1.1 s | 3.7 s | 48 → 234 MB | 262 → 823 MB |
| MODNet | 512 | 1.3 s | 4.3 s | 48 → 189 MB | 262 → 823 MB |
| Selfie | 256 | 0.2 s | 3.2 s | no rise above 48 MB | 262 → 824 MB |

All three selected the person and left the sky, and were different at the edges. MODNet was the
cleanest. u2netp left the white crown of the hat only partly selected and faint traces of the flag.
The selfie model's edge at the hat was blocky. All three took a small patch of background at the
lower left.

That was one portrait. [Five more photographs](select-subject-results.md#five-more-photographs),
with several people, a whole figure and long hair, show where they fall short.

## What PhotoForge will not do

- **No downloads.** Not on first run, not on first use of a capability, not
  ever. Models are installed by explicit user action from a file already on the
  machine.
- **No Python.** Not required, not invoked, not expected.
- **No shelling out.** No `python.exe`, no external inference binary, no script.
- **No pickle.** `.pt`, `.pth`, `.ckpt`, `.pkl` and friends are refused by name.
  Unpickling executes arbitrary code by design, and the answer is to not support
  the format rather than to try to sanitise it.
- **No network.** Inference is local. Nothing about an image or a model leaves
  the machine.

## The planner is not the runtime

The optional Ollama planner suggests restoration *plans* as text. It never
receives image pixels and it is not an inference provider. The two are separate
architectures and are kept that way. See
[ollama-provider.md](ollama-provider.md) and
[local-ai-privacy.md](local-ai-privacy.md).

## Reproducibility

Classical restoration is deterministic. For a neural result, the model's
SHA-256 is recorded at import and re-checked before use: a model whose bytes
have changed since import is refused rather than silently substituted, so a
result cannot be attributed to a model that is no longer there.

Floating-point inference may vary slightly across runtime versions and CPU
feature sets. PhotoForge does not promise bit-identical output across machines
for a neural operation, and does promise it for classical ones.

See [model-format.md](model-format.md) for what a model must declare.
