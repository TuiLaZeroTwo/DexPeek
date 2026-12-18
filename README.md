# dexpeek

Read-only DEX and APK inspector. Build with stable Rust (`cargo build --release`); run tests with `cargo test`.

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
