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
