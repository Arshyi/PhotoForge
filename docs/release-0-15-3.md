# PhotoForge 0.15.3 — release record

0.15.3 is 0.15.2 plus the fixes for the four problems found in it
([pull request 14](https://github.com/Arshyi/PhotoForge/pull/14); described in the
[0.15.2 record](release-0-15-2.md)). The version change is
[pull request 15](https://github.com/Arshyi/PhotoForge/pull/15). Notes for users:
[release-notes-0-15-3.md](release-notes-0-15-3.md).

## Files, built from `813c9f8`, 2026-12-22

`npm run tauri build` finished with exit 0 in the compact profile
(`C:\PFBuild\target-compact`). Copies are in the ignored `release/0.15.3/`.

| Artifact | SHA-256 | Bytes | Authenticode |
| --- | --- | --- | --- |
| `PhotoForge_0.15.3_x64_en-US.msi` | `509e353e8eceaa9a4693956e41c612f990fdf33a6a07320489b80ce8724233ba` | 20,041,728 | NotSigned |
| `PhotoForge_0.15.3_x64-setup.exe` (NSIS, per user) | `2db0a6e66f24ece3ed9183c2f63080d3fa65a613e90d6cdd4c8afda884942479` | 13,703,063 | NotSigned |
| `PhotoForge_0.15.3_x64-portable.zip` | `6421ec42ec2eef6e352caa58d15e7c5970eb475be73ce976c2c3598c4121661c` | 19,642,819 | NotSigned |
| `photoforge.exe` (build output, bundle tag `UNK`; the portable executable) | `f1e0edcdc8f5b41dee01eb858b5a2ed2c74b1b3a50e5a9d6df882a3c141720fa` | 61,654,016 | NotSigned |

`tools/validate/check_msi.ps1`: `pass`, version 0.15.3, product code
`{344FA0D0-2CB4-464D-8B67-AE32AD313B96}`, scope `perMachine`, `ProgramFiles64Folder`, two machine
registry entries, legacy migration "explicit uninstall required through 0.15.1".

## Tests of the source

* Hosted Windows CI: all five jobs passed on `813c9f8`
  ([run 51176231995](https://github.com/Arshyi/PhotoForge/actions/runs/51176231995)); the merge commit has the same tree.
* Locally, `svelte-check` 0 errors and the 30 tooling tests passed. The frontend suite's 1,426
  tests all passed with `--testTimeout=30000`. With the default 5 s limit, two to four of the
  slowest tests timed out on this laptop in parallel runs and passed when their files ran alone.
  In the long-limit run the runner also reported two of its own `onTaskUpdate` message timeouts,
  so that command exited 1 with no failed test.
* The Rust gates were not run locally for the version change; CI ran them.

## Windows Sandbox test of these files, before publication

A clean, temporary Windows 11 account, driven by scripts. The same bytes as above.

| Check | Result |
| --- | --- |
| `nsis_lifecycle.ps1` Preflight, Install, Uninstall, as a non-administrator (`runas /trustlevel`) | pass |
| NSIS default install (`/S`), launch from the Start menu, close, uninstall | pass; only `%LOCALAPPDATA%\PhotoForge\diagnostics` remains |
| NSIS 0.15.3 run over an installed 0.15.2 | one entry, now 0.15.3; executable equals the 0.15.3 NSIS payload; launches and uninstalls |
| `msi_lifecycle.ps1` install, launch from the Desktop shortcut, close, uninstall (elevated) | pass; installed executable equals the build with the `MSI` tag |
| MSI 0.15.3 run over MSI 0.15.2 | exit 0; one entry, 0.15.3; executable replaced; launches and uninstalls |
| Portable ZIP: extract, launch, close | pass |
| Export with *High JPEG* / *Maximum compression* / *Lossless*, suggested and typed names | JPEG / WebP / PNG in all six |
| Crash recovery: kill after one autosave, edit another picture for three autosaves, restart, *Recover* | first snapshot kept; document named `second.png` |
| Workspace settings: export with a typed name, import an edited copy, restart | 915-byte `.json` written; imported layout present after restart |
| Real mouse: drag the bottom layer above the top one, then one Undo | reordered, then restored |
| Choose another picture over unsaved work | the discard question appeared; *Keep working* kept the layers |
| F5, after Ctrl+Shift+N showed that keys were reaching the page | layers kept |

`msiexec` took longer than the harness's 60-second wait on install, as with 0.15.2; the harness's
*Verify* stage completed that step.

Not covered: the installers' wizard pages and the UAC consent prompt, SmartScreen, feature checks on
the installed copies, two copies of the app at once, Windows scaling, a second monitor, PSD / EXR /
SVG / TIFF through the native dialogs, brush and lasso, workflows and batch, and opening exports in
third-party editors.

## Still open

* After a crashed session's newest snapshot is recovered and saved, or discarded, its older
  snapshots can be offered at a later start. Present in 0.15.2 too.
* The project has no licence file and no code-signing identity.
