# DexPeek

Inspect Android APK and DEX files offline. Browse classes, search decoded strings, and find the exact Dalvik instructions that call a method. Use the **Windows desktop app** for exploration or the **Rust CLI** for scripts.

[Quick start](#quick-start) · [Desktop app](#desktop-app) · [CLI examples](#cli-examples) · [How calls work](#how-calls-work) · [MIT license](LICENSE)

[![DexPeek demo: browse classes, search strings and find a method caller in a multidex APK](docs/demo.gif)](https://github.com/TuiLaZeroTwo/DexPeek/releases/download/v0.3.0/DexPeek-v0.1.0-demo.mp4)

[Download the 20-second demo (MP4)](https://github.com/TuiLaZeroTwo/DexPeek/releases/download/v0.3.0/DexPeek-v0.1.0-demo.mp4) · Recorded with DexPeek v0.1.0

DexPeek reads files locally. It never executes the app, uploads its contents, or extracts APK entries to disk. No Java, Android SDK, emulator, or connected phone required.

## Quick start

**Windows x64:** [Download DexPeek v0.3.0](https://github.com/TuiLaZeroTwo/DexPeek/releases/download/v0.3.0/DexPeek-v0.3.0-windows-x86_64.zip) · [SHA-256](https://github.com/TuiLaZeroTwo/DexPeek/releases/download/v0.3.0/DexPeek-v0.3.0-windows-x86_64.zip.sha256) · [Changelog](https://github.com/TuiLaZeroTwo/DexPeek/blob/v0.3.0/CHANGELOG.md)

Download both files to the same folder. Open PowerShell there and run:

```powershell
$zip = 'DexPeek-v0.3.0-windows-x86_64.zip'
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne ((Get-Content "$zip.sha256" -Raw) -split '\s+')[0]) { throw 'Checksum mismatch' }
Expand-Archive $zip -DestinationPath .
cd DexPeek-v0.3.0-windows-x86_64
.\dexpeek-gui.exe
```

For command-line use, run `.\dexpeek.exe info sample.apk` from the extracted folder. The portable build is unsigned. No Rust installation is needed to run it.

### Build from source

Install [Git](https://git-scm.com/downloads) and [stable Rust](https://rustup.rs/). On Windows, use the MSVC toolchain with Visual Studio Build Tools' **Desktop development with C++** workload, or the GNU toolchain with matching MinGW `dlltool.exe` and `as.exe` on `PATH`.

```powershell
git clone https://github.com/TuiLaZeroTwo/DexPeek.git
cd DexPeek
cargo build --release --locked --features gui
.\target\release\dexpeek-gui.exe
```

For the CLI alone, run `cargo build --release --locked`. Both executables go in `target\release` when built with `--features gui`.

## Desktop app

Press **Ctrl+1–5** to switch tabs, **Ctrl+F** to focus a filter and **Esc** to clear it. Select a row to inspect its full value in pages. Overview totals sum the selected DEX files; repeated method IDs count separately.

### Reproduce the v0.1.0 demo

Run `cargo test --lib export_demo -- --ignored` to create a synthetic `target/demo.apk`. Open it, select `classes2.dex`, search Strings for `write`, then use Calls with `Ldemo/Log;->write(I)V`. The caller is `Ldemo/Main;->run()V` at `@0001`. This fixture is for parser tests, not Android installation.

1. Drop an `.apk` or `.dex` onto the window, or press **Ctrl+O**. You can also pass a path at launch: `.\target\release\dexpeek-gui.exe 'C:\Apps\sample.apk'`.
2. Check **Overview** for counts per DEX. Leave **All DEX** selected or choose one entry, such as `classes2.dex`.
3. In **Classes** or **Strings**, type a case-sensitive substring and press **Enter**. Each tab remembers its query.
4. In **Calls**, paste `Ljava/lang/String;->length()I` without quotes and select **Find calls**.
5. Double-click a row to copy the full value, or select it and click **Copy value**. Values containing NUL are escaped so Windows keeps the text after the NUL.

The GUI renders visible rows and scans in the background. Each tab retains up to 32 MiB of results. If a notice says results were truncated, narrow the filter or use the CLI. Unicode display depends on installed fonts.

## CLI examples

Run these PowerShell examples from the cloned repository. Replace `sample.apk` with your own file. All commands also accept a standalone `.dex`.

```powershell
$dex = '.\target\release\dexpeek.exe'
& $dex info sample.apk
& $dex classes sample.apk
& $dex strings sample.apk
& $dex search sample.apk 'Welcome back'
& $dex calls sample.apk 'Ljava/lang/String;->length()I'
```

| Command | Output |
| --- | --- |
| `info` | Version, bytes, string count, defined class count and method ID count per DEX. Method IDs include external references. |
| `classes` | Class descriptors defined by the file. |
| `strings` | String IDs and escaped values. IDs are local to each DEX. |
| `search` | Literal, case-sensitive substring matches on decoded text before escaping. |
| `calls` | Caller signatures and instruction offsets for the exact target method. |

To save matches from a large APK:

```powershell
& $dex search sample.apk 'Welcome' | Set-Content -Encoding utf8 matches.txt
```

Exit codes: `0` success, including zero matches; `1` file or format error; `2` invalid arguments. Errors go to stderr. A late error can leave partial output, so check `$LASTEXITCODE` in scripts.

## Compare builds

Open the older file, switch to **Compare**, choose the new file, select **Classes** or **Strings**, then click **Compare**. **Swap** reverses the two inputs. Use the filter to narrow displayed changes. Counts cover both whole files before filtering, regardless of the single-DEX selector on other tabs.

```powershell
& $dex diff old.apk new.apk classes
& $dex diff old.dex new.apk strings
```

`-` means removed, `+` means added. Each group is sorted. No output and exit 0 means the sets match. Duplicates, local IDs, ordering and moving a class between DEX files do not count as changes. Strings include descriptors. Obfuscation can produce many changes. Comparing names cannot detect method-body edits or infer renames.

The engine limits combined retained comparison values and vector storage to 128 MiB, separate from input buffers. Invalid input, unpaired UTF-16 surrogates and over-budget comparisons return an error instead of partial differences. The GUI shows up to 32 MiB of rows; use the CLI for all changes.

## How calls work

For `Ljava/lang/String;->length()I`, `Ljava/lang/String;` is the declaring class, `length` is the method, `()` means no arguments, and `I` means an integer return value. Quote the signature in PowerShell so the shell passes it unchanged.

Example output:

```text
classes.dex: Lbq0;->toString()Ljava/lang/String; @008c
classes.dex: Lbq0;->toString()Ljava/lang/String; @0093
```

Here, one caller contains two matching instructions. Offsets are hexadecimal, measured in 16-bit code units from the start of that method's instructions. An unused method ID produces no hit. DexPeek checks explicit references, including range and polymorphic invokes. It cannot infer runtime dispatch, reflection targets, or `invoke-custom` call sites.

## Supported formats and limits

- Standard little-endian DEX versions `035`, `037`, `038`, `039`, and `040`.
- Classic APK ZIP directories with unique names and stored or deflated root entries. Requires `classes.dex`; numbered entries follow in numeric order.
- Up to 64 DEX entries, 128 MiB per DEX and 512 MiB of decoded DEX data per scan. Expanded parameter text is bounded by DEX size.
- Structural parsing only. DexPeek does not verify APK signatures, DEX checksums, or full bytecode validity.

## Contributing

To package a clean Windows x64 checkout, run `powershell -NoProfile -File scripts/package.ps1 -Version 0.3.0` with the version from `Cargo.toml`. The script builds both binaries, collects notices (including missing standard texts from SPDX), checks ZIP contents and writes a SHA-256 sidecar in `target/dist`. Packages are unsigned. Verify downloads with `Get-FileHash -Algorithm SHA256` before extracting.

[Open an issue](https://github.com/TuiLaZeroTwo/DexPeek/issues) with your OS, command, expected result and actual output. Use a minimal reproducible example you can share publicly. Please keep private APKs and sensitive strings out of reports.

```powershell
cargo fmt --check
cargo test --locked --features gui
cargo clippy --locked --features gui --all-targets -- -D warnings
```

If DexPeek helped you inspect an app, a GitHub star helps others find it.

## License

[MIT](LICENSE) © 2026 TuiLaZeroTwo
