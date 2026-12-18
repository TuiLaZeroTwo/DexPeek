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

fn run(path: &Path) -> io::Result<()> {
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
    writeln!(io::stdout().lock(), "{name}: {}", dex.info())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let path = match args.as_slice() {
        [cmd, path] if cmd == "info" => PathBuf::from(path),
        _ => {
            eprintln!("usage: dexpeek info FILE.dex");
            return ExitCode::from(2);
        }
    };
    match run(&path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{}: {err}", path.display());
            ExitCode::FAILURE
        }
    }
}
