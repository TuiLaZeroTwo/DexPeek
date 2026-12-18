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

pub struct Summary {
    pub version: u8,
    pub bytes: u64,
    pub strings: u64,
    pub classes: u64,
    pub methods: u64,
}

pub struct Dex<'a> {
    bytes: &'a [u8],
    strings: &'a [u8],
    types: &'a [u8],
    definitions: &'a [u8],
    data_start: usize,
    methods: &'a [[u8; 8]],
    protos: &'a [[u8; 12]],
    data: &'a [u8],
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
        let protos = table(72, 12)?.as_chunks().0;
        table(80, 8)?;
        let methods = table(88, 8)?.as_chunks().0;
        if methods.len() > 65536 || protos.len() > 65535 {
            return Err(invalid("oversized method or prototype table at 0x48/0x58"));
        }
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
            protos,
            data,
        })
    }

    pub fn string_count(&self) -> u32 {
        (self.strings.len() / 4) as u32
    }

    pub fn string(&self, id: u32) -> Result<String> {
        self.read_string(id, None)
    }

    fn read_string(&self, id: u32, limit: Option<usize>) -> Result<String> {
        if id >= self.string_count() {
            return Err(invalid(format!("invalid string ID {id}")));
        }
        let at = word(self.strings, id as usize * 4)? as usize;
        let end = self.data_start + word(self.bytes, 104)? as usize;
        if !(self.data_start..end).contains(&at) {
            return Err(invalid(format!("string {id} outside data at {at:#x}")));
        }
        decode_text(&self.bytes[at..end], limit)
            .map_err(|e| invalid(format!("string {id} at {at:#x}: {e}")))
    }

    pub(crate) fn comparison_values(
        &self,
        classes: bool,
        mut limit: usize,
        mut add: impl FnMut(String) -> Result<usize>,
    ) -> Result<()> {
        for ty in self.types.as_chunks::<4>().0 {
            let id = u32::from_le_bytes(*ty);
            if id >= self.string_count() {
                return Err(invalid(format!("invalid descriptor string {id}")));
            }
        }
        for id in 0..self.string_count() {
            if classes {
                let off = word(self.strings, id as usize * 4)?;
                let mut data = self.data_at(off, 1)?;
                let count = uleb(&mut data)?;
                if count as usize >= data.len() {
                    return Err(invalid(format!("invalid string length at {off:#x}")));
                }
            } else {
                limit = add(self.read_string(id, Some(limit))?)?;
            }
        }
        for row in self.definitions.as_chunks::<32>().0 {
            let id = word(row, 0)? as usize;
            if id >= self.types.len() / 4 {
                return Err(invalid(format!("invalid type ID {id}")));
            }
            if classes {
                limit = add(self.read_string(word(self.types, id * 4)?, Some(limit))?)?;
            }
        }
        Ok(())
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

    fn data_at(&self, off: u32, alignment: u32) -> Result<&'a [u8]> {
        if off.is_multiple_of(alignment)
            && let Some(i) = (off as usize).checked_sub(self.data_start)
            && i < self.data.len()
        {
            return Ok(&self.data[i..]);
        }
        Err(invalid(format!("invalid data offset {off:#x}")))
    }

    fn signature(&self, id: u32) -> Result<String> {
        let row = self
            .methods
            .get(id as usize)
            .ok_or_else(|| invalid(format!("invalid method {id}")))?;
        let pair = word(row, 0)?;
        let proto = self
            .protos
            .get((pair >> 16) as usize)
            .ok_or_else(|| invalid(format!("invalid prototype for method {id}")))?;
        let mut sig = format!(
            "{}->{}(",
            self.type_name(pair & 65535)?,
            self.string(word(row, 4)?)?
        );
        let off = word(proto, 8)?;
        if off != 0 {
            let list = self.data_at(off, 4)?;
            let count = word(list, 0)? as usize;
            if count > 65535 || count > (list.len() - 4) / 2 {
                return Err(invalid(format!("bad parameter list at {off:#x}")));
            }
            for &p in &list[4..].as_chunks::<2>().0[..count] {
                sig.push_str(&self.type_name(u16::from_le_bytes(p).into())?);
                if sig.len() > self.bytes.len() {
                    return Err(invalid(format!("oversized method signature {id}")));
                }
            }
        }
        sig.push(')');
        sig.push_str(&self.type_name(word(proto, 4)?)?);
        Ok(sig)
    }

    fn bodies(&self) -> Result<Vec<(u32, &'a [u8])>> {
        let mut bodies = Vec::new();
        let fields = word(self.bytes, 80)?;
        let mut remaining = self.methods.len();
        for row in self.definitions.as_chunks::<32>().0 {
            let off = word(row, 24)?;
            if off == 0 {
                continue;
            }
            let mut data = self.data_at(off, 1)?;
            let mut next =
                || uleb(&mut data).map_err(|e| invalid(format!("class data at {off:#x}: {e}")));
            let counts = [next()?, next()?, next()?, next()?];
            for (group, count) in counts.into_iter().enumerate() {
                let method = group >= 2;
                let limit = if method {
                    self.methods.len() as u32
                } else {
                    fields
                };
                if count > limit {
                    return Err(invalid(format!("bad member count at {off:#x}")));
                }
                if method {
                    remaining = remaining
                        .checked_sub(count as usize)
                        .ok_or_else(|| invalid(format!("excess methods at {off:#x}")))?;
                }
                let mut id = 0u32;
                for index in 0..count {
                    let delta = next()?;
                    id = id
                        .checked_add(delta)
                        .filter(|&n| n < limit && (index == 0 || delta != 0))
                        .ok_or_else(|| invalid(format!("invalid member at {off:#x}")))?;
                    next()?; // access flags
                    if !method {
                        continue;
                    }
                    if word(&self.methods[id as usize], 0)? & 0xffff != word(row, 0)? {
                        return Err(invalid(format!("wrong owner for method {id} at {off:#x}")));
                    }
                    let code = next()?;
                    if code == 0 {
                        continue;
                    }
                    let item = self.data_at(code, 4)?;
                    let units = word(item, 12)? as usize;
                    if units > (item.len() - 16) / 2 {
                        return Err(invalid(format!("truncated instructions at {code:#x}")));
                    }
                    bodies.push((id, &item[16..16 + units * 2]));
                }
            }
        }
        Ok(bodies)
    }

    pub fn calls(&self, target: &str, mut emit: impl FnMut(&str, u32) -> Result<()>) -> Result<()> {
        let mut wanted = None;
        for id in 0..self.methods.len() {
            if self.signature(id as u32)? == target {
                wanted = Some(id as u16);
                break;
            }
        }
        let Some(wanted) = wanted else {
            return Ok(());
        };
        let version = u16::from(self.bytes[5] - b'0') * 10 + u16::from(self.bytes[6] - b'0');
        for (caller, body) in self.bodies()? {
            let mut name = None;
            for (pc, id) in crate::code::invokes(body, version)
                .map_err(|e| invalid(format!("method {caller}: {e}")))?
            {
                if id as usize >= self.methods.len() {
                    return Err(invalid(format!(
                        "invalid method {id} at @{pc:04x} in {caller}"
                    )));
                }
                if id == wanted {
                    if name.is_none() {
                        name = Some(self.signature(caller)?);
                    }
                    if let Some(sig) = &name {
                        emit(sig, pc)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn summary(&self) -> Summary {
        Summary {
            version: (self.bytes[5] - b'0') * 10 + self.bytes[6] - b'0',
            bytes: self.bytes.len() as u64,
            strings: self.string_count().into(),
            classes: (self.definitions.len() / 32) as u64,
            methods: self.methods.len() as u64,
        }
    }

    pub fn info(&self) -> String {
        let s = self.summary();
        format!(
            "{:03} bytes={} strings={} classes={} methods={}",
            s.version, s.bytes, s.strings, s.classes, s.methods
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

#[cfg(test)]
fn decode(data: &[u8]) -> Result<String> {
    decode_text(data, None)
}

fn decode_text(mut data: &[u8], limit: Option<usize>) -> Result<String> {
    let count = uleb(&mut data)?;
    let mut text = String::new();
    let mut high = None;
    let max = limit.unwrap_or(usize::MAX);
    let budget = || invalid("comparison memory limit exceeded");
    if count as usize > max {
        return Err(budget());
    }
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
        let mut pair = [unit, 0];
        let mut len = 1;
        if let Some(prev) = high.take() {
            pair[0] = prev;
            if !(0xd800..=0xdbff).contains(&unit) {
                pair[1] = unit;
                len = 2;
            }
        } else if (0xd800..=0xdbff).contains(&unit) {
            high = Some(unit);
            continue;
        }
        if (0xd800..=0xdbff).contains(&unit) {
            high = Some(unit);
        }
        for ch in char::decode_utf16(pair[..len].iter().copied()) {
            match ch {
                Ok(c) => {
                    let need = text.len() + c.len_utf8();
                    if need > max {
                        return Err(budget());
                    }
                    if need > text.capacity() {
                        let target = need.max((text.capacity() * 2).max(16)).min(max);
                        text.try_reserve_exact(target - text.len())
                            .map_err(|_| budget())?;
                    }
                    text.push(c);
                }
                Err(_) if limit.is_some() => {
                    return Err(invalid("unpaired surrogate in comparison"));
                }
                Err(e) => text.push_str(&format!("\\u{:04X}", e.unpaired_surrogate())),
            }
        }
    }
    if byte(&mut data)? != 0 {
        return Err(invalid("missing string terminator"));
    }
    if let Some(last) = high {
        if limit.is_some() {
            return Err(invalid("unpaired surrogate in comparison"));
        }
        text.push_str(&format!("\\u{last:04X}"));
    }
    Ok(text)
}

#[test]
fn budget_before_decode() {
    assert!(decode_text(&[3, 65, 66, 67, 0], Some(2)).is_err());
    assert_eq!(decode_text(&[1, 192, 128, 0], Some(1)).unwrap(), "\0");
    assert!(decode_text(&[1, 237, 160, 128, 0], Some(8)).is_err());
}

#[test]
fn wrong_method_owner() {
    let mut b = crate::fixture::calls();
    b[288] = 0; // Log.write declared in Main's class data
    assert!(Dex::parse(&b).unwrap().bodies().is_err());
}

#[test]
fn method_tables() {
    let mut b = crate::fixture::calls();
    let d = Dex::parse(&b).unwrap();
    assert_eq!(d.signature(0).unwrap(), "Ldemo/Log;->write(I)V");
    assert_eq!(d.signature(1).unwrap(), "Ldemo/Log;->write(J)V");
    assert_eq!(d.signature(2).unwrap(), "Ldemo/Main;->run()V");
    assert_eq!(
        d.bodies().unwrap(),
        [(2, &[18, 0, 113, 16, 0, 0, 0, 0, 14, 0][..])]
    );
    b[304..308].fill(255);
    assert!(Dex::parse(&b).unwrap().bodies().is_err());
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
