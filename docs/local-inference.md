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

**One published model has been tried**, a 4x upscaler
([results below](#a-published-model-tried)). None ships and the application
downloads none. The other capabilities are architecturally supported; whether a
particular published model works is a question only its user can answer by
importing it.

| Capability | Architecture | Model shipped | Tested with a production model |
| --- | --- | --- | --- |
| Super resolution | Supported, integer scale from the descriptor | No | One, [below](#a-published-model-tried) |
| Denoise | Supported | No | No |
| Deblur | Supported | No | No |
| Artifact removal | Supported | No | No |
| Segmentation | Declared; would produce a mask, not pixels | No | No |
| Face restoration | Declared | No | No |
| Inpainting | Declared; deliberately not implemented in Phase 12 | No | No |

## How an image reaches a model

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

Each installed model can then be run on the selected pixel layer:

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

- The model must take and return three colour channels. **Segmentation and inpainting models can
  be installed but not run**: one produces a mask and the other needs one.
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
