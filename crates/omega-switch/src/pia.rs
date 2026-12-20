//! Pia 6.3x datagrams, as kinnay's NintendoClients wiki documents them (Pia-Protocol): a
//! 29-byte header with an 8-byte AES-GCM tag, then messages, zstd-compressed when flag 1 is
//! set, with the footer's station ids, padded with 0xFF to 16 bytes and encrypted together.

use aes::cipher::{BlockCipherEncrypt, KeyInit};
use aes_gcm::aead::AeadInOut;
use aes_gcm::Aes128Gcm;

pub const MAGIC: [u8; 4] = [0x32, 0xab, 0x98, 0x64];
const VERSION: u8 = 16;
const HEADER: usize = 29;
pub const PORT: u16 = 12345;
pub const NET: u8 = 1;
/// The most a datagram's body may inflate to.
const INFLATED_MAX: usize = 64 * 1024;

/// FireRed and LeafGreen's game key (kinnay wiki, Pia-Game-Keys).
const GAME_KEY: [u8; 16] = [
    0x83, 0xca, 0x7f, 0xab, 0x73, 0x4c, 0x34, 0x63, 0x3b, 0x10, 0x18, 0x35, 0x26, 0xc1, 0xe8, 0x5b,
];

/// The standard CRC-32 (IEEE), as zip and a Switch network id use it.
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    !data.iter().fold(!0u32, |c, &b| {
        table[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8)
    })
}

/// The session's key and network id.
#[derive(Clone)]
pub struct Keys {
    key: [u8; 16],
    pub network_id: u32,
}

impl Keys {
    /// LDN from Pia 6.16 on: the SSID encrypted with the game key; the network id is the
    /// CRC-32 of the SSID past its first byte.
    pub fn for_ssid(ssid: &[u8; 16]) -> Keys {
        let mut b: aes::Block = (*ssid).into();
        aes::Aes128::new(&GAME_KEY.into()).encrypt_block(&mut b);
        Keys {
            key: b.into(),
            network_id: crc32(&ssid[1..]),
        }
    }

    /// The network id XOR the sender's address, then the header's nonce.
    fn nonce(&self, source_ip: [u8; 4], header_nonce: &[u8]) -> [u8; 12] {
        let mut n = [0u8; 12];
        n[..4].copy_from_slice(&(self.network_id ^ u32::from_be_bytes(source_ip)).to_be_bytes());
        n[4..].copy_from_slice(&header_nonce[..8]);
        n
    }

    /// AES-GCM with the tag cut to its first 8 bytes.
    fn seal(&self, nonce: &[u8; 12], data: &mut [u8]) -> [u8; 8] {
        let tag = Aes128Gcm::new(&self.key.into())
            .encrypt_inout_detached(nonce.into(), &[], data.into())
            .expect("a datagram always seals");
        tag[..8].try_into().expect("8 bytes")
    }

    /// GCM's keystream is its own inverse: decrypting is encrypting the ciphertext, then the
    /// plaintext's tag is checked.
    fn open(&self, nonce: &[u8; 12], data: &mut [u8], tag: &[u8]) -> bool {
        self.seal(nonce, data);
        let mut again = data.to_vec();
        self.seal(nonce, &mut again) == tag[..8]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    pub dst: u16,
    pub src: u16,
    pub id: u16,
    /// The messages, inflated, without padding or footer.
    pub body: Vec<u8>,
    pub footer: Vec<u16>,
}

pub fn open(keys: &Keys, d: &[u8], source_ip: [u8; 4]) -> Result<Packet, String> {
    if d.len() < HEADER || d[..4] != MAGIC {
        return Err("not a Pia datagram".into());
    }
    if d[4] != 0x80 | VERSION {
        return Err(format!("header version {:#x}", d[4]));
    }
    let mut body = d[HEADER..].to_vec();
    if !keys.open(&keys.nonce(source_ip, &d[13..21]), &mut body, &d[21..29]) {
        return Err("does not decrypt".into());
    }
    let padding = (d[5] >> 4) as usize;
    let footer_size = d[12] as usize;
    if padding + footer_size > body.len() {
        return Err("padding and footer past the body".into());
    }
    body.truncate(body.len() - padding);
    let footer_bytes = body.split_off(body.len() - footer_size);
    let footer = footer_bytes
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    if d[5] & 1 != 0 {
        body = inflate(&body)?;
    }
    Ok(Packet {
        dst: u16::from_be_bytes([d[6], d[7]]),
        src: u16::from_be_bytes([d[8], d[9]]),
        id: u16::from_be_bytes([d[10], d[11]]),
        body,
        footer,
    })
}

fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut dec =
        ruzstd::decoding::StreamingDecoder::new(data).map_err(|e| format!("zstd: {e}"))?;
    // A datagram holds at most a few kilobytes: never more than this, whatever its frame says.
    let mut out = Vec::new();
    (&mut dec)
        .take(INFLATED_MAX as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("zstd: {e}"))?;
    if out.len() > INFLATED_MAX {
        return Err("inflates past a datagram's size".into());
    }
    Ok(out)
}

/// A zstd frame holding `data` as one raw block, which any zstd decoder reads.
fn deflate_raw(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x18];
    let block = ((data.len() as u32) << 3) | 1;
    out.extend_from_slice(&block.to_le_bytes()[..3]);
    out.extend_from_slice(data);
    out
}

pub struct Seal<'a> {
    /// 2: skip the destination id check, for messages before a session.
    pub flags: u8,
    pub dst: u16,
    pub src: u16,
    pub id: u16,
    pub nonce: u64,
    pub body: &'a [u8],
    pub footer: &'a [u16],
    pub compress: bool,
}

pub fn seal(keys: &Keys, s: &Seal, source_ip: [u8; 4]) -> Vec<u8> {
    let mut body = if s.compress {
        deflate_raw(s.body)
    } else {
        s.body.to_vec()
    };
    for id in s.footer {
        body.extend_from_slice(&id.to_be_bytes());
    }
    let padding = (16 - body.len() % 16) % 16;
    body.resize(body.len() + padding, 0xff);
    let mut out = Vec::with_capacity(HEADER + body.len());
    out.extend_from_slice(&MAGIC);
    out.push(0x80 | VERSION);
    out.push(((padding as u8) << 4) | (s.flags & 0x0e) | s.compress as u8);
    out.extend_from_slice(&s.dst.to_be_bytes());
    out.extend_from_slice(&s.src.to_be_bytes());
    out.extend_from_slice(&s.id.to_be_bytes());
    out.push((s.footer.len() * 2) as u8);
    out.extend_from_slice(&s.nonce.to_be_bytes());
    let tag = keys.seal(&keys.nonce(source_ip, &s.nonce.to_be_bytes()), &mut body);
    out.extend_from_slice(&tag);
    out.extend_from_slice(&body);
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub flags: u8,
    pub protocol: u8,
    pub payload: Vec<u8>,
}

impl Message {
    pub fn new(protocol: u8, payload: Vec<u8>) -> Message {
        Message {
            flags: 0,
            protocol,
            payload,
        }
    }
}

/// The messages in a body. A header names only the fields that differ from the message
/// before: bit 1 flags, 2 size, 4 protocol, 8 port, 16 a protocol-specific byte.
pub fn messages(mut b: &[u8]) -> Result<Vec<Message>, String> {
    let mut out = Vec::new();
    let (mut flags, mut protocol, mut size) = (0u8, None, None);
    while !b.is_empty() {
        let bits = b[0];
        if bits & 0xe0 != 0 {
            return Err(format!("header bits {bits:#x}"));
        }
        let mut i = 1;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let got = b.get(i..i + n).ok_or("a header past the body")?;
            i += n;
            Ok(got)
        };
        if bits & 1 != 0 {
            flags = take(1)?[0];
        }
        if bits & 2 != 0 {
            let s = take(2)?;
            size = Some(u16::from_be_bytes([s[0], s[1]]) as usize);
        }
        if bits & 4 != 0 {
            protocol = Some(take(1)?[0]);
        }
        if bits & 8 != 0 {
            take(1)?;
        }
        if bits & 16 != 0 {
            take(1)?;
        }
        let (Some(n), Some(protocol)) = (size, protocol) else {
            return Err("a message before its size and protocol".into());
        };
        let payload = b.get(i..i + n).ok_or("a message past the body")?.to_vec();
        out.push(Message {
            flags,
            protocol,
            payload,
        });
        b = &b[i + n..];
    }
    Ok(out)
}

/// Each message with its size and protocol, and its flags when it has any.
pub fn encode(m: &[Message]) -> Vec<u8> {
    let mut out = Vec::new();
    for x in m {
        if x.flags != 0 {
            out.extend_from_slice(&[7, x.flags]);
        } else {
            out.push(6);
        }
        out.extend_from_slice(&(x.payload.len() as u16).to_be_bytes());
        out.push(x.protocol);
        out.extend_from_slice(&x.payload);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_datagram_opens_only_from_its_sender() {
        let keys = Keys::for_ssid(&[7; 16]);
        let m = vec![
            Message::new(3, vec![1, 2, 3]),
            Message {
                flags: 0x40,
                protocol: 10,
                payload: vec![4; 70],
            },
        ];
        let body = encode(&m);
        for compress in [false, true] {
            let s = Seal {
                flags: 2,
                dst: 0x1234,
                src: 0x5678,
                id: 9,
                nonce: 42,
                body: &body,
                footer: &[0x1234],
                compress,
            };
            let d = seal(&keys, &s, [169, 254, 1, 1]);
            assert_eq!((d.len() - 29) % 16, 0);
            let p = open(&keys, &d, [169, 254, 1, 1]).unwrap();
            assert_eq!(
                (p.dst, p.src, p.id, p.footer.clone()),
                (0x1234, 0x5678, 9, vec![0x1234])
            );
            assert_eq!(messages(&p.body).unwrap(), m);
            assert!(open(&keys, &d, [169, 254, 1, 2]).is_err());
        }
    }

    #[test]
    fn a_body_that_inflates_past_a_datagram_is_refused() {
        // One RLE block of 128 KiB of a single byte: a few bytes on the air.
        let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x18];
        let n = 128u32 * 1024;
        frame.extend_from_slice(&((n << 3) | 0b011).to_le_bytes()[..3]);
        frame.push(0x41);
        assert!(inflate(&frame).is_err());
        assert_eq!(inflate(&deflate_raw(b"abc")).unwrap(), b"abc");
    }

    #[test]
    fn a_message_header_may_leave_out_what_repeats() {
        // The second message keeps the first's size and protocol.
        let body = [6, 0, 1, 3, 0xaa, 0, 0xbb];
        let m = messages(&body).unwrap();
        assert_eq!(m[1], Message::new(3, vec![0xbb]));
        assert!(messages(&[0, 1]).is_err(), "nothing to repeat yet");
    }

    #[test]
    fn the_network_id_is_the_crc_of_the_ssid_past_its_first_byte() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let mut ssid = [0u8; 16];
        ssid[1..10].copy_from_slice(b"123456789");
        assert_ne!(Keys::for_ssid(&ssid).network_id, 0);
    }
}
