# Future directions: candidates beyond the roadmap

Written 2026-11-15 against `release-0.15.2-hardening` at `024caf6`. Companion to
[the roadmap](roadmap.md).

The roadmap's sequence (0.16 to 1.0) is the plan. This page lists what else could make
PhotoForge a more advanced editor, after or alongside that sequence. **Everything here is a
candidate. Nothing is scheduled, promised or claimed**, and the project's rule still applies: no
claim without a run.

How it was assembled: by reading the README, the roadmap and each feature page's stated limits,
and by searching the docs and the source for every capability named below. "Absent" means no
mention was found in either on that date. Confirm against the code before starting any of them.

## Already on the roadmap, so not repeated here

| Version | Theme |
| --- | --- |
| 0.16 | Local semantic selection, object understanding, inpainting, generative restoration |
| 0.17 | GPU renderer parity and CPU/GPU scheduling |
| 0.18 | Colour, print, proofing and HDR; remaining professional gaps |
| 0.19 | Workspace, shortcuts, panels, history; display-scaling and screen-reader matrix |
| 1.0 | Fuzzing, torture tests, crash recovery, accessibility, signing, performance gates |
| Later | Quality assessment, OCR cleanup, super-resolution, old-photo restoration |

## Ten candidates that would change the product most

Ranked by how much each moves PhotoForge from "restoration and enhancement tool" towards
"advanced editor", weighted by how well it fits what is already built.

1. **A pixel brush engine, then clone and heal** ([1](#1-retouching-and-painting)). There is no
   tool today that paints, clones or repairs pixels. This is the largest single gap.
2. **Layer styles and the missing adjustment kinds** ([2](#2-layer-depth)). They were the two
   biggest fidelity losses measured on the 315 real Photoshop files used for Phase 15.1.
3. **Merges: HDR brackets, panoramas, focus stacks** ([4](#4-photographic-development)).
   Deterministic, classical, and a natural use of the scene-linear float pipeline.
4. **A workflow for scanned prints and film** ([5](#5-scanned-prints-and-film)). It extends the
   product's own identity instead of imitating other editors.
5. **Lens and colour data the camera already wrote** ([4](#4-photographic-development)): DNG
   opcode lists and camera profiles, from the same published specification as the decoder.
6. **Local adjustments and better masks** ([2](#2-layer-depth), [4](#4-photographic-development)):
   graduated, radial and range masks, at more than 8 bits.
7. **A native GPU canvas** ([7](#7-canvas-and-engine)). It removes the 8-bit sRGB preview limit
   and is the route to wide-gamut and HDR viewing.
8. **Modern formats and HDR output** ([6](#6-colour-hdr-and-formats)): JPEG XL, AVIF, gain-map
   JPEG.
9. **A command-line renderer** ([8](#8-automation-and-extensibility)). Small, and
   [automation.md](automation.md) already notes the engine was built so one could exist.
10. **Guides, snapping, a pen tool and on-canvas handles** ([2](#2-layer-depth),
    [3](#3-vector-and-text)). Direct manipulation that people expect from an editor.

## Candidates by theme

Effort is a rough guess: **S** is one slice like a 15.x step, **M** is a phase, **L** is more than
one phase.

### 1. Retouching and painting

Today brushes paint selections and masks, with optional pen pressure. No brush engine for pixel
layers, clone stamp, healing, dodge and burn, gradient tool or warp was found.

One thing to check now, independent of any future work: with the editing target set to **Layer**,
the Layers panel says "Painting changes the pixels of" the selected layer. In
`handleSelectionGesture` (`src/App.svelte`) only the Mask target is routed to painting; every
other gesture becomes a selection, and no command that paints pixels was found. If that reading
is right, the sentence promises something the editor does not do yet. A brush engine would make
it true; until then the wording may need to change.

| Candidate | What it adds | Builds on | Effort |
| --- | --- | --- | --- |
| Pixel brush engine | Paint and erase on pixel layers: size, hardness, opacity, flow, spacing, smoothing, pressure | The mask brush and its pressure sampling (7.1), copy-on-write buffers, `place_pixels`, one-undo transactions | L |
| Clone stamp, healing brush | Copy from a sampled source; healing keeps the texture and matches the surrounding tone | Brush engine | M |
| Spot removal and patch | Click away dust, scratches and blemishes | The dust and hot-pixel repairer for detection | M |
| Content-aware fill, classical | Fill a selection from surrounding texture (PatchMatch) | Selections and masks | M to L |
| Dodge, burn, sponge; blur, sharpen and smudge brushes | Local tone and detail by hand | Brush engine | S each |
| Gradient tool, gradient fills, gradient maps | Also unlocks gradient fill layers and the Photoshop Gradient Map adjustment | The shape rasteriser, whose fills are solid colours only today | M |
| Mesh warp and liquify | Free-form geometry | The perspective and lens resampling code | L |

Strokes should be stored as replayable data so painting stays deterministic and testable.

Content-aware fill synthesises pixels. [restoration.md](restoration.md) says today that nothing
fills a region, and the roadmap requires visible labels for reconstructed detail, so this would
be a new, labelled category. It is also the natural front end for 0.16 inpainting: the same tool,
with a model as an optional second engine.

### 2. Layer depth

Today: 26 blend modes, pass-through groups, live clipping, parametric adjustment layers, shapes,
text and smart objects. Layer styles are not carried through Photoshop import or export, and
[psd-import.md](psd-import.md) lists twelve adjustment kinds the importer leaves out.

| Candidate | What it adds | Builds on | Effort |
| --- | --- | --- | --- |
| Layer styles | Drop shadow, stroke, glows, colour and gradient overlays, bevel, as live parametric effects | The compositor and its tile-plus-halo evaluation | L |
| Missing adjustment kinds | The twelve the importer leaves out: Brightness/Contrast, Hue/Saturation, Colour Balance, Posterize, Threshold, Gradient Map, Photoshop's Selective Colour, Channel Mixer, Photo Filter, Black & White, Vibrance, Colour Lookup | The adjustment-layer framework | S each |
| 3D LUT adjustment | Apply, import and export `.cube` files | The linear float pipeline | S to M |
| Filter layers | Any registered filter, built in or from a plugin, as a masked parametric layer | The operation registry; plugin filters with a declared reach | L |
| Fill layers | Solid, gradient and pattern | Gradient work above | S to M |
| Better masks | 16-bit masks, vector masks, luminosity and range masks, a quick-mask mode | The mask engine, which is 8-bit while the renderer is linear float | M |
| Guides, rulers, grid, snapping, align and distribute | Precise layout | Absent beyond the crop overlays | S to M |
| Layer comps, artboards | Several states or canvases in one document | The layer tree | L |

In the Phase 15.1 corpus, layer styles affected the most layers (202), adjustment layers the
second most (about 160), and pixel-less shape and fill layers 49. Closing these improves the
editor and the Photoshop round trip at once.

Filter layers would revisit a deliberate limit: [smart-objects.md](smart-objects.md) rules out
procedural layers so that projects stay deterministic and reviewable. A filter that is registered,
bounded and deterministic may satisfy the intent, but that is a decision to record first.

### 3. Vector and text

Every row is a limit the feature pages already state.

| Candidate | Stated in | Effort |
| --- | --- | --- |
| Pen tool and on-canvas handles | [vector-layers.md](vector-layers.md) | M |
| Boolean operations between shapes | vector-layers.md | M |
| Gradient and pattern fills, dash patterns | vector-layers.md | S to M |
| A real caret, hit-testing and text selection on the canvas | [text-layers.md](text-layers.md) | M |
| OpenType features and variable-font axes | text-layers.md | S to M |
| Text on a path, warped text, vertical writing | text-layers.md | M |
| Paragraph and character styles; fonts embedded in the project | text-layers.md | M |
| PDF export with shapes and text kept as vectors | vector-layers.md | M |

### 4. Photographic development

Today: DNG only, bilinear and Malvar-He-Cutler demosaicing, one camera colour matrix, manual lens
correction. No lens profiles, camera profiles, dehaze or multi-image merge was found.

| Candidate | What it adds | Builds on | Effort |
| --- | --- | --- | --- |
| DNG completeness | DefaultScale, non-square pixels, black level from masked photosites | Branches already exist for two of these | S |
| DNG opcode lists | Lens distortion, vignetting and gain-map corrections that cameras and phones embed | Written from the published DNG specification, like the decoder | M |
| Camera profiles | Hue and saturation maps, look tables, tone curves, two-illuminant interpolation | Same specification | M |
| A stronger demosaic | A gradient-based algorithm, measured against ground truth as Malvar-He-Cutler was | The existing measurement harness | M |
| More RAW formats | Canon CR2 first: it is a TIFF container with lossless JPEG, and PhotoForge reads both | The TIFF reader and the lossless-JPEG decoder | L each |
| Develop tools | Dehaze, highlight reconstruction, defringe, capture sharpening, noise settings by ISO | The scene-linear development path | S to M each |
| Local adjustments | Graduated and radial filters, brushed adjustments limited by tone or colour | Inside and outside mask scopes | M |
| Colour grading | Shadows, midtones and highlights wheels | Curves and HSL | S |
| Settings as data | Copy and paste development settings, presets, snapshots, sidecar files | Source-backed RAW projects | M |
| HDR merge | Bracketed exposures into one scene-linear image | OpenEXR and the float pipeline | L |
| Panorama stitching | Aligned, blended wide images | New alignment code | L |
| Focus stacking; mean and median stacks | Depth of field; noise reduction from several frames | Smart-object source stacks | M to L |

The roadmap records a licensing constraint on formats other than DNG. Decoders written from
public documentation, as the DNG one was, keep the no-third-party-decoder property; the
alternative is to stay with DNG and external conversion. X-Trans and other non-Bayer sensors are
refused by name today because the demosaic implements Bayer only
([raw-development.md](raw-development.md)), so Fujifilm support needs its own demosaic first.

All three merges are classical and deterministic, and none needs a model.

### 5. Scanned prints and film

The README calls PhotoForge a photo restoration and enhancement tool. No scanner support or film
workflow was found. This theme is where the product could be distinctive.

| Candidate | What it adds | Builds on | Effort |
| --- | --- | --- | --- |
| Scanner acquisition | Scan straight into a document through Windows' scanner interface | A new, local-only platform surface | S to M |
| Split a flatbed scan | Find several prints on one scan; crop and straighten each | Auto-crop, listed as a later candidate since Phase 3 | M |
| Film negative conversion | Remove the orange mask and invert each channel from a sampled film base | The linear pipeline and curves | M |
| Descreening | Remove the halftone dots from scans of printed photos | Frequency-domain filtering | M |
| Scratch and tear repair | Detect, then fill | The dust repairer, and the fill tools in section 1 | M |
| Fade and colour-cast restoration | Recover faded dyes | Automatic white balance, curves | S to M |
| Infrared dust channel | Use the infrared scan some film scanners provide to locate dust | The TIFF reader | S to M |
| Calibration from a target chart | Build a correction from a scanned or photographed reference chart | The colour pipeline | M |

### 6. Colour, HDR and formats

Beyond what 0.18 names.

| Candidate | What it adds | Builds on | Effort |
| --- | --- | --- | --- |
| Convert instead of refuse | Open CMYK, Lab, greyscale and indexed sources by converting through their profiles | The Photoshop importer refuses these today (26 of 315 files) | M |
| HDR photo output | Gain-map JPEG, and HDR in AVIF or JPEG XL | The scene-linear data that export currently discards except to OpenEXR | M |
| Modern formats | JPEG XL and AVIF in and out; HEIF read | Format framework | M |
| ACES and OpenColorIO-style transforms | Exchange with visual-effects tools | The OpenEXR path | M to L |
| Gamut warning, colour-vision simulation | Proofing aids | With 0.18 soft proofing | S |

Evaluate pure-Rust codecs first, following the precedent set when tract was chosen for having no
native library. HEIF's usual codec carries patent licensing.

### 7. Canvas and engine

Beyond what 0.17 names.

| Candidate | What it adds | Why | Effort |
| --- | --- | --- | --- |
| Native GPU canvas | Draw the image directly with the GPU | The README states the preview is 8-bit sRGB and that WebView2 controls presentation. This removes that limit and enables 10-bit, wide-gamut and HDR viewing. | L |
| Image pyramid and viewport-driven rendering | Sharp at any zoom, fast when zoomed out | Previews come from a cached copy capped at 1600 pixels | M to L |
| Out-of-core tiles | Documents larger than the memory budget | Explicitly not offered today ([oversized-images.md](oversized-images.md)) | L |
| Persistent GPU tile cache with a memory budget | Reuse between frames | Named as missing in [gpu-rendering.md](gpu-rendering.md) | M |
| Incremental layer-tree updates | Send changes, not the whole tree, on each edit | Phase 15.0 measured the engine at 1.5 to 12 ms for 50 to 400 layers, but the full round trip at 5 to 406 ms in a debug build. The cause was not isolated and a release build was not measured. | S to measure |
| SIMD kernels | Faster CPU paths, with the scalar code kept as the reference | The CPU renderer is authoritative | M |

### 8. Automation and extensibility

| Candidate | What it adds | Builds on | Effort |
| --- | --- | --- | --- |
| Command-line renderer | Render and export projects, run workflows and batches without the window | The operation registry and evaluator | S to M |
| Watch folders and an export queue | Process files as they arrive | Batch processing | S to M |
| Data-driven batches | Rows of a table fill text layers and linked smart objects | Text layers, smart objects, batch | M |
| Macro variables and bounded loops | More expressive macros, still without scripting | The macro evaluator, which allows one condition per step today | M |
| Plugin development kit | A template, a test harness and reference plugins | The WebAssembly runtime | M |
| Signed plugin packages and a local trust list | Know who made a plugin | Plugins are unsigned today | M |

### 9. Local AI

Beyond 0.16 and the roadmap's later list, under the same rule: models are supplied by the person,
never bundled or downloaded.

| Candidate | What it adds | Note | Effort |
| --- | --- | --- | --- |
| Matting model | Hair-quality cut-outs feeding Refine Selection | The comparison dialog and edge decontamination already exist | M |
| Depth estimation | Depth masks, lens blur, depth-aware adjustments | Output is a mask, which the editor already understands | M |
| GPU inference | Practical speed for larger models | tract is CPU-only and was chosen for having no native library. A pure-Rust GPU runtime keeps that property; ONNX Runtime does not. Needs a decision record. | L |
| Language to layers | "Select the sky and warm it" | The planner emits registry operations plus a named request for a semantic mask, which a local vision model resolves. The text model still never sees pixels, so the Ollama boundary holds. | M |
| Label what was generated | A standard metadata field on export when generative tools touched the image; signed provenance later | Metadata handling exists. Signed provenance needs an identity the project does not have yet. | S |

### 10. Organising photos

A folder browser with thumbnails, ratings, labels and keywords stored in sidecar files, search by
metadata, a compare view for culling, and virtual copies. Effort L.

This changes what PhotoForge is, from an editor of one document to a manager of a collection. It
should be a deliberate product decision, not a feature that arrives by accumulation.

### 11. Interchange

| Candidate | What it adds | Effort |
| --- | --- | --- |
| OpenRaster in and out | Layered exchange with GIMP, Krita and MyPaint through a simple open format | S to M |
| Photoshop fidelity | Styles, text, shapes and smart objects carried as themselves (see themes 2 and 3) | L |
| Open the written files in Photoshop itself | Written PSD files have been read back by this program and an independent parser only | Acceptance, not code |
| GIMP and Krita native files, read only | Convenience | L, low priority |

### 12. Product and platform

| Candidate | Note | Effort |
| --- | --- | --- |
| Named history snapshots and branching | [project-format.md](project-format.md) does not mention history, so it appears not to be saved with a project. **Verify** first. | M |
| Localisation | No translation layer was found; interface text would need extracting | M |
| Update check on request | One signed manifest fetched only when the person asks. [plugin-package.md](plugin-package.md) states there is no update check of any kind today. | S |
| Package-manager and store listings | After signing, which is a 1.0 decision | S |
| File thumbnails in Explorer | Needs a native shell extension, which cuts against the project's caution about native components | M |
| Windows on ARM build; pen tilt and rotation | | S to M |
| macOS and Linux | The recorded decision is Windows only, with WebView2 and the clipboard not abstracted. The framework is cross-platform; the cost is those layers plus a full acceptance matrix for each system. | L |
| Choose a licence | None is selected. It blocks outside contributions and clear terms for redistribution. | A decision |

## What should stay out

These would contradict decisions the roadmap records:

- Cloud processing, telemetry or remote logging.
- Models shipped in the installer or downloaded automatically.
- Native plugin libraries or script execution.
- Generated or reconstructed content without a visible label.
- Updates or downloads that happen without being asked for.

## Choosing among them

**Order by dependency.**

- The brush engine comes before clone, heal, dodge and burn.
- Gradients come before gradient maps and fill layers.
- Fill tools come before scratch repair.
- 0.17 comes before the native canvas and before filter layers at interactive speed.
- 0.18 comes before HDR output.

**Rank by the roadmap's principles**, in its order: correctness, image fidelity, non-destructive
editing, security and privacy, capability, performance, interface, storage. A candidate that
cannot be made deterministic and bounded does not fit, however useful.

**Prefer candidates that close a measured gap.** Layer styles and adjustment kinds have numbers
behind them from the 315-file corpus. Most others here do not yet.

## Evidence each would need

In keeping with the phase results pages, a candidate is done when there is:

- An independent oracle or reference to compare against, named before the work starts.
- A corpus of real files where the feature touches a file format.
- Mutation checks showing the tests fail when the behaviour is broken.
- A run in the packaged window, not only unit tests.
- A written list of what is still not done.
