mod code;
mod dex;
#[cfg(test)]
mod fixture;
use dex::Dex;
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

fn report(dex: &Dex, name: &str, cmd: &str, query: &str, mut out: impl Write) -> io::Result<()> {
    match cmd {
        "info" => writeln!(out, "{name}: {}", dex.info())?,
        "calls" => dex.calls(query, |sig, pc| {
            writeln!(out, "{name}: {} @{pc:04x}", sig.escape_debug())
        })?,
        "classes" => {
            for class in dex.classes() {
                writeln!(out, "{name}: {}", class?.escape_debug())?;
            }
        }
        _ => {
            for id in 0..dex.string_count() {
                let value = dex.string(id)?;
                if value.contains(query) {
                    writeln!(out, "{name}: {id} {}", value.escape_debug())?;
                }
            }
        }
    }
    Ok(())
}

fn run(path: &Path, cmd: &str, query: &str) -> io::Result<()> {
    const LIMIT: u64 = 128 * 1024 * 1024;
    let mut bytes = Vec::new();
    File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "DEX exceeds 128 MiB",
        ));
    }
    let dex = Dex::parse(&bytes)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    report(&dex, &name, cmd, query, io::stdout().lock())
}

#[test]
fn call_rows() {
    let b = fixture::calls();
    let d = Dex::parse(&b).unwrap();
    let mut out = Vec::new();
    report(&d, "x", "calls", "Ldemo/Log;->write(I)V", &mut out).unwrap();
    assert_eq!(out, b"x: Ldemo/Main;->run()V @0001\n");
    assert!(code::valid_target(
        "Ldemo/Log;-><init>([[ILjava/lang/String;)V"
    ));
    for bad in [
        "log",
        "Lx;->f()",
        "Lx;->f(V)V",
        "Lx;->f()[V",
        "Lx;->f()II",
        "L;->f()V",
    ] {
        assert!(!code::valid_target(bad));
    }
}

#[test]
fn output_rows() {
    let b = fixture::tiny();
    let d = Dex::parse(&b).unwrap();
    for (cmd, query, expected) in [
        ("classes", "", "x: Ldemo/Main;\n"),
        ("strings", "", "x: 0 Ldemo/Main;\nx: 1 Ljava/lang/Object;\n"),
        ("search", "Main", "x: 0 Ldemo/Main;\n"),
        ("search", "main", ""),
    ] {
        let mut out = Vec::new();
        report(&d, "x", cmd, query, &mut out).unwrap();
        assert_eq!(out, expected.as_bytes());
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (cmd, path, query) = match args.as_slice() {
        [cmd, path] if matches!(cmd.to_str(), Some("info" | "strings" | "classes")) => {
            (cmd.to_str().unwrap_or_default(), PathBuf::from(path), "")
        }
        [cmd, path, q] if cmd == "search" && q.to_str().is_some_and(|s| !s.is_empty()) => (
            "search",
            PathBuf::from(path),
            q.to_str().unwrap_or_default(),
        ),
        [cmd, path, q] if cmd == "calls" && q.to_str().is_some_and(code::valid_target) => {
            ("calls", PathBuf::from(path), q.to_str().unwrap_or_default())
        }
        _ => {
            eprintln!(
                "usage: dexpeek <info|classes|strings> FILE\n       dexpeek search FILE TEXT\n       dexpeek calls FILE 'Ldemo/Log;->write(I)V'"
            );
            return ExitCode::from(2);
        }
    };
    match run(&path, cmd, query) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{}: {err}", path.display());
            ExitCode::FAILURE
        }
    }
}
