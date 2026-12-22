# PhotoForge 0.15.2 — release notes

PhotoForge 0.15.2 is an unsigned Windows pre-release: fixes for data loss and layer handling in
the packaged window, and a safer MSI. **Testing of these exact files is limited; read "What was
and was not checked" before relying on it.**

## Fixed since 0.15.1

- **The "discard unsaved changes?" question now appears.** In 0.15.1 and earlier the packaged
  window never asked: opening another file, opening a project or *New document from clipboard*
  replaced a document with unsaved edits silently.
- **F5, Ctrl+R and their Shift/Ctrl variants no longer reload the window**, which discarded the
  open document. The host's right-click menu is suppressed outside text fields.
- **Dragging a layer row now reorders it.** It did nothing in the packaged window of 0.15.0 and
  0.15.1.
- **The Layers panel no longer says brush tools paint a layer's pixels.** No tool does yet; on the
  *Layer* target they make a selection.
- **Selection sessions no longer fill the page's storage.** The 12 most recently saved documents
  are kept; before this a few large documents made every later save fail.

## Installers

- **Portable ZIP**: the executable and third-party notices. Nothing is installed.
- **`*-setup.exe` (NSIS)**: installs for the current user.
- **MSI**: installs for all users under `Program Files` (administrator consent) and refuses
  downgrades. **Remove an MSI of 0.15.1 or earlier first**; this one refuses to upgrade over it.

WebView2 is required. All files are **unsigned**, so Windows SmartScreen can warn. Verify the
downloads against the attached `SHA256SUMS.txt`.

## What was and was not checked

Checked:

- Hosted Windows CI: all five jobs passed on the source tree these files were built from plus
  documentation ([run 51000549213](https://github.com/Arshyi/PhotoForge/actions/runs/51000549213)).
  1,417 frontend tests passed locally on the same product source.
- The MSI's policy tables pass, and the executable inside it matches the build.
- The portable executable starts, loads its interface and closes. Nothing else was done with it.
- Layer dragging and undo were confirmed with a real mouse in a built window of the same product
  source, not in these files.
- On an **earlier** 0.15.2 build only: MSI install and removal in Program Files, Windows scaling
  125 / 150 / 175 %, the 760 x 560 minimum window, clipboard copy and paste, rectangle selection
  with invert/undo/redo, mask from selection, project save/open and export through the real file
  dialogs.

**Not checked:**

- **Neither installer has been run from these files.** The NSIS installer has not been installed
  from any 0.15.2 build.
- None of the earlier native checks has been repeated on these files.
- PSD, EXR, SVG and TIFF through the native file dialogs; brush and lasso; workflows and batch;
  200 % scaling; a second monitor; another user account; opening exports in third-party editors.

There is no project licence file. No neural model is bundled or downloaded. Known PSD, SVG, EXR
and DNG limits are documented in the repository; see the
[0.15.2 record](https://github.com/Arshyi/PhotoForge/blob/main/docs/release-0-15-2.md).

Built from `edc7ff7`; the tagged commit after it changes documentation and checksums only.
