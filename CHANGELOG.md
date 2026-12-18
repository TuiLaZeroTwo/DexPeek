# Changelog

## [0.3.0](https://github.com/TuiLaZeroTwo/DexPeek/releases/tag/v0.3.0) — 2026-12-18

First public Windows x64 release. Includes the desktop app and CLI in one portable ZIP.

### Added

- Compare defined classes or decoded strings across two APKs, two DEX files, or one of each. The **Compare** tab supports swapping inputs and filtering changes while keeping whole-file counts visible.
- Run `dexpeek diff old.apk new.apk classes` or `dexpeek diff old.apk new.apk strings` in scripts. Removals appear first (`-`), followed by additions (`+`), sorted within each group. Duplicates, local IDs and DEX entry order do not affect results.
- Package both executables with documentation, MIT license, dependency notices and a separate SHA-256 checksum.

### Fixed

- Reject invalid table references, ambiguous unpaired surrogates and over-budget comparisons instead of returning misleading differences.
- Ignore stale scan responses after switching inputs. Preserve exact change totals when the GUI truncates its preview.
- Show filenames by default in comparison results. Hover over a filename to see the full path.

### Limits

- Comparison checks set membership. It does not detect method-body changes or infer renames. Comparison storage is capped at 128 MiB; each GUI tab retains up to 32 MiB of results.
- Windows executables are unsigned. Verify the ZIP checksum before extraction.

## 0.2.0 — Development milestone

- Added per-DEX totals, keyboard shortcuts, highlighted descriptors and matches, and paged details for long values.
- Added a reproducible synthetic APK for the inspection walkthrough.

## 0.1.0 — Development milestone

- Introduced offline APK and DEX inspection in the CLI and Windows desktop app, including multidex browsing, string search and explicit Dalvik call sites.
