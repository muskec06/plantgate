// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! As much of the tar format (ustar) as a backup needs: plain files with short names.

use std::io::{self, ErrorKind, Read};

const BLOCK: usize = 512;
/// Two empty blocks.
pub const END: [u8; 2 * BLOCK] = [0; 2 * BLOCK];
/// What eleven octal digits hold.
const LARGEST: u64 = 8 << 30;

/// The block before a file. Everything belongs to nobody in particular.
pub fn head(name: &str, size: u64, time: u64) -> io::Result<[u8; BLOCK]> {
    if name.len() > 100 || size >= LARGEST {
        let text = format!("{name} has too long a name or is larger than 8 GB");
        return Err(io::Error::new(ErrorKind::InvalidInput, text));
    }
    let mut out = [0; BLOCK];
    let mut put = |at: usize, text: &str| out[at..at + text.len()].copy_from_slice(text.as_bytes());
    put(0, name);
    put(100, "0000600");
    put(108, "0000000");
    put(116, "0000000");
    put(124, &format!("{size:011o}"));
    put(136, &format!("{:011o}", time.min(LARGEST - 1)));
    put(156, "0");
    put(257, "ustar");
    put(263, "00");
    let sum = sum(&out);
    out[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    Ok(out)
}

/// The sum of a head, with its own place read as spaces.
fn sum(head: &[u8; BLOCK]) -> u32 {
    let byte = |(i, b): (usize, &u8)| u32::from(if (148..156).contains(&i) { b' ' } else { *b });
    head.iter().enumerate().map(byte).sum()
}

fn rest(size: u64) -> usize {
    (BLOCK - (size % BLOCK as u64) as usize) % BLOCK
}

/// What fills the last block of a file.
pub fn filling(size: u64) -> &'static [u8] {
    &END[..rest(size)]
}

/// Goes over the filling.
pub fn skip(from: &mut impl Read, size: u64) -> io::Result<()> {
    let mut block = [0; BLOCK];
    from.read_exact(&mut block[..rest(size)])?;
    match block == [0; BLOCK] {
        true => Ok(()),
        false => Err(io::Error::new(
            ErrorKind::InvalidData,
            "it is damaged between two files",
        )),
    }
}

/// The name and size of the next file; `None` at the end.
pub fn next(from: &mut impl Read) -> io::Result<Option<(String, u64)>> {
    let wrong = |text: &str| io::Error::new(ErrorKind::InvalidData, text);
    let mut head = [0; BLOCK];
    from.read_exact(&mut head)
        .map_err(|_| wrong("it is cut or not a backup"))?;
    if head == [0; BLOCK] {
        return Ok(None);
    }
    let field = |at: usize, long: usize| {
        let bytes = &head[at..at + long];
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(long);
        std::str::from_utf8(&bytes[..end]).ok().map(str::trim)
    };
    let number = |at, long| u64::from_str_radix(field(at, long)?, 8).ok();
    let whole = &head[257..262] == b"ustar" && number(148, 8) == Some(u64::from(sum(&head)));
    match (field(0, 100), number(124, 12)) {
        (Some(name), Some(size)) if whole && head[156] == b'0' && head[345] == 0 => {
            Ok(Some((name.to_string(), size)))
        }
        _ => Err(wrong("it is damaged or not a backup")),
    }
}
