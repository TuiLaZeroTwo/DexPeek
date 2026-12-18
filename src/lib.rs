pub mod code;
pub mod dex;
pub mod diff;
#[cfg(test)]
mod fixture;
pub mod input;

use std::{io, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Overview,
    Classes,
    Strings,
    Calls,
    Compare,
}

pub struct Row {
    pub entry: usize,
    pub index: u32,
    pub value: Box<str>,
}

const CAP: usize = 32 * 1024 * 1024;
#[derive(Default)]
pub struct Results {
    pub totals: [u64; 4],
    pub entries: Vec<String>,
    pub rows: Vec<Row>,
    pub error: Option<String>,
    pub truncated: bool,
    text_bytes: usize,
}

impl Results {
    fn push(&mut self, entry: usize, index: u32, value: String) -> io::Result<()> {
        let capacity = self.rows.capacity();
        let next = if self.rows.len() == capacity {
            (capacity + 4096).min(2 * capacity.max(64))
        } else {
            capacity
        };
        if self.text_bytes + value.len() + next * size_of::<Row>() > CAP {
            self.truncated = true;
            return Err(io::Error::other("Result limit reached"));
        }
        if next > capacity {
            self.rows.reserve_exact(next - capacity);
        }
        self.text_bytes += value.len();
        self.rows.push(Row {
            entry,
            index,
            value: value.into_boxed_str(),
        });
        Ok(())
    }
}

pub fn compare_page(old: &Path, new: &Path, kind: diff::Kind, filter: &str) -> Results {
    let mut result = Results::default();
    let changes = match diff::compare(old, new, kind) {
        Ok(d) => d,
        Err(e) => {
            result.error = Some(e.to_string());
            return result;
        }
    };
    comparison_rows(changes, filter, 0)
}

fn comparison_rows(changes: diff::Diff, filter: &str, used: usize) -> Results {
    let mut result = Results {
        entries: vec!["- Removed".into(), "+ Added".into()],
        text_bytes: used + 2 * size_of::<String>() + 16,
        ..Default::default()
    };
    result.totals = [
        changes.removed.len() as u64,
        changes.added.len() as u64,
        0,
        0,
    ];
    for (i, list) in [changes.removed, changes.added].into_iter().enumerate() {
        for item in list {
            if item.contains(filter) && result.push(i, 0, item.into_string()).is_err() {
                return result;
            }
        }
    }
    result
}

pub fn scan(path: &Path, tab: Tab, entry: &str, query: &str) -> Results {
    let mut result = Results::default();
    let mut entries = Vec::new();
    let status = input::selected(path, entry, &mut entries, |names, i, bytes| {
        if result.text_bytes == 0 {
            result.text_bytes =
                std::mem::size_of_val(names) + names.iter().map(String::capacity).sum::<usize>();
        }
        let dex = dex::Dex::parse(bytes)?;
        match tab {
            Tab::Compare => return Err(io::Error::other("Choose a second input")),
            Tab::Overview => {
                let s = dex.summary();
                for (sum, n) in result
                    .totals
                    .iter_mut()
                    .zip([s.bytes, s.strings, s.classes, s.methods])
                {
                    *sum += n;
                }
                result.push(i, 0, dex.info())?;
            }
            Tab::Classes => {
                for class in dex.classes() {
                    let s = class?;
                    if s.contains(query) {
                        result.push(i, 0, s)?;
                    }
                }
            }
            Tab::Strings => {
                for id in 0..dex.string_count() {
                    let s = dex.string(id)?;
                    if s.contains(query) {
                        result.push(i, id, s)?;
                    }
                }
            }
            Tab::Calls => dex.calls(query, |name, pc| result.push(i, pc, name.to_owned()))?,
        }
        Ok(())
    });
    result.entries = entries;
    if !result.truncated {
        result.error = status.err().map(|e| e.to_string());
    }
    result
}

#[test]
fn truncated_counts_stay_exact() {
    let d = diff::Diff {
        removed: vec!["old".into()],
        added: vec!["new".into(), "next".into()],
    };
    let page = comparison_rows(d, "", CAP - 100);
    assert!(page.truncated);
    assert_eq!(page.totals, [1, 2, 0, 0]);
}

#[test]
fn compare_results() {
    let apk = fixture::apk();
    let dex = apk.with_extension("dex");
    std::fs::write(&dex, fixture::tiny()).unwrap();
    let result = compare_page(&dex, &apk, diff::Kind::Strings, "write");
    assert_eq!(result.totals, [0, 8, 0, 0]);
    assert_eq!(result.rows.len(), 1);
    assert_eq!(
        compare_page(&apk, &dex, diff::Kind::Strings, "").totals,
        [8, 0, 0, 0]
    );
    std::fs::remove_file(&dex).unwrap();
    assert!(
        compare_page(&apk, &dex, diff::Kind::Strings, "")
            .error
            .is_some()
    );
    std::fs::remove_file(apk).unwrap();
}

#[test]
fn summary_matches_info() {
    let b = fixture::tiny();
    let s = dex::Dex::parse(&b).unwrap().summary();
    assert_eq!(
        (s.version, s.bytes, s.strings, s.classes, s.methods),
        (35, 272, 2, 1, 0)
    );
    let path = fixture::apk();
    let data = scan(&path, Tab::Overview, "classes2.dex", "");
    std::fs::remove_file(path).unwrap();
    assert_eq!(data.totals, [532, 10, 1, 3]);
}

#[test]
fn recover_entry() {
    let path = fixture::apk();
    let mut bytes = std::fs::read(&path).unwrap();
    let pos = bytes.windows(8).rposition(|w| w == b"dex\n035\0").unwrap();
    bytes[pos] = 0;
    std::fs::write(&path, bytes).unwrap();
    let overview = scan(&path, Tab::Overview, "", "");
    assert!(overview.error.is_some());
    assert_eq!(overview.entries.len(), 4);
    let filtered = scan(&path, Tab::Strings, "classes2.dex", "write");
    std::fs::remove_file(path).unwrap();
    assert_eq!(filtered.rows.len(), 1);
    assert!(filtered.text_bytes > 5);
}

#[test]
fn filtered_scan() {
    let path = fixture::apk();
    let result = scan(&path, Tab::Strings, "classes2.dex", "write");
    assert_eq!(result.rows.len(), 1);
    assert_eq!(&*result.rows[0].value, "write");
    assert_eq!(scan(&path, Tab::Overview, "", "").rows.len(), 4);
    assert_eq!(
        scan(&path, Tab::Calls, "", "Ldemo/Log;->write(I)V")
            .rows
            .len(),
        1
    );
    assert!(scan(&path, Tab::Classes, "", "missing").rows.is_empty());
    std::fs::remove_file(&path).unwrap();
    assert!(scan(&path, Tab::Overview, "", "").error.is_some());
}

#[test]
fn capped_rows() {
    let mut result = Results::default();
    assert!(result.push(0, 0, "x".repeat(CAP)).is_err());
    assert!(result.truncated && result.rows.is_empty());
}
