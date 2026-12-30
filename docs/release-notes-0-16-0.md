# PhotoForge 0.16.0 — release notes

PhotoForge 0.16.0 is an unsigned Windows pre-release. **Installing, one model run and the two
unsaved-work fixes were tested; much else was not. Read "What was and was not checked" before
relying on it.**

## New: run a local model

**Settings → Diagnostics → Local inference models** can now run a model you add, not only install
it. *Add a model…* takes an `.onnx` file already on your computer. A same-size result becomes a
layer above the original, as one undo step; an upscaler's larger result opens as a new, unsaved
document. PhotoForge includes no model and downloads none.

Know these before using it:

- **One published model has been run**, the small upscaler `realesr-general-x4v3`. **It removes
  fine detail**: blood vessels in a retina photograph disappeared, and a plain bicubic resize
  measured closer to the original. Do not use it where detail is evidence (microscopy, medical or
  measurement images).
- A picture smaller than the model's tile can come out with blocky right and bottom edges.
- Segmentation and inpainting models can be installed but not run.
- Highlights brighter than white in a linear float layer are clipped in the result.
- It runs on the CPU, so a large picture or a large model is slow.

Measurements and the full list of limits:
[local inference](https://github.com/Arshyi/PhotoForge/blob/main/docs/local-inference.md).

## Fixed since 0.15.4

- **The unsaved-work questions are no longer hidden behind Settings.** Closing the window with
  Settings open over unsaved work showed nothing that could be clicked.
- **A picture opened from the clipboard is no longer lost without a question.** It was not marked
  unsaved, so closing the window or opening something else threw it away.

## Installers

- **Portable ZIP**: the executable, a short read-me and third-party notices. Nothing is installed.
- **`*-setup.exe` (NSIS)**: installs for the current user. It upgrades 0.15.4.
- **MSI**: installs for all users under `Program Files` (administrator consent), upgrades the 0.15.4
  MSI and refuses downgrades. **Remove an MSI of 0.15.1 or earlier first**; this one refuses to
  upgrade over it.

WebView2 is required. All files are **unsigned**, so Windows SmartScreen can warn. Verify the
downloads against the attached `SHA256SUMS.txt`.

## What was and was not checked

Checked on these files, in Windows Sandbox (a clean, temporary copy of Windows 11):

- **NSIS setup:** installs, opens from the Start menu and uninstalls; only a `diagnostics` folder
  stays in `%LOCALAPPDATA%\PhotoForge`. Run over an installed 0.15.4, it upgrades it to 0.16.0.
- **MSI:** installs to `Program Files`, opens from its Desktop shortcut and uninstalls. Run over the
  0.15.4 MSI, it leaves one entry, 0.16.0.
- **Portable ZIP:** extracts, opens and closes.
- **In the portable executable:**
  - the model above was added and run on a 210 × 184 picture; the exported 840 × 736 result was
    identical, pixel for pixel, to the one made outside the Sandbox;
  - with Settings open over unsaved work, the close question appears on top and *Keep working* can
    be clicked; in 0.15.4 it does not;
  - closing after opening a clipboard picture asks first; 0.15.4 closes at once;
  - exports with *High JPEG*, *Maximum compression* and *Lossless*, with the suggested name and with
    a typed one, were JPEG, WebP and PNG;
  - a killed session's autosave survived three autosaves of other work, and the recovered document
    had its own name;
  - exporting the workspace settings wrote the file, and an edited copy imported and was still
    there after a restart;
  - dragging a layer reorders it and one Undo restores it; choosing another picture over unsaved
    work asks first and keeps the work if you say so; F5 keeps the document.

Checked outside the Sandbox:

- Rust tests including the real camera files (2,068), frontend tests (1,449), type checks and
  tooling tests passed.
- The MSI's policy tables pass, and the program it installs matches the build.
- Hosted Windows CI: all five jobs passed on the source that was merged
  ([run 52708874492](https://github.com/Arshyi/PhotoForge/actions/runs/52708874492)). It differs
  from the source these files were built from only in the script that downloads the test
  photographs and one documentation note.

**Not checked:**

- The installers' wizard pages and the administrator prompt: installs were run silently and
  already elevated.
- The SmartScreen warning: the tested files carried no downloaded-from-the-web mark.
- Feature checks on the installed copies: they were run on the portable executable.
- The model on ordinary photographs, cancelling a model run, a same-size model in the built app,
  and any other computer.
- Replacing a clipboard picture by opening another (only closing was tried in the built app).
- Two copies of the app open at once.
- PSD, EXR, SVG and TIFF through the native file dialogs; brush and lasso; workflows and batch;
  Windows scaling and the minimum window size; a second monitor; opening exports in third-party
  editors.

There is no project licence file. No neural model is bundled or downloaded. Known PSD, SVG, EXR
and DNG limits are documented in the repository; see the
[0.16.0 record](https://github.com/Arshyi/PhotoForge/blob/main/docs/release-0-16-0.md).

Built from `e732985`; later commits before the tag change documentation, checksums and the script
that downloads the test photographs, nothing that is built into the app.
