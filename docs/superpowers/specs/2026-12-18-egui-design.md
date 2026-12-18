# dexpeek tabbed inspector

Goal: inspect one local APK or DEX in a native Windows window. Preserve the existing CLI and share its Rust parser, validation and input limits. Keep the same read-only scope.

## Approaches

Selected: full-width tabs retain space for descriptors and independent searches. A split class tree would simplify navigation but narrow results. Proposed packaging: separate `dexpeek-gui.exe` using eframe/egui, so CLI scripting and console behavior stay unchanged.

## Window

Open a file with a native picker or drag and drop. Show filename and an All DEX / individual entry selector. Overview shows per-entry version, size and counts. Classes lists defined descriptors with a substring filter. Strings shows IDs and escaped text, with case-sensitive search on decoded values. Calls validates a full descriptor, runs on demand and shows caller, DEX and hexadecimal code-unit offset. Retain queries and scroll positions across tabs. Allow selection and copying of full values.

## Behavior

Run parsing off the UI thread. Render only visible rows. Bound result memory, signal truncation and let users refine queries. Clear stale rows on file changes; discard superseded results. Show loading, empty, no-match and error states. Expose late errors alongside any partial results. No editing, decompilation, network access or new bytecode analysis.

Proposed defaults: move parser modules into a shared library. One worker rescans on demand because input buffers expire after each entry. Keep up to 32 MiB of results per tab including row storage. Show a truncation notice and allow narrower searches; copy complete retained values, never clipped previews. Values larger than the budget remain available through the CLI.

## Acceptance

Verify raw DEX and multidex selection, switching tabs, malformed input recovery and copying long values. Compare counts and calls against CLI fixtures. Build both Windows binaries and exercise the window on a real APK. Keep existing CLI tests green.
