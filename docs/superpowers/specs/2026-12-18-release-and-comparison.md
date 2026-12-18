# DexPeek: first release through APK comparison

**Intent:** Let Windows users try DexPeek without installing Rust, demonstrate a useful inspection in 20 seconds, improve everyday navigation, then answer “Which classes and strings appeared or disappeared between these builds?”

**Baseline:** `a109356` on `main`, version 0.1.0. Rust CLI and optional egui/wgpu Windows GUI share the parser. No published releases at planning time. Existing constraints: read-only local inspection, 64 DEX entries, 128 MiB per DEX, 512 MiB decoded per input, 32 MiB retained results per GUI tab. No uploads, execution or extraction of inspected apps.

## Proposed deliverables and tradeoffs

1. **v0.1.0:** Portable Windows x64 ZIP containing both programs, README, MIT license and dependency notices, with a separate SHA-256 file. Prefer a clean tagged build and draft verification over uploading local development binaries. Defer installers, auto-updates and code signing. Disclose unsigned status.
2. **Demo:** A 20-second silent captioned recording of the shipped build and a project-owned sample. Prefer actual window capture over a simulated animation. Link MP4 from a lightweight README poster and provide a text walkthrough. No recording of personal apps, desktop notifications or private file paths.
3. **v0.2.0:** Preserve existing tabs and command behavior. Improve overview, search, descriptor readability and keyboard access. Retain virtual rows and background work. Prefer incremental egui changes over replacing the renderer or adding a class tree.
4. **v0.3.0:** Compare defined class descriptors and decoded string values across two APK/DEX inputs. Use exact set membership across the entire input, independent of IDs, ordering and DEX splits. Prefer bounded in-memory comparison that fails clearly on overflow over incomplete results. No claims about changed method bodies, renamed symbols, permissions, semantic equivalence or malicious behavior.

**Success:** First-time user launches the ZIP without developer tools; demo shows a reproducible result; keyboard and pointer workflows agree; comparison produces deterministic, complete results or an explicit error. Monitor release downloads and feedback. Stars are an outcome, not a release criterion.
