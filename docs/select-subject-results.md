# Select subject with a segmentation model

The second part of 0.16: a segmentation model the user adds now makes a selection. How to use it and
what it cannot do are in [local-inference.md](local-inference.md#select-subject).

Status: **implemented and verified as listed; on branch `select-subject` from `main` (`96cdf6e`),
not merged and not released.** No model is in the repository.

## What changed

* `inference/segment.rs`: the picture stretched to the model's square, one run, the answer
  stretched back to coverage.
* `commands/mask.rs`: `select_subject`, shaped like the magic wand: visible layers and
  adjustments, then the model, then the panel's combine mode. One model runs at a time, shared
  with running a model on a layer.
* The manifest has an optional `preprocessing` field (`none` or `imageNet`), required to run a
  selection model. 0.16.0 ignores a field it does not know; by the code, if it then rewrites the
  manifest the field is lost and the model has to be added again (not tried).
* The manifest is read record by record. Before, one record that did not parse hid every model.
* The *Select subject* button, and model family and input size in *Add a model…*.

Where this departs from the plan it was built from: the input size is filled in by the family, not
read from the file; a file that states another size is refused when run.

## Verification

* **Rust gates** (`scripts/gates.sh`, four feature sets): all 2,094, without gpu 2,087, without
  inference 2,055, without plugins 2,055 tests passed; 0 failed; no clippy diagnostics. After that
  run an error message was reworded, with a test for it that those counts do not include, and a
  comment changed. Clippy with all features, the 68 inference unit tests and the 12 inference IPC
  tests were run again.
* **Frontend:** 97 test files, 1,473 tests; `tsc`, `svelte-check` (0 errors), production build and
  the 30 tool tests.
* **The tests were checked by breaking the code.** 16 breaks in Rust, each caught. 14 in the
  frontend, 13 caught: the survivor removes a stale-answer check that `acceptMaskResult` also
  makes, and removing both is caught.
* **Published models** (`tests/segmentation_real.rs`, debug build): u2netp, MODNet and MediaPipe
  selfie selected the person and not the top corners. Without its two environment variables the
  test does nothing and counts as passed, which is what it did in the gates.
* **The release window**, all three models added through the form and run on two sizes of one
  portrait ([table](local-inference.md#three-selection-models-tried)): undo and redo, mask export,
  and the refusal of MODNet under a 512 MiB budget, with nothing selected and no rise in memory.
  The masks exported at 512 × 600 were identical, pixel for pixel, to the debug test's.
* **The release window again, after the renderer's memory fix
  ([#25](https://github.com/Arshyi/PhotoForge/pull/25)) was built in:** one more run of the same
  scenario. The large-picture masks were identical, pixel for pixel, to the first run's, and the
  small ones still matched the debug test's. The table's figures are from this run. The Rust gates
  and frontend checks above ran before the fix was merged in.

## Not verified

* **One photograph.** The 4096 × 4800 picture is the same portrait enlarged. Nothing with several
  people, a full figure, an animal, an object, fine hair against a busy background, or
  transparency.
* No mask was compared with another runtime's.
* In the window: cancelling, adjustments and hidden layers, and combining with an earlier
  selection. Automated tests cover them.
* The installers. The window run used the plain release executable.
* The full 176 MB U²-Net, or any architecture beyond the three. The memory figure could be too low
  for one.
* Any other computer. CPU only.
* The check that drops an answer when the layers changed underneath it: layer edits are refused
  while a selection runs, so no test reaches it.

## Found along the way

* On the 19.7-megapixel picture the magic wand took PhotoForge's process from 471 MB to
  3,025 MB, as Select subject did. The cause was in the tiled renderer, and
  [#25](https://github.com/Arshyi/PhotoForge/pull/25) fixed it: both now peak at about 823 MB. The
  resource budget still does not count this render for either.
