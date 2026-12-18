# dexpeek

Read-only DEX and APK inspector. Build with stable Rust (`cargo build --release`); run tests with `cargo test`.

## Windows GUI

Launch `target\release\dexpeek-gui.exe`. Drop an APK or DEX onto the window, or use **Open file** (`Ctrl+O`). Select **All DEX** or a single archive entry. Use **Classes** or **Strings** to filter by case-sensitive substring, then press Enter. In **Calls**, paste `Ljava/lang/String;->length()I` without quotes and click **Find calls**. Select a row and choose **Copy value**, or double-click it, to copy its complete unescaped value.

Queries stay in their tabs. Results are limited to 32 MiB per tab. If truncated, refine the filter or use the CLI. A background scan finishes before the next one starts. Values containing NUL use escaped clipboard text to avoid Windows truncation. Unicode coverage depends on installed fonts.

```powershell
cargo test --features gui
cargo build --release --features gui
.\target\release\dexpeek-gui.exe sample.apk
```

The GUI uses eframe/egui and a native file picker. For GNU Windows builds, put matching GNU Binutils (`dlltool.exe` and `as.exe`) on PATH. CLI-only builds skip the GUI dependencies.

## Command line

```powershell
cd target\release
.\dexpeek.exe info sample.apk
.\dexpeek.exe classes sample.dex
.\dexpeek.exe strings sample.apk
.\dexpeek.exe search sample.apk 'Xin chào'
.\dexpeek.exe calls sample.apk 'Ljava/lang/String;->length()I'
```

All commands accept either format. `info` reports DEX version, bytes, string count, defined classes and method IDs (including references). `classes` lists definitions only. `strings` prints IDs and escaped values. `search` matches a literal, case-sensitive substring before output escaping.

`calls` requires a full method descriptor, including return type. Use single quotes in PowerShell. `classes2.dex: Ldemo/Main;->run()V @0001` identifies the caller and hexadecimal offset in 16-bit code units from the start of its instructions. Only explicit method references count, including range and polymorphic invokes. No dynamic dispatch inference, reflection resolution or invoke-custom call-site analysis.

Supports standard little-endian DEX 035 and 037–040. Classic APK ZIP directory, no duplicate names, stored or deflated root `classes.dex` plus `classes2.dex` and later in numeric order. No files extracted or executed. Limits: 64 DEX entries, 128 MiB each, 512 MiB total decoded DEX. Expanded parameter text bounded by input DEX size. Structural checks only; no APK signature, DEX checksum or full bytecode verification.

Exit 0 includes no matches. Exit 1 means file or format error; earlier rows may already be printed. Exit 2 means invalid arguments. Diagnostics go to stderr.
