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
        let table = |at, width: usize| -> Result<&'a [u8]> {
            let count = word(bytes, at)? as usize;
            let start = word(bytes, at + 4)? as usize;
            if count == 0 && start == 0 {
                return Ok(&[]);
            }
            let bad = || invalid(format!("invalid table at header offset {at:#x}"));
            if count == 0 || start < 112 || start % 4 != 0 {
                return Err(bad());
            }
            let end = count
                .checked_mul(width)
                .and_then(|n| start.checked_add(n))
                .ok_or_else(bad)?;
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
        if map < data_start || map % 4 != 0 || data.len() % 4 != 0 || map >= data_start + data.len()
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
