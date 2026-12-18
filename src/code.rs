use std::io::{Error, ErrorKind::InvalidData, Result};

fn descriptor(s: &str) -> Option<&str> {
    let base = s.trim_start_matches('[');
    if s.len() - base.len() > 255 {
        return None;
    }
    match base.as_bytes().first()? {
        b'L' => {
            let (path, tail) = base[1..].split_once(';')?;
            if path.split('/').any(str::is_empty)
                || path.contains(['.', '[', '(', ')'])
                || path.chars().any(char::is_control)
            {
                None
            } else {
                Some(tail)
            }
        }
        b'Z' | b'B' | b'C' | b'S' | b'I' | b'J' | b'F' | b'D' => Some(&base[1..]),
        _ => None,
    }
}

pub fn valid_target(s: &str) -> bool {
    let Some((owner, rest)) = s.split_once("->") else {
        return false;
    };
    let Some((name, mut args)) = rest.split_once('(') else {
        return false;
    };
    if !owner.starts_with(['L', '['])
        || descriptor(owner) != Some("")
        || name.is_empty()
        || name.contains(['.', '/', ';', '[', ')'])
        || name.chars().any(char::is_control)
    {
        return false;
    }
    while !args.starts_with(')') {
        let Some(tail) = descriptor(args) else {
            return false;
        };
        args = tail;
    }
    &args[1..] == "V" || descriptor(&args[1..]) == Some("")
}

pub fn invokes(bytes: &[u8], version: u16) -> Result<Vec<(u32, u16)>> {
    let (units, trailing) = bytes.as_chunks::<2>();
    if !trailing.is_empty() {
        return Err(Error::new(InvalidData, "odd instruction byte length"));
    }
    let mut hits = Vec::new();
    let mut pc = 0;
    while pc < units.len() {
        let [op, tag] = units[pc];
        let bad = || {
            Error::new(
                InvalidData,
                format!("invalid or truncated opcode {op:#x} at @{pc:04x}"),
            )
        };
        let read = |i: usize| {
            units
                .get(pc + i)
                .copied()
                .map(u16::from_le_bytes)
                .ok_or_else(bad)
        };
        // Widths in 16-bit code units, including inline payloads.
        let width = match op {
            0 if tag != 0 => {
                if !pc.is_multiple_of(2) {
                    return Err(bad());
                }
                let n = u64::from(read(1)?);
                let size = match tag {
                    1 => 4 + 2 * n,
                    2 => 2 + 4 * n,
                    3 if matches!(n, 1 | 2 | 4 | 8) => {
                        let count = u64::from(read(2)?) | (u64::from(read(3)?) << 16);
                        4 + (count * n).div_ceil(2)
                    }
                    _ => return Err(bad()),
                };
                usize::try_from(size).map_err(|_| bad())?
            }
            0
            | 1
            | 4
            | 7
            | 0x0a..=0x12
            | 0x1d
            | 0x1e
            | 0x21
            | 0x27
            | 0x28
            | 0x7b..=0x8f
            | 0xb0..=0xcf => 1,
            2
            | 5
            | 8
            | 0x13
            | 0x15
            | 0x16
            | 0x19
            | 0x1a
            | 0x1c
            | 0x1f
            | 0x20
            | 0x22
            | 0x23
            | 0x29
            | 0x2d..=0x3d
            | 0x44..=0x6d
            | 0x90..=0xaf
            | 0xd0..=0xe2 => 2,
            3 | 6 | 9 | 0x14 | 0x17 | 0x1b | 0x24..=0x26 | 0x2a..=0x2c => 3,
            0x18 => 5,
            0x6e..=0x72 | 0x74..=0x78 => {
                hits.push((pc as u32, read(1)?));
                3
            }
            0xfa | 0xfb if version >= 38 => {
                hits.push((pc as u32, read(1)?));
                4
            }
            0xfc | 0xfd if version >= 38 => 3,
            0xfe | 0xff if version >= 39 => 2,
            _ => return Err(bad()),
        };
        if width > units.len() - pc {
            return Err(bad());
        }
        pc += width;
    }
    Ok(hits)
}

#[test]
fn invoke_sites() {
    let b = crate::fixture::calls();
    let d = crate::dex::Dex::parse(&b).unwrap();
    let mut hits = vec![];
    for target in ["Ldemo/Log;->write(I)V", "Ldemo/Log;->write(J)V"] {
        d.calls(target, |name, pc| {
            hits.push((name.to_owned(), pc));
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(hits, [(String::from("Ldemo/Main;->run()V"), 1)]);
    assert_eq!(invokes(&[0x77, 1, 3, 0, 0, 0], 35).unwrap(), [(0, 3)]);
    assert!(
        invokes(&[0, 3, 1, 0, 6, 0, 0, 0, 0x71, 0, 1, 0, 0, 0], 35)
            .unwrap()
            .is_empty()
    );
    for payload in [1, 2] {
        assert!(
            invokes(&[0, payload, 1, 0, 0x71, 0, 0, 0, 0, 0, 0, 0], 35)
                .unwrap()
                .is_empty()
        );
    }
    assert!(invokes(&[0x71, 0], 35).is_err());
    let poly = [0xfc, 0, 0, 0, 0, 0, 0xfa, 0, 2, 0, 0, 0, 0, 0];
    assert_eq!(invokes(&poly, 38).unwrap(), [(3, 2)]);
    assert!(invokes(&poly, 37).is_err());
}
