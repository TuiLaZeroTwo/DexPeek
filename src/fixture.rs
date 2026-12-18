#[test]
#[ignore = "exports synthetic demo inputs into target"]
fn export_demo() {
    let path = apk();
    std::fs::copy(&path, "target/demo.apk").unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::write("target/before.dex", tiny()).unwrap();
    std::fs::write("target/after.dex", calls()).unwrap();
}

pub fn apk() -> std::path::PathBuf {
    use std::{fs::File, io::Write};
    use zip::{
        CompressionMethod::{Deflated, Stored},
        write::SimpleFileOptions,
    };
    let path = std::env::temp_dir().join(format!(
        "dexpeek-{}-{:?}.apk",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut zip = zip::ZipWriter::new(File::create_new(&path).unwrap());
    for (name, mode, bytes) in [
        ("classes10.dex", Stored, tiny()),
        ("classes4294967296.dex", Stored, tiny()),
        ("classes2.dex", Deflated, calls()),
        ("ignored2.dex", Stored, tiny()),
        ("assets/classes.dex", Stored, vec![]),
        ("classes.dex", Stored, tiny()),
    ] {
        zip.start_file(name, SimpleFileOptions::default().compression_method(mode))
            .unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();
    path
}

pub fn calls() -> Vec<u8> {
    let mut b = vec![0; 320];
    b[..8].copy_from_slice(b"dex\n035\0");
    fn put(b: &mut [u8], at: usize, words: &[u32]) {
        for (dest, n) in b[at..].chunks_mut(4).zip(words) {
            dest.copy_from_slice(&n.to_le_bytes());
        }
    }
    put(&mut b, 56, &[10, 112, 6, 152, 3, 176, 0, 0, 3, 212, 1, 236]);
    put(&mut b, 152, &[0, 1, 2, 3, 4, 5]);
    put(&mut b, 176, &[5, 5, 0, 6, 5, 268, 7, 5, 276]);
    put(&mut b, 212, &[0x10002, 9, 0x20002, 9, 3, 8]);
    put(&mut b, 236, &[3, 1, 4, 0, u32::MAX, 0, 284, 0]);
    put(&mut b, 268, &[1, 0, 1, 1]);
    b[284..292].copy_from_slice(&[0, 0, 1, 0, 2, 9, 0xa4, 2]);
    put(&mut b, 292, &[1, 1, 0, 5]);
    b[308..318].copy_from_slice(&[18, 0, 113, 16, 0, 0, 0, 0, 14, 0]);
    for (i, s) in [
        "I",
        "J",
        "Ldemo/Log;",
        "Ldemo/Main;",
        "Ljava/lang/Object;",
        "V",
        "VI",
        "VJ",
        "run",
        "write",
    ]
    .iter()
    .enumerate()
    {
        let pos = b.len() as u32;
        put(&mut b, 112 + 4 * i, &[pos]);
        b.push(s.len() as u8);
        b.extend(s.as_bytes());
        b.push(0);
    }
    b.resize(b.len().next_multiple_of(4), 0);
    let map = b.len() as u32;
    for v in [
        11u32, 0, 1, 0, 1, 10, 112, 2, 6, 152, 3, 3, 176, 5, 3, 212, 6, 1, 236, 0x1001, 2, 268,
        0x2000, 1, 284, 0x2001, 1, 292, 0x2002, 10, 320, 0x1000, 1, map,
    ] {
        b.extend(v.to_le_bytes());
    }
    let size = b.len() as u32;
    put(&mut b, 32, &[size, 112, 0x12345678, 0, 0, map]);
    put(&mut b, 104, &[size - 268, 268]);
    b
}

pub fn tiny() -> Vec<u8> {
    let mut b = vec![0; 160];
    b[..8].copy_from_slice(b"dex\n035\0");
    b.extend_from_slice(b"\x0bLdemo/Main;\0\x12Ljava/lang/Object;\0");
    b.resize(196, 0);
    for n in [
        6u32, 0, 1, 0, 1, 2, 112, 2, 2, 120, 6, 1, 128, 0x2002, 2, 160, 0x1000, 1, 196,
    ] {
        b.extend(n.to_le_bytes());
    }
    for (at, n) in [
        (32, 272u32),
        (36, 112),
        (40, 0x12345678),
        (52, 196),
        (56, 2),
        (60, 112),
        (64, 2),
        (68, 120),
        (96, 1),
        (100, 128),
        (104, 112),
        (108, 160),
        (112, 160),
        (116, 173),
        (124, 1),
        (132, 1),
        (136, 1),
        (144, u32::MAX),
    ] {
        b[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    b
}
