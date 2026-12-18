pub mod code;
pub mod dex;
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
}

pub struct Row {
    pub entry: usize,
    pub index: u32,
    pub value: Box<str>,
}

const CAP: usize = 32 * 1024 * 1024;
#[derive(Default)]
pub struct Results {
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

pub fn scan(path: &Path, tab: Tab, entry: &str, query: &str) -> Results {
    let mut result = Results::default();
    let status = input::visit(path, |name, bytes| {
        let i = result.entries.len();
        result.entries.push(name.to_owned());
        if !entry.is_empty() && entry != name {
            return Ok(());
        }
        let dex = dex::Dex::parse(bytes)?;
        match tab {
            Tab::Overview => result.push(i, 0, dex.info())?,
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
    if !result.truncated {
        result.error = status.err().map(|e| e.to_string());
    }
    result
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
