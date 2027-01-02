# Select subject with a segmentation model

The second part of 0.16: a segmentation model the user adds now makes a selection. How to use it and
what it cannot do are in [local-inference.md](local-inference.md#select-subject).

Status: **implemented and verified as listed; merged into `main` on 2026-12-30
([#24](https://github.com/Arshyi/PhotoForge/pull/24)) and released in 0.16.1
([what was checked](release-0-16-1.md)).** No model is in the repository.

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

## Five more photographs

The runs above used one portrait. On 2026-12-30 all three models were run on five photographs with
more in them: several people, a whole figure and long loose hair. The release build was made just
before #24 was merged; what differs from the merge is documentation and one code comment. The
computer (Intel Core i7-12850HX), the harness and the three model files are those of
[the earlier run](local-inference.md#three-selection-models-tried). Each of the 15 runs started the
app afresh, selected the subject and exported the mask. No command returned an error.

| Photograph | Source on Wikimedia Commons | Pixels | Author and licence |
| --- | --- | --- | --- |
| Small group, seven people | [Florida-Supreme-Court-Justices-2019.jpg](https://commons.wikimedia.org/wiki/File:Florida-Supreme-Court-Justices-2019.jpg) | 3306 × 3306 | Supreme Court of Florida, public domain |
| Distant group | [Black Watch group photo at statue.jpg](https://commons.wikimedia.org/wiki/File:Black_Watch_group_photo_at_statue.jpg) | 2048 × 1536 | Rose Abrams, CC0 |
| Full length | [A Koch woman.jpg](https://commons.wikimedia.org/wiki/File:A_Koch_woman.jpg) | 3629 × 2419 | Nayeem01771031233, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| Red hair | [Eelyn chan red 003.jpg](https://commons.wikimedia.org/wiki/File:Eelyn_chan_red_003.jpg) | 2798 × 4198 | 陳伊霖, CC0 |
| Brown hair | [Ari - Flickr - -RodrixParedes.jpg](https://commons.wikimedia.org/wiki/File:Ari_-_Flickr_-_-RodrixParedes.jpg) | 3648 × 4560 | Rodrigo Paredes, [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/) |

Neither the photographs nor the masks are in the repository. The masks were judged by eye:

| Photograph | u2netp | MODNet | Selfie |
| --- | --- | --- | --- |
| Small group | Two at the back badly faded; keeps a flag and the court seal | All seven; also the nameplate and pieces of chair | One at the back and one in front badly faded; part of the seal |
| Distant group | People faded, with part of the tree | None of the people, only dark patches by the monument | The people, with the whole tree and monument; legs faded |
| Full length | The whole figure, and the dark doorway behind | Clean outline; lower legs largely cut off | Patchy; legs missing; a faint sheep |
| Red hair | Strands smoothed into a pale halo; part of a sleeve and arm missing | Follows loose strands; faint pale fringe | Blocky edge |
| Brown hair | White sleeve partly see-through | Clean | Background left between strands |

MODNet was the best on the small group and on both hair portraits, all of which have the person
close to the camera. Neither it nor u2netp got the full-length figure right. **None of the three
gave a usable selection of the distant group.** Why was not looked into, and neither another model
nor a larger input was tried.

Time runs from the click's command to its reply and includes loading the model. Memory is the peak
working set of PhotoForge's own process over the run, opening the picture included (WebView2's
processes not counted).

| Photograph | u2netp | MODNet | Selfie |
| --- | --- | --- | --- |
| Small group | 2.2 s, 552 MB | 2.4 s, 554 MB | 1.3 s, 552 MB |
| Distant group | 1.4 s, 329 MB | 1.5 s, 282 MB | 0.5 s, 214 MB |
| Full length | 2.0 s, 443 MB | 2.2 s, 442 MB | 1.0 s, 442 MB |
| Red hair | 2.2 s, 570 MB | 2.7 s, 571 MB | 1.4 s, 571 MB |
| Brown hair | 2.8 s, 788 MB | 3.3 s, 787 MB | 1.8 s, 788 MB |

## Not verified

* **Six photographs in all, judged by eye.** No mask was compared with a hand-made one. Nothing with
  an animal or an object as the subject, hair against a busy background, or transparency.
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
