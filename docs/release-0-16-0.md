# PhotoForge 0.16.0 — release record

0.16.0 is `main` since 0.15.4:
[#22](https://github.com/Arshyi/PhotoForge/pull/22) (run an installed local model, and two
unsaved-work fixes). The version change, with the results of the first published model, is
[#23](https://github.com/Arshyi/PhotoForge/pull/23). Notes for users:
[release-notes-0-16-0.md](release-notes-0-16-0.md).

Published as the [v0.16.0 pre-release](https://github.com/Arshyi/PhotoForge/releases/tag/v0.16.0), unsigned.

## Files, built from `e732985`, 2026-12-29

`npm run tauri build` finished with exit 0 (`C:\PFBuild\target-d`). Copies are in the ignored
`release/0.16.0/`.

| Artifact | SHA-256 | Bytes | Authenticode |
| --- | --- | --- | --- |
| `PhotoForge_0.16.0_x64_en-US.msi` | `c0390121a4e6da77ced93eba8046da2ceec2066fed47febc91f6bf5a8302c1c9` | 21,762,048 | NotSigned |
| `PhotoForge_0.16.0_x64-setup.exe` (NSIS, per user) | `62659dcac57dce471098712bdb41dc2c0e20c554f9992941e9304b1b24deacdc` | 14,736,384 | NotSigned |
| `PhotoForge_0.16.0_x64-portable.zip` | `53d519d9ed6905cc25cbcd59d27e100e0aa44979977b918f7710872de940a5b8` | 21,346,816 | NotSigned |
| `photoforge.exe` (build output, bundle tag `UNK`; the portable executable) | `e899890db6d7d1c67a89708bc5dba56e70b42314a7e3eb7e6ccca6ed51a432e6` | 67,299,840 | NotSigned |

`tools/validate/check_msi.ps1`: `pass`, version 0.16.0, product code
`{4FE5364C-5F23-4CAA-B530-4AF959AB5C74}`, scope `perMachine`, `ProgramFiles64Folder`, two machine
registry entries, legacy migration "explicit uninstall required through 0.15.1".

## Tests of the source

All on `e732985`, 2026-12-29.

* Local Rust, Clippy with warnings denied and then the tests, with `PHOTOFORGE_RAW_FIXTURES` set so
  the camera-file tests run, in the four feature sets CI uses:

  | Features (with `custom-protocol`) | Tests |
  | --- | --- |
  | `gpu`, `inference`, `plugins` | 2,068 passed, 0 failed |
  | `inference`, `plugins` | 2,061 passed, 0 failed |
  | `gpu`, `plugins` | 2,046 passed, 0 failed |
  | `gpu`, `inference` | 2,029 passed, 0 failed |

  `cargo fmt --check` and the compact-profile check passed.
* Local: `svelte-check` 0 errors and 0 warnings; 1,449 frontend tests in 96 files passed with
  `--testTimeout=30000`; 30 tooling tests passed.
* Hosted Windows CI: all five jobs passed on `ab60c4e`, which differs from `e732985` only in
  `scripts/fetch-raw-fixtures.ps1` and `docs/raw-development.md`
  ([run 52708874492](https://github.com/Arshyi/PhotoForge/actions/runs/52708874492)). The four
  Rust jobs ran the same numbers of application tests as the table above, with none failed. Merged
  as `8af15e4`, whose tree is the one tested.

The first hosted run
([52513384034](https://github.com/Arshyi/PhotoForge/actions/runs/52513384034)) failed in all four
Rust jobs while fetching the camera files: `raw.pixls.us` did not answer, and still did not the next
day. `ab60c4e` lets the fetch script take the same three files from the
[`raw-test-files`](https://github.com/Arshyi/PhotoForge/releases/tag/raw-test-files) release of this
repository, accepted only on matching size and SHA-256.

## Windows Sandbox test of these files, before publication

A clean, temporary Windows 11 account, driven by scripts. The same bytes as above.

The first run failed before testing anything: neither 0.15.4 nor 0.16.0 could find the WebView2
Runtime. The Sandbox's registry named WebView2 159.0.4402.72 while the files it shares with the
host were 159.0.4402.78. The two entries were corrected inside the throwaway Sandbox, a fresh
Sandbox was started, and every check below was run in it. The host was not changed.

| Check | Result |
| --- | --- |
| `nsis_lifecycle.ps1` Preflight, Install, Uninstall, as a non-administrator (`runas /trustlevel`) | pass |
| NSIS default install (`/S`), launch from the Start menu, close, uninstall | pass; only `%LOCALAPPDATA%\PhotoForge\diagnostics` remains |
| NSIS 0.16.0 run over an installed 0.15.4 | one entry, now 0.16.0; executable equals the 0.16.0 NSIS payload; launches and uninstalls |
| `msi_lifecycle.ps1` install, launch from the Desktop shortcut, close, uninstall (elevated) | pass; installed executable equals the build with the `MSI` tag |
| MSI 0.16.0 run over MSI 0.15.4 | exit 0; one entry, 0.16.0; executable replaced; launches and uninstalls |
| Portable ZIP: extract, launch, close | pass |
| Export with *High JPEG* / *Maximum compression* / *Lossless*, suggested and typed names | JPEG / WebP / PNG in all six |
| Crash recovery: kill after one autosave, edit another picture for three autosaves, restart, *Recover* | first snapshot kept; document named `second.png` |
| Workspace settings: export with a typed name, import an edited copy, restart | 915-byte `.json` written; imported layout present after restart |
| Real mouse: drag the bottom layer above the top one, then one Undo | reordered, then restored |
| Choose another picture over unsaved work | the discard question appeared; the layers were kept |
| F5, after Ctrl+Shift+N showed that keys were reaching the page | layers kept |

What 0.16.0 changes, the same steps in both builds where 0.15.4 can do them:

| Steps | 0.15.4 | 0.16.0 files |
| --- | --- | --- |
| Open Settings over unsaved work, close the window, click where *Keep working* is drawn | the question is behind Settings; the click does nothing | the question is on top; the click answers it |
| Ctrl+V a picture with no document open, close the window | closes at once | asks first |
| Add `realesr-general-x4v3` from the interface, upscale a 210 × 184 picture 4x, export PNG | cannot run a model | new 840 × 736 document after 5 s; identical to the host's export (mean difference 0.000, largest 0) |

`msiexec` took longer than the harness's 60-second wait on install, as in 0.15.4; the harness's
*Verify* stage completed that step.

Not covered: the installers' wizard pages and the UAC consent prompt, SmartScreen, feature checks on
the installed copies, the *discard* question (as opposed to the close question) over Settings,
replacing a clipboard picture by opening another, a same-size model, cancelling a model run, two
copies of the app at once, Windows scaling, a second monitor, PSD / EXR / SVG / TIFF through the
native dialogs, brush and lasso, workflows and batch, and opening exports in third-party editors.

## Still open

* Segmentation and inpainting models can be installed but not run; masks from them come after.
* One published model has been run, and no result has been compared with another runtime.
* The project has no licence file and no code-signing identity.
