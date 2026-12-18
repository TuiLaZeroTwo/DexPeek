# DexPeek Release, Demo, GUI and APK Comparison Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship downloadable Windows binaries, demonstrate them in 20 seconds, improve inspection workflows and add reliable two-file comparisons.

**Architecture:** Release existing binaries first. Keep parser and comparison in the shared Rust library, CLI formatting in `src/main.rs`, and presentation and worker coordination in `src/bin/dexpeek-gui.rs`. Treat each milestone as independently shippable.

**Tech Stack:** Rust 2024, Cargo lockfile, egui/eframe 0.31.1, wgpu 24, rfd, zip, PowerShell, GitHub CLI, Windows window capture.

**Spec:** [Scope, decisions and acceptance criteria](../specs/2026-12-18-release-and-comparison.md)

## Global Constraints

- Baseline: `a109356`, package `0.1.0`. Check `git status -sb`, `git log -1 --oneline`, `gh release list` and `git tag --list` before starting. Never overwrite a published tag or asset.
- Windows x64 first. Use the locked dependencies, keep GUI optional and preserve all five CLI commands. Build fresh in a clean checkout. No machine-specific paths or vendored build tools.
- Local, read-only inspection. Keep limits of 64 entries, 128 MiB per DEX, 512 MiB decoded per input and 32 MiB retained results per GUI tab. Avoid parsing or sorting on the UI thread.
- Use only synthetic or project-owned demo data. Never publish a third-party APK, personal paths, tokens or raw desktop capture.
- Each checkbox is pending. Publication is a separate gate from building and testing. No public announcements or social promotion in scope.

## Review Focus

1. ZIP launches on a clean Windows account with no Rust, Java, Android SDK or developer DLLs (Task 2).
2. Recording stays legible at README width and contains no unrelated windows or private text (Task 3).
3. Stale scans, keyboard focus, Unicode and long descriptors cannot produce wrong copied values (Task 5).
4. Reordered IDs, duplicate strings and classes moving between DEX files do not create false differences (Task 6).
5. Corrupt second inputs, oversized comparisons and interrupted scans never appear as “identical” (Tasks 6–8).

---

## Delivery sequence

| Order | Deliverable | Rough hands-on estimate | Gate before moving on |
| --- | --- | --- | --- |
| 1 | v0.1.0 Windows x64 ZIP | 0.5–1 day | Downloaded package passes clean-machine checks |
| 2 | 20-second demo | 0.5–1 day | Video, poster and text steps match v0.1.0 |
| 3 | v0.2.0 GUI refresh | 2–3 days | Keyboard, copy, scrolling and error recovery pass |
| 4 | v0.3.0 comparison | 3–5 days | CLI and GUI agree on golden fixtures and failures |

Estimates exclude waiting for a clean Windows test environment, review and distribution approval. If comparison needs more time, ship the other three independently.

### Task 1: Reproducible Windows package

**Files:** Create `scripts/package.ps1`; update `README.md`; read `Cargo.toml`, `Cargo.lock` and `LICENSE`. Generated files live under `target/dist/` only.

**Interface:** `./scripts/package.ps1 -Version 0.1.0` emits `DexPeek-v0.1.0-windows-x86_64.zip` and its `.sha256` sidecar. Parameter must match `cargo metadata --no-deps --format-version 1`.

- [ ] Define package checks before scripting: reject a version mismatch, a dirty source tree and an existing output; verify archive contains exactly `dexpeek.exe`, `dexpeek-gui.exe`, `README.md`, `LICENSE`, `THIRD-PARTY-NOTICES.txt` under a single versioned folder. Confirm checks fail with an empty staging directory.
- [ ] Run `cargo fmt --check`, `cargo test --locked`, `cargo test --locked --features gui` and `cargo clippy --locked --features gui --all-targets -- -D warnings`. Baseline GUI suite: 19 tests. Require zero failures and no warnings.
- [ ] Prefer a clean Windows MSVC build with C++ Build Tools. If using the existing GNU host, use matching GNU `dlltool` and `as` in the build process PATH. The earlier LLVM/GNU mix produced a startup crash. Record `rustc -Vv`, `cargo -V` and commit SHA in build notes.
- [ ] Build `cargo build --locked --release --features gui --bins`. Check native exit codes explicitly in PowerShell. Inventory shipped dependency licenses using `cargo tree --locked --features gui --edges normal` and package source license files. Include required attribution, font notices and license texts; stop for unresolved terms.
- [ ] Create a fresh staging directory; copy only allowlisted files. Use `Compress-Archive` and `Get-FileHash -Algorithm SHA256`. Write lowercase hash, two spaces and ZIP basename as ASCII. Reopen ZIP with `System.IO.Compression.ZipFile`, assert exact members and independently recompute hash. Never include APKs, PDBs, temporary tools or `.git`.
- [ ] Test wrong version and the happy path. Commit packaging script and source-build documentation as `build: package Windows CLI and GUI with checksums`.

### Task 2: Verify and publish v0.1.0

**Files:** `README.md`, generated package from Task 1, GitHub release notes. No version bump for the first release.

- [ ] Before tagging, test a copy extracted under a path containing spaces and Unicode on a clean Windows x64 account or VM. Launch GUI, drop a project-owned APK, switch tabs, search, copy a long value and close normally. Run all five CLI commands against the same input. Confirm missing file returns 1 and bad syntax returns 2. Check low-end graphics or software rendering as well as developer machine.
- [ ] Record exact tested Windows version, graphics setup, checksums and commit. If a dependency is missing or the app fails to start, fix and rebuild. Never instruct users to disable Windows security controls.
- [ ] Write release notes: what it does, Windows x64 requirement, download and extraction steps, checksum verification, unsigned-binary notice, supported DEX versions, known limits and issue link. Confirm `origin` and reviewed commit before creating annotated tag `v0.1.0` and pushing that tag only.
- [ ] Create a draft with `gh release create v0.1.0 --verify-tag --draft --title 'DexPeek v0.1.0 — Windows x64' --notes-file <reviewed-notes> <zip> <sha256>` using actual generated paths. Download both draft assets into a fresh folder with authenticated `gh release download`; compare SHA-256 against local build and smoke-test downloaded ZIP.
- [ ] After publication approval, run `gh release edit v0.1.0 --draft=false`. Verify the public release page and both unauthenticated asset URLs. Add a prominent README download link, checksum command and portable launch steps only once the assets exist. Keep source-build instructions below them.
- [ ] Commit README as `docs: add verified Windows download and quick start`. If a shipped binary is broken, mark release notes clearly and ship a new patch tag; never silently replace published bytes.

### Task 3: Record a reproducible 20-second demo

**Files:** `src/fixture.rs`, `docs/demo.png`, `README.md`; MP4 as a release asset. Keep raw recordings and sample files out of Git.

- [ ] Prepare a project-owned demo using existing `fixture::apk()` from a test-only export or an owned Android sample. Confirm `classes2.dex` contains `Ldemo/Main;->run()V @0001` for `Ldemo/Log;->write(I)V` when using the fixture. Verify before recording; never invent visible results.
- [ ] Run the packaged GUI at 1280×720 or higher, increase UI scale for readability, hide notifications and capture only the application window. Use Windows window capture or OBS. FFmpeg and ffprobe were absent from PATH during planning; use an available editor or approved portable encoder if needed.
- [ ] Record this sequence with silent, high-contrast captions:

| Time | Visible action | Caption |
| --- | --- | --- |
| 0–4 s | Drop `demo.apk`; hold Overview | Open an APK locally |
| 4–8 s | Select `classes2.dex`; show Classes | Browse one DEX |
| 8–12 s | Strings: search `write`, press Enter | Find decoded strings |
| 12–18 s | Calls: paste full signature and run | Find the caller and offset |
| 18–20 s | Hold the matched row | DexPeek · Windows GUI + CLI |

- [ ] Export H.264 MP4, 720p or better, 30 fps, 20 ± 0.5 seconds, no audio, target under 8 MiB. Review the entire clip at normal speed and at 720 px display width. Check clips for paths, notifications, unreadable captions and accidental clipboard text.
- [ ] Upload `DexPeek-v0.1.0-demo.mp4` as a new asset without `--clobber`. Link a still poster with descriptive alt text to the verified video URL. Include the signature and walkthrough in text. Test links while signed out and commit `docs: demonstrate local APK inspection in 20 seconds`.

### Task 4: Improve overview and navigation

**Files:** `src/dex.rs`, `src/lib.rs`, `src/bin/dexpeek-gui.rs`. Keep `src/main.rs` output unchanged.

**Interface:** `Dex::summary(&self) -> Summary` with numeric `version`, `bytes`, `strings`, `classes`, `methods`. `Dex::info()` formats the same values for CLI. GUI aggregates counts using `u64` and clearly labels sums as per-DEX totals, not unique methods.

- [ ] Add `summary_matches_info` using `fixture::tiny()`: `assert_eq!((s.version,s.bytes,s.strings,s.classes,s.methods),(35,272,2,1,0));`. Add multidex filter test: selecting `classes2.dex` shows one definition and three method IDs. Run `cargo test --lib summary` and confirm missing API.
- [ ] Implement structured summary, preserving current CLI text tests. Render four compact metrics (bytes, class definitions, strings, method IDs) above the per-DEX table. Show versions per entry and label incomplete totals on error. Keep the file name, entry selector and tabs accessible at minimum window width.
- [ ] Add Ctrl+F to focus the active filter, Enter to submit, Escape to clear a focused filter and Ctrl+1–4 to switch tabs. Preserve Ctrl+O and per-tab query/scroll state. Test shortcuts with synthetic egui input and verify normal text editing remains intact.
- [ ] Run `cargo test --locked --features gui`. Manually check 660×400, 1366×768 and 150% scaling. Commit `feat: surface DEX metrics and keyboard navigation`.

### Task 5: Make results easier to read and copy

**Files:** `src/bin/dexpeek-gui.rs`, `README.md`, `Cargo.toml`, `Cargo.lock`, `docs/overview.png`.

- [ ] Add tests `descriptor_spans_round_trip`, `selection_survives_scroll`, `late_scan_is_ignored` and `empty_vs_no_match`. Assert concatenated highlighted spans equal the original descriptor, a copied 1,024-character Unicode row is complete, and a delayed response cannot replace a newer selection. Run focused GUI tests before implementation; expect missing behavior.
- [ ] Use egui text layout spans for class, method, arguments, return type and offsets. Highlight matched substrings with Unicode-safe boundaries. Keep plain-text fallback for malformed descriptors. Add a selectable detail pane for the complete selected value, with bounded display pages for very large strings and an explicit copy action. Preserve escaped NUL behavior.
- [ ] Differentiate no file, scanning, empty table, no matches, truncated results and partial errors with text as well as color. Keep `show_rows` virtualization. Run a large synthetic table and rapidly switch files, tabs and DEX filters. Confirm UI remains interactive and obsolete results disappear.
- [ ] Run Task 1 checks. Capture updated screenshot, document shortcuts, bump package and lockfile to `0.2.0` without updating unrelated dependencies. Commit `feat: improve descriptor reading and result details`. Repeat Tasks 1–2 for v0.2.0. Label prior demo with its version until refreshed.

### Task 6: Exact comparison engine

**Files:** Create `src/diff.rs`; modify `src/lib.rs`, `src/fixture.rs`. Reuse `input::visit`, `Dex::classes`, `Dex::string_count` and `Dex::string`.

**Interface:** `compare(old: &Path, new: &Path, kind: Kind) -> io::Result<Diff>`; `Kind::{Classes,Strings}`; `Diff` owns sorted `added` and `removed` values. Compare one category per request. Use old as baseline and new as candidate.

- [ ] Write golden tests before code. Old values `['A','B','B']`, new `['C','B']` yield added `['C']`, removed `['A']`. Swapping inputs reverses results. Identical files, reordered IDs and moving a class to another DEX produce empty differences. Include Unicode, empty strings, embedded NUL, invalid second file and a small injected budget for overflow. Run `cargo test --lib diff`; confirm missing engine.
- [ ] Collect exact values across all entries, deduplicate per side and sort by Rust string order. Use one representation for identity across both inputs. Preserve decoded text without case folding or normalization. Never compare local ID numbers or DEX filenames. For isolated surrogate units, avoid conflating escaped text with literal backslash sequences; reject ambiguous decoding explicitly if lossless comparison is unavailable.
- [ ] Bound working storage separately from GUI results: proposed 128 MiB combined retained value bytes and vector capacities, plus existing input buffers. Charge before growth, reuse owned strings, sort in place and merge in linear time. Stop with an explicit error on overflow. Do not emit results until both scans succeed. Avoid silently dropping rows to meet the GUI cap.
- [ ] Run `cargo test --lib diff`, then full suite. Confirm class comparison succeeds even when string comparison exceeds budget. Commit `feat: compare defined classes and decoded string sets`.

### Task 7: CLI comparison

**Files:** `src/main.rs`, `README.md`. Consume Task 6 API.

- [ ] Add CLI tests for `dexpeek diff old.apk new.apk classes` and `dexpeek diff old.dex new.apk strings`. Assert output `- A\n+ C\n` for the golden dataset, empty stdout for identical sets, usage exit 2 for missing arguments or unsupported kind, and exit 1 with empty stdout on malformed input.
- [ ] Run focused tests and confirm new command is rejected. Extend `args_os` parsing without losing non-Unicode paths. Print removed rows first, then added rows, each group sorted and escaped on a single line. Exit 0 for successful comparison with or without differences. Send diagnostics to stderr.
- [ ] Document direction, examples and caveats: class presence differs from code changes, strings include descriptors, and obfuscation can create noisy changes. Run `cargo test --locked` and commit `feat: expose deterministic diff output in CLI`.

### Task 8: GUI comparison and release

**Files:** `src/bin/dexpeek-gui.rs`, `src/lib.rs`, `README.md`, `Cargo.toml`, `Cargo.lock`.

- [ ] Write GUI tests `swap_reverses_diff`, `failure_is_not_identical`, `stale_pair_ignored` and `truncated_counts_stay_exact`. Verify switching the second input during a scan discards old results; corrupt input shows an error with no success banner. Run tests before wiring UI.
- [ ] Add **Compare** tab with current file as Old, native picker for New, **Swap**, Classes/Strings selector and **Compare** button. Show both filenames and make whole-input scope explicit. Hide the single-entry selector here. Update worker request identity to include both paths, kind and generation.
- [ ] Display exact added/removed totals, text labels `+ Added` and `− Removed`, and a case-sensitive filter. Retain up to 32 MiB of display rows, mark truncated previews and rerun with narrower filters against full data. Provide a CLI example for complete output. Only show “No differences” after two successful, complete scans.
- [ ] Compare two project-owned builds with seeded additions/removals. Check displayed totals against CLI and confirm swapping reverses results. Repeat with raw DEX, multidex, empty results, malformed second input and rapid file changes. Re-run all Task 1 checks.
- [ ] Update docs and screenshot, bump version to `0.3.0`, commit `feat: compare APKs in the desktop inspector`, and repeat Tasks 1–2. Publish comparison scope and limitations in release notes.

## After each release

- [ ] Record Windows ZIP downloads at 7 and 30 days using `gh api repos/TuiLaZeroTwo/DexPeek/releases --jq '.[] | .tag_name as $tag | .assets[] | select(.name | endswith(".zip")) | [$tag,.name,.download_count]'`. Counts include repeated downloads; they are not unique users.
- [ ] Review installation failures, reproducible parser bugs and feature requests before adding more scope. Keep previous working releases available. No automatic posting, paid stars or promised growth targets.
