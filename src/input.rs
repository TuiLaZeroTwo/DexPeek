use std::{
    fs::File,
    io::{self, Error, ErrorKind::InvalidData, Read, Seek, SeekFrom},
    path::Path,
};
use zip::ZipArchive;

const LIMIT: u64 = 128 * 1024 * 1024;

fn bounded(reader: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(Error::new(InvalidData, "DEX byte limit exceeded"));
    }
    Ok(bytes)
}

// Equal-length decimal suffixes sort numerically by filename without integer conversion.
fn suffix_length(name: &str) -> Option<usize> {
    let digits = name.strip_prefix("classes")?.strip_suffix(".dex")?;
    if digits.is_empty() {
        return Some(0);
    }
    if digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    (digits != "1").then_some(digits.len())
}

pub fn visit(path: &Path, mut emit: impl FnMut(&str, &[u8]) -> io::Result<()>) -> io::Result<()> {
    selected(path, "", &mut Vec::new(), |names, i, bytes| {
        emit(&names[i], bytes)
    })
}

pub(crate) fn selected(
    path: &Path,
    entry: &str,
    entries: &mut Vec<String>,
    mut emit: impl FnMut(&[String], usize, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut file = File::open(path)?;
    let mut magic = [0; 4];
    file.read_exact(&mut magic)?;
    file.rewind()?;
    if &magic == b"dex\n" {
        entries.push(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        );
        return emit(entries, 0, &bounded(file, LIMIT)?);
    }
    if &magic != b"PK\x03\x04" {
        return Err(Error::new(
            InvalidData,
            "expected standard DEX or APK at offset 0",
        ));
    }
    let mut zip = ZipArchive::new(file.try_clone()?)?;
    // ZipArchive collapses duplicate names. Android APKs use a classic ZIP directory.
    file.seek(SeekFrom::End(-22 - zip.comment().len() as i64))?;
    let mut end = [0; 12];
    file.read_exact(&mut end)?;
    if &end[..4] != b"PK\x05\x06"
        || usize::from(u16::from_le_bytes([end[10], end[11]])) != zip.len()
    {
        return Err(Error::new(
            InvalidData,
            "duplicate ZIP entries or unsupported directory",
        ));
    }
    let mut names = Vec::new();
    for name in zip.file_names() {
        if let Some(n) = suffix_length(name) {
            if names.len() == 64 {
                return Err(Error::new(InvalidData, "more than 64 DEX entries"));
            }
            names.push((n, name.to_owned()));
        }
    }
    names.sort_unstable();
    if !matches!(names.first(), Some((0, _))) {
        return Err(Error::new(InvalidData, "missing root classes.dex"));
    }
    let mut remaining = 4 * LIMIT;
    entries.extend(names.into_iter().map(|(_, name)| name));
    for (i, name) in entries.iter().enumerate() {
        if !entry.is_empty() && entry != name {
            continue;
        }
        let mut inspect = || -> io::Result<()> {
            let entry = zip.by_name(name)?;
            let size = entry.size();
            let limit = remaining.min(LIMIT);
            if size > limit {
                return Err(Error::new(InvalidData, "DEX byte limit exceeded"));
            }
            let bytes = bounded(entry, limit)?;
            if bytes.len() as u64 != size {
                return Err(Error::new(InvalidData, "incorrect DEX entry length"));
            }
            remaining -= size;
            emit(entries, i, &bytes)
        };
        inspect().map_err(|e| Error::new(e.kind(), format!("{name}: {e}")))?;
    }
    Ok(())
}

#[test]
fn duplicate_entry() {
    let path = crate::fixture::apk();
    let mut bytes = std::fs::read(&path).unwrap();
    for i in 0..bytes.len() - 12 {
        if &bytes[i..i + 12] == b"ignored2.dex" {
            bytes[i..i + 12].copy_from_slice(b"classes2.dex");
        }
    }
    std::fs::write(&path, bytes).unwrap();
    let result = visit(&path, |_, _| Ok(()));
    std::fs::remove_file(path).unwrap();
    assert!(result.is_err());
}

#[test]
fn archive_order() {
    let path = crate::fixture::apk();
    let mut names = Vec::new();
    visit(&path, |name, _| {
        names.push(name.to_owned());
        Ok(())
    })
    .unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        names,
        [
            "classes.dex",
            "classes2.dex",
            "classes10.dex",
            "classes4294967296.dex"
        ]
    );
    assert!(bounded(&b"12345"[..], 4).is_err());
}

#[test]
fn multidex_calls() {
    let path = crate::fixture::apk();
    let mut hits = vec![];
    visit(&path, |name, bytes| {
        crate::dex::Dex::parse(bytes)?.calls("Ldemo/Log;->write(I)V", |caller, pc| {
            hits.push((name.to_owned(), caller.to_owned(), pc));
            Ok(())
        })
    })
    .unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        hits,
        [(
            String::from("classes2.dex"),
            String::from("Ldemo/Main;->run()V"),
            1
        )]
    );
}
