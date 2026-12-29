//! Checks the signature of yt-dlp's list of checksums against yt-dlp's own public key, which is part of this program.
//! It reads only what that key makes: OpenPGP version 4, RSA, a signature next to the file. Anything else is refused.

use rsa::{BoxedUint, Pkcs1v15Sign, PublicKey};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::sync::LazyLock;

/// The key yt-dlp publishes as public.key: AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581.
pub const YT_DLP_FINGERPRINT: &str = "AC0CBBE6848D6A873464AF4E57CF65933B5A7581";

/// None would mean that the file in this program is damaged. Then nothing is accepted, and a test fails.
static YT_DLP_KEY: LazyLock<Option<Key>> =
    LazyLock::new(|| read_key(&unarmor(include_str!("../keys/yt-dlp.asc"))?, YT_DLP_FINGERPRINT));

struct Key {
    key: PublicKey,
    /// How long a signature is.
    bytes: usize,
}

pub fn is_from_yt_dlp(data: &[u8], signature: &[u8]) -> bool {
    YT_DLP_KEY.as_ref().and_then(|key| verify(data, signature, key)).unwrap_or(false)
}

/// None when it can't be read, which is as good as false.
fn verify(data: &[u8], signature: &[u8], key: &Key) -> Option<bool> {
    let (tag, body) = packet(signature)?;
    // Version 4, over a file as it is (type 0), RSA.
    if tag != 2 || body.get(..3)? != [4, 0, 1] {
        return None;
    }
    let algorithm = *body.get(3)?;
    let hashed = usize::from(short(body, 4)?);
    let signed = body.get(..6 + hashed)?;
    let mut position = 6 + hashed;
    position += 2 + usize::from(short(body, position)?);
    position += 2; // The first two bytes of the hash, which say nothing the signature does not.
    let value = number(body, &mut position)?;

    let mut ending = [4, 0xFF, 0, 0, 0, 0];
    ending[2..].copy_from_slice(&u32::try_from(signed.len()).ok()?.to_be_bytes());
    let mut full = vec![0; key.bytes.checked_sub(value.len())?];
    full.extend_from_slice(value);

    let parts = [data, signed, &ending];
    let (scheme, hash) = match algorithm {
        8 => (Pkcs1v15Sign::new::<Sha256>(), hash::<Sha256>(parts)),
        9 => (Pkcs1v15Sign::new::<Sha384>(), hash::<Sha384>(parts)),
        10 => (Pkcs1v15Sign::new::<Sha512>(), hash::<Sha512>(parts)),
        _ => return None,
    };
    Some(key.key.verify(scheme, &hash, &full).is_ok())
}

fn hash<D: Digest>(parts: [&[u8]; 3]) -> Vec<u8> {
    let mut hash = D::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().to_vec()
}

/// Takes the first key of the file, and only when its fingerprint is the expected one.
fn read_key(file: &[u8], fingerprint: &str) -> Option<Key> {
    let (tag, body) = packet(file)?;
    // An RSA key of version 4.
    if tag != 6 || *body.first()? != 4 || *body.get(5)? != 1 {
        return None;
    }
    // The fingerprint of a version 4 key is defined as SHA-1.
    let mut hash = sha1::Sha1::new();
    hash.update([0x99]);
    hash.update(u16::try_from(body.len()).ok()?.to_be_bytes());
    hash.update(body);
    if hash.finalize().iter().map(|b| format!("{b:02X}")).collect::<String>() != fingerprint {
        return None;
    }
    let mut position = 6;
    let modulus = number(body, &mut position)?;
    let exponent = number(body, &mut position)?;
    let key = PublicKey::new(BoxedUint::from_be_slice_vartime(modulus), BoxedUint::from_be_slice_vartime(exponent));
    Some(Key { key: key.ok()?, bytes: modulus.len() })
}

fn short(from: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(from.get(at..at + 2)?.try_into().ok()?))
}

fn long(from: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_be_bytes(from.get(at..at + 4)?.try_into().ok()?)).ok()
}

fn number<'a>(body: &'a [u8], position: &mut usize) -> Option<&'a [u8]> {
    let start = *position + 2;
    let end = start + usize::from(short(body, *position)?).div_ceil(8);
    *position = end;
    body.get(start..end)
}

/// The kind of the first packet, and what is in it.
fn packet(file: &[u8]) -> Option<(u8, &[u8])> {
    let head = *file.first()?;
    if head & 0x80 == 0 {
        return None; // Not OpenPGP.
    }
    let (tag, start, length): (u8, usize, usize) = if head & 0x40 != 0 {
        let first = usize::from(*file.get(1)?);
        let (start, length) = match first {
            0..192 => (2, first),
            192..224 => (3, ((first - 192) << 8) + usize::from(*file.get(2)?) + 192),
            255 => (6, long(file, 2)?),
            _ => return None, // A packet in pieces.
        };
        (head & 0x3F, start, length)
    } else {
        let (start, length) = match head & 3 {
            0 => (2, usize::from(*file.get(1)?)),
            1 => (3, usize::from(short(file, 1)?)),
            2 => (5, long(file, 1)?),
            _ => return None, // A packet without a length.
        };
        ((head >> 2) & 0x0F, start, length)
    };
    Some((tag, file.get(start..start.checked_add(length)?)?))
}

fn unarmor(text: &str) -> Option<Vec<u8>> {
    // The line that starts with "=" is a checksum of the text, not a part of the key.
    let lines = text.lines().skip_while(|l| !l.starts_with("-----BEGIN")).skip_while(|l| !l.trim().is_empty());
    let lines = lines.take_while(|l| !l.starts_with("-----END")).filter(|l| !l.starts_with('='));
    let mut bytes = Vec::new();
    let (mut bits, mut count) = (0u32, 0);
    for letter in lines.flat_map(str::bytes).filter(|b| *b != b'=') {
        let six = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(six);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}
