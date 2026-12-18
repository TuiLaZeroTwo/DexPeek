use crate::{dex::Dex, input};
use std::{cmp::Ordering, io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Classes,
    Strings,
}
type Values = Vec<Box<str>>;
pub struct Diff {
    pub removed: Values,
    pub added: Values,
}

pub fn compare(old: &Path, new: &Path, kind: Kind) -> io::Result<Diff> {
    limited(old, new, kind, 128 * 1024 * 1024)
}

fn limited(old: &Path, new: &Path, kind: Kind, mut remaining: usize) -> io::Result<Diff> {
    let mut collect = |path: &Path| {
        let mut values = Values::new();
        input::visit(path, |_, bytes| {
            Dex::parse(bytes)?.comparison_values(kind == Kind::Classes, remaining, |value| {
                let room = || io::Error::other("comparison memory limit exceeded");
                remaining = remaining.checked_sub(value.len()).ok_or_else(room)?;
                if values.len() == values.capacity() {
                    let count =
                        (remaining / size_of::<Box<str>>()).min(values.capacity().clamp(64, 8192));
                    if count == 0 {
                        return Err(room());
                    }
                    values.try_reserve_exact(count).map_err(|_| room())?;
                    remaining -= count * size_of::<Box<str>>();
                }
                values.push(value.into_boxed_str());
                Ok(remaining)
            })
        })
        .map_err(|e| {
            io::Error::new(
                e.kind(),
                format!(
                    "{}: {e}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
            )
        })?;
        Ok::<_, io::Error>(values)
    };
    Ok(difference(collect(old)?, collect(new)?))
}

fn difference(mut old: Values, mut new: Values) -> Diff {
    for list in [&mut old, &mut new] {
        list.sort_unstable();
        list.dedup();
    }
    // Compact unmatched values into the front of each sorted vector.
    let (mut i, mut j, mut common) = (0, 0, 0);
    while i < old.len() && j < new.len() {
        match old[i].cmp(&new[j]) {
            Ordering::Less => {
                old.swap(i - common, i);
                i += 1;
            }
            Ordering::Greater => {
                new.swap(j - common, j);
                j += 1;
            }
            Ordering::Equal => {
                i += 1;
                j += 1;
                common += 1;
            }
        }
    }
    old.drain(i - common..i);
    new.drain(j - common..j);
    Diff {
        removed: old,
        added: new,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture;
    #[test]
    fn corrupt_other_table() {
        let apk = fixture::apk();
        let dex = apk.with_extension("dex");
        for (at, kind) in [
            (116, Kind::Classes),
            (128, Kind::Strings),
            (124, Kind::Strings),
        ] {
            let mut b = fixture::tiny();
            b[at..at + 4].fill(255);
            std::fs::write(&dex, b).unwrap();
            assert!(compare(&apk, &dex, kind).is_err(), "{at}");
        }
        std::fs::remove_file(apk).unwrap();
        std::fs::remove_file(dex).unwrap();
    }

    #[test]
    fn exact_sets() {
        let values = |v: &[&str]| v.iter().map(|s| Box::<str>::from(*s)).collect();
        let d = difference(
            values(&["A", "B", "B", "", "\0", "Chào"]),
            values(&["C", "B", "Chào", "\0", ""]),
        );
        assert_eq!(d.removed, values(&["A"]));
        assert_eq!(d.added, values(&["C"]));
    }
    #[test]
    fn across_dex_files() {
        let apk = fixture::apk();
        let dex = apk.with_extension("dex");
        std::fs::write(&dex, fixture::tiny()).unwrap();
        let classes = compare(&apk, &dex, Kind::Classes).unwrap();
        assert!(classes.added.is_empty() && classes.removed.is_empty());
        let forward = compare(&dex, &apk, Kind::Strings).unwrap();
        assert_eq!(forward.added.len(), 8);
        assert_eq!(
            forward.added,
            compare(&apk, &dex, Kind::Strings).unwrap().removed
        );
        assert!(limited(&dex, &apk, Kind::Strings, 32).is_err());
        std::fs::write(&dex, b"bad").unwrap();
        assert!(compare(&apk, &dex, Kind::Classes).is_err());
        std::fs::remove_file(apk).unwrap();
        std::fs::remove_file(dex).unwrap();
    }
}
