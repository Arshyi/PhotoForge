# PhotoForge 0.15.4 — release record

0.15.4 is `main` since 0.15.3:
[#16](https://github.com/Arshyi/PhotoForge/pull/16) (older autosaves),
[#18](https://github.com/Arshyi/PhotoForge/pull/18) (model store),
[#19](https://github.com/Arshyi/PhotoForge/pull/19) (DNG black level),
[#17](https://github.com/Arshyi/PhotoForge/pull/17) (future directions, documentation) and
[#20](https://github.com/Arshyi/PhotoForge/pull/20) (a developer tool, not in the app). The version
change is [#21](https://github.com/Arshyi/PhotoForge/pull/21). Notes for users:
[release-notes-0-15-4.md](release-notes-0-15-4.md).

Published as the [v0.15.4 pre-release](https://github.com/Arshyi/PhotoForge/releases/tag/v0.15.4), unsigned.

## Files, built from `7243218`, 2026-12-22

`npm run tauri build` finished with exit 0 in the compact profile
(`C:\PFBuild\target-compact`). Copies are in the ignored `release/0.15.4/`.

| Artifact | SHA-256 | Bytes | Authenticode |
| --- | --- | --- | --- |
| `PhotoForge_0.15.4_x64_en-US.msi` | `afa5b0bc11261a0defdda3f248adfa47ab4a6aef8ce9718054e0a9ae244403f6` | 20,045,824 | NotSigned |
| `PhotoForge_0.15.4_x64-setup.exe` (NSIS, per user) | `0035bcc2200ed45f129742c6b45018454aa9c5252a4cf0652a61f32da85094db` | 13,712,434 | NotSigned |
| `PhotoForge_0.15.4_x64-portable.zip` | `f8f6e8ee52f511e2a053fb3b1ad9d73778a478de3c6998fcb79df448de3fdc90` | 19,649,051 | NotSigned |
| `photoforge.exe` (build output, bundle tag `UNK`; the portable executable) | `9fd471da470e7d10b43101668cd2c1145bb20594d569969bae7a1dfae0245eaf` | 61,692,416 | NotSigned |

`tools/validate/check_msi.ps1`: `pass`, version 0.15.4, product code
`{0A518926-D568-446E-91EF-F62FC7969C9F}`, scope `perMachine`, `ProgramFiles64Folder`, two machine
registry entries, legacy migration "explicit uninstall required through 0.15.1".

## Tests of the source

* Local, all Rust features, with `PHOTOFORGE_RAW_FIXTURES` set so the camera-file tests run:
  2,051 passed, 0 failed.
* Local: `svelte-check` 0 errors and 0 warnings; 1,429 frontend tests in 94 files passed with
  `--testTimeout=30000`; 30 tooling tests passed.
* Clippy was not run locally; hosted CI runs it.
* Hosted Windows CI: all five jobs passed on `7243218`
  ([run 51233952345](https://github.com/Arshyi/PhotoForge/actions/runs/51233952345)); the merge commit of #21 has the same tree.

## DNG black level in the built app

The Canon test file declares a black level and marks no masked area, so a copy was made with the
`BlackLevel` tags removed and `MaskedAreas` set to columns 0–116, left of the active area. Each
build opened the original and the copy on an isolated profile and exported PNG (driven over CDP,
native file dialogs answered at the IPC call). Difference of the copy's export from the original's,
on a scale of 255:

| Build | Mean RGB, original | Mean RGB, copy | Mean absolute difference |
| --- | --- | --- | --- |
| 0.15.3 | 98.8 / 79.0 / 57.8 | 180.8 / 96.9 / 174.7 | 72.25 |
| 0.15.4 | 98.8 / 79.0 / 57.8 | 98.8 / 78.9 / 58.1 | 0.13 |

No file straight from a camera that takes this path has been tried.

## Windows Sandbox test of these files, before publication

A clean, temporary Windows 11 account, driven by scripts. The same bytes as above.

| Check | Result |
| --- | --- |
| `nsis_lifecycle.ps1` Preflight, Install, Uninstall, as a non-administrator (`runas /trustlevel`) | pass |
| NSIS default install (`/S`), launch from the Start menu, close, uninstall | pass; only `%LOCALAPPDATA%\PhotoForge\diagnostics` remains |
| NSIS 0.15.4 run over an installed 0.15.3 | one entry, now 0.15.4; executable equals the 0.15.4 NSIS payload; launches and uninstalls |
| `msi_lifecycle.ps1` install, launch from the Desktop shortcut, close, uninstall (elevated) | pass; installed executable equals the build with the `MSI` tag |
| MSI 0.15.4 run over MSI 0.15.3 | exit 0; one entry, 0.15.4; executable replaced; launches and uninstalls |
| Portable ZIP: extract, launch, close | pass |
| Export with *High JPEG* / *Maximum compression* / *Lossless*, suggested and typed names | JPEG / WebP / PNG in all six (see below) |
| Crash recovery: kill after one autosave, edit another picture for three autosaves, restart, *Recover* | first snapshot kept; document named `second.png` |
| Workspace settings: export with a typed name, import an edited copy, restart | 915-byte `.json` written; imported layout present after restart |
| Real mouse: drag the bottom layer above the top one, then one Undo | reordered, then restored |
| Choose another picture over unsaved work | the discard question appeared; the layers were kept |
| F5, after Ctrl+Shift+N showed that keys were reaching the page | layers kept |

In the first pass the script could not find the *Lossless* option in the typed-name case. That case
was then run three more times and wrote a PNG each time.

Older autosaves, the same crash in both builds (one autosave of `first.png`, two of `second.png`):

| Steps | 0.15.3 | 0.15.4 files |
| --- | --- | --- |
| *Discard*, then the next starts | offers the older `second.png`, then `first.png` | offers `first.png`, then nothing |
| *Recover* + *Save project*, next start | offers the older `second.png` | offers `first.png` |
| Newest autosave damaged: *Recover* fails, *Discard* | not run | removes only the damaged file; the one before it is offered |

`msiexec` took longer than the harness's 60-second wait on install, as before; the harness's
*Verify* stage completed that step.

Not covered: the installers' wizard pages and the UAC consent prompt, SmartScreen, feature checks on
the installed copies, the model store in the built app, two copies of the app at once, Windows
scaling, a second monitor, PSD / EXR / SVG / TIFF through the native dialogs, brush and lasso,
workflows and batch, and opening exports in third-party editors.

## Still open

* Autosaves written by 0.15.3 or earlier are removed one at a time. 0.15.4 handling them is covered
  by a unit test only.
* The project has no licence file and no code-signing identity.
