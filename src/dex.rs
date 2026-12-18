use std::io::{Error, ErrorKind::InvalidData, Result};

fn invalid(message: impl Into<String>) -> Error {
    Error::new(InvalidData, message.into())
}

fn word(bytes: &[u8], at: usize) -> Result<u32> {
    bytes
        .get(at..)
        .and_then(|s| s.first_chunk())
        .copied()
        .map(u32::from_le_bytes)
        .ok_or_else(|| invalid(format!("missing word at {at:#x}")))
}

pub struct Dex<'a> {
    bytes: &'a [u8],
    strings: &'a [u8],
    types: &'a [u8],
    definitions: &'a [u8],
    data_start: usize,
    methods: usize,
}

impl<'a> Dex<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        if bytes.len() < 112
            || &bytes[..4] != b"dex\n"
            || !matches!(
                &bytes[4..8],
                b"035\0" | b"037\0" | b"038\0" | b"039\0" | b"040\0"
            )
        {
            return Err(invalid("expected standard DEX 035 or 037-040 at offset 0"));
        }
        for (at, expected) in [(32, bytes.len()), (36, 112), (40, 0x12345678)] {
            if word(bytes, at)? as usize != expected {
                return Err(invalid(format!("invalid header field at {at:#x}")));
            }
        }
        let mut ranges = Vec::new();
        let mut table = |at, width: usize| -> Result<&'a [u8]> {
            let count = word(bytes, at)? as usize;
            let start = word(bytes, at + 4)? as usize;
            if count == 0 && start == 0 {
                return Ok(&[]);
            }
            let bad = || invalid(format!("invalid table at header offset {at:#x}"));
            if count == 0 || start < 112 || !start.is_multiple_of(4) {
                return Err(bad());
            }
            let end = count
                .checked_mul(width)
                .and_then(|n| start.checked_add(n))
                .ok_or_else(bad)?;
            if ranges.iter().any(|&(lo, hi)| start < hi && lo < end) {
                return Err(invalid(format!(
                    "overlapping table at header offset {at:#x}"
                )));
            }
            ranges.push((start, end));
            bytes.get(start..end).ok_or_else(bad)
        };
        table(44, 1)?;
        let strings = table(56, 4)?;
        let types = table(64, 4)?;
        table(72, 12)?;
        table(80, 8)?;
        let methods = table(88, 8)?.len() / 8;
        let definitions = table(96, 32)?;
        let data = table(104, 1)?;
        let data_start = word(bytes, 108)? as usize;
        let map = word(bytes, 52)? as usize;
        if map < data_start
            || !map.is_multiple_of(4)
            || !data.len().is_multiple_of(4)
            || map >= data_start + data.len()
        {
            return Err(invalid("invalid map offset at 0x34 or data size at 0x68"));
        }
        let entries = word(bytes, map)? as usize;
        if entries == 0 || entries > (data_start + data.len() - map - 4) / 12 {
            return Err(invalid(format!("invalid map length at {map:#x}")));
        }
        Ok(Self {
            bytes,
            strings,
            types,
            definitions,
            data_start,
            methods,
        })
    }

    pub fn string_count(&self) -> u32 {
        (self.strings.len() / 4) as u32
    }

    pub fn string(&self, id: u32) -> Result<String> {
        if id >= self.string_count() {
            return Err(invalid(format!("invalid string ID {id}")));
        }
        let at = word(self.strings, id as usize * 4)? as usize;
        let end = self.data_start + word(self.bytes, 104)? as usize;
        if !(self.data_start..end).contains(&at) {
            return Err(invalid(format!("string {id} outside data at {at:#x}")));
        }
        decode(&self.bytes[at..end]).map_err(|e| invalid(format!("string {id} at {at:#x}: {e}")))
    }

    fn type_name(&self, id: u32) -> Result<String> {
        if id as usize >= self.types.len() / 4 {
            return Err(invalid(format!("invalid type ID {id}")));
        }
        self.string(word(self.types, id as usize * 4)?)
    }

    pub fn classes(&self) -> impl Iterator<Item = Result<String>> + '_ {
        self.definitions
            .as_chunks::<32>()
            .0
            .iter()
            .map(|row| self.type_name(word(row, 0)?))
    }

    pub fn info(&self) -> String {
        format!(
            "{} bytes={} strings={} classes={} methods={}",
            String::from_utf8_lossy(&self.bytes[4..7]),
            self.bytes.len(),
            self.strings.len() / 4,
            self.definitions.len() / 32,
            self.methods
        )
    }
}

fn byte(data: &mut &[u8]) -> Result<u8> {
    let (&b, rest) = data
        .split_first()
        .ok_or_else(|| invalid("truncated string"))?;
    *data = rest;
    Ok(b)
}

fn uleb(data: &mut &[u8]) -> Result<u32> {
    let mut value = 0;
    for shift in (0..=28).step_by(7) {
        let b = byte(data)?;
        if shift == 28 && b > 15 {
            break;
        }
        value |= u32::from(b & 127) << shift;
        if b < 128 {
            return Ok(value);
        }
    }
    Err(invalid("ULEB128 overflow"))
}

fn continuation(data: &mut &[u8]) -> Result<u16> {
    let b = byte(data)?;
    if b & 0xc0 != 0x80 {
        return Err(invalid("invalid MUTF-8 continuation"));
    }
    Ok(u16::from(b & 63))
}

fn decode(mut data: &[u8]) -> Result<String> {
    let count = uleb(&mut data)?;
    let mut units = Vec::new();
    for _ in 0..count {
        let first = u16::from(byte(&mut data)?);
        let unit = match first {
            1..=127 => first,
            0xc0 if byte(&mut data)? == 0x80 => 0,
            0xc2..=0xdf => ((first & 31) << 6) | continuation(&mut data)?,
            0xe0..=0xef => {
                let n = ((first & 15) << 12)
                    | (continuation(&mut data)? << 6)
                    | continuation(&mut data)?;
                if n < 0x800 {
                    return Err(invalid("overlong MUTF-8"));
                }
                n
            }
            _ => return Err(invalid("invalid MUTF-8 or early terminator")),
        };
        units.push(unit);
    }
    if byte(&mut data)? != 0 {
        return Err(invalid("missing string terminator"));
    }
    let mut text = String::new();
    for ch in char::decode_utf16(units) {
        match ch {
            Ok(c) => text.push(c),
            Err(e) => text.push_str(&format!("\\u{:04X}", e.unpaired_surrogate())),
        }
    }
    Ok(text)
}

#[test]
fn text_tables() {
    let mut b = crate::fixture::tiny();
    let d = Dex::parse(&b).unwrap();
    assert_eq!(
        d.classes().collect::<Result<Vec<_>>>().unwrap(),
        ["Ldemo/Main;"]
    );
    assert!(d.string(2).is_err());
    assert_eq!(
        decode(&[3, 192, 128, 237, 160, 189, 237, 184, 128, 0]).unwrap(),
        "\0😀"
    );
    assert_eq!(decode(&[1, 237, 160, 128, 0]).unwrap(), "\\uD800");
    for data in [
        &[1, 65][..],
        &[2, 65, 0],
        &[1, 192, 129, 0],
        &[1, 224, 128, 128, 0],
        &[1, 194, 65, 0],
        &[0, 65, 0],
    ] {
        assert!(decode(data).is_err(), "{data:?}");
    }
    assert!(uleb(&mut &[255, 255, 255, 255, 16][..]).is_err());
    b[112..116].fill(0);
    assert!(Dex::parse(&b).unwrap().string(0).is_err());
}

#[test]
fn overlapping_tables() {
    let mut b = crate::fixture::tiny();
    b[56..60].copy_from_slice(&3u32.to_le_bytes());
    assert!(Dex::parse(&b).is_err());
}

#[test]
fn header_bounds() {
    let mut b = crate::fixture::tiny();
    assert_eq!(
        Dex::parse(&b).unwrap().info(),
        "035 bytes=272 strings=2 classes=1 methods=0"
    );
    for len in 0..112 {
        assert!(Dex::parse(&b[..len]).is_err());
    }
    for (at, value) in [
        (0, 0u32),
        (4, 0),
        (32, 111),
        (36, 0),
        (40, 1),
        (52, 273),
        (60, 113),
        (100, 268),
        (108, 0),
    ] {
        let mut bad = b.clone();
        bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
        assert!(Dex::parse(&bad).is_err(), "field {at}");
    }
    b[56..60].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Dex::parse(&b).is_err());
}
