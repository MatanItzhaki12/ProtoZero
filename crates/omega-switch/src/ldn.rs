//! An LDN room as a Switch's FireRed/LeafGreen looks for one: its advertisement (LDN version
//! 4, AES-GCM, the form FireRed on a current Switch sends), the answer to a joiner's
//! authentication on ethertype 0x88B7, and the room record the game reads, built from the
//! handheld's own wireless-adapter broadcast.
//!
//! Frame layouts after kinnay/LDN (GPL-3.0); the room record's fields after GB-Link's notes.

use aes_gcm::aead::AeadInOut;
use aes_gcm::Aes128Gcm;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::keys::{Keys, ADVERTISE_SOURCE, SESSION_SOURCE};

/// FireRed and LeafGreen on the Switch: their local communication id and scene.
pub const COMM_ID: u64 = 0x0100_6fa0_233f_8000;
pub const SCENE: u16 = 22287;
pub const GAME_VERSION: u16 = 88;
const PIA_SYSTEM_VERSION: u8 = 22;
const MAX_MEMBERS: u8 = 6;
pub const ETH_P_LDN: u16 = 0x88b7;
const AUTH_MAGIC: [u8; 6] = [0x00, 0x22, 0xaa, 0x01, 0x02, 0x00];
const REQUEST_BYTES: usize = 868;
const REPLY_BYTES: usize = 388;
/// The join's header after the 6-byte magic: version, size, status, request or answer,
/// session info, the room's random and the joiner's.
const AUTH_HEADER: usize = 72;
/// The first LDN version with the join's challenge.
const LDN_VERSION: u8 = 3;
/// A sealed join carries its AES-GCM tag between header and payload.
const GCM_TAG: usize = 16;
/// Mixed with the room's random for the radio's key (kinnay/LDN).
const NETWORK_SEED: [u8; 64] = [
    0xfc, 0xb6, 0xf6, 0xad, 0xb9, 0xdf, 0xea, 0x66, 0xac, 0xa9, 0xc3, 0x26, 0x14, 0x9d, 0x2b, 0x3b,
    0x08, 0xa7, 0x81, 0x89, 0x5c, 0xbf, 0x78, 0xf7, 0x20, 0xd7, 0x8b, 0x85, 0xa5, 0x75, 0x84, 0xa9,
    0x96, 0x65, 0xd2, 0x37, 0x79, 0x7b, 0x2a, 0x41, 0xdd, 0xef, 0x14, 0x06, 0x3e, 0xc2, 0x8d, 0x25,
    0x91, 0x43, 0xaf, 0x78, 0x32, 0xfb, 0x3c, 0xbc, 0xf2, 0x75, 0x9c, 0xbf, 0xbd, 0xc8, 0x1d, 0x8c,
];
/// The join's challenge is signed with this (kinnay/LDN).
const CHALLENGE_KEY: [u8; 32] = [
    0xf8, 0x4b, 0x48, 0x7f, 0xb3, 0x72, 0x51, 0xc2, 0x63, 0xbf, 0x11, 0x60, 0x90, 0x36, 0x58, 0x92,
    0x66, 0xaf, 0x70, 0xca, 0x79, 0xb4, 0x4c, 0x93, 0xc7, 0x37, 0x0c, 0x57, 0x69, 0xc0, 0xf6, 0x02,
];

fn gcm_seal(key: &[u8; 16], nonce: &[u8; 12], aad: &[u8], data: &mut [u8]) -> [u8; 16] {
    Aes128Gcm::new(key.into())
        .encrypt_inout_detached(nonce.into(), aad, data.into())
        .expect("a GCM message this short always seals")
        .into()
}

fn gcm_open(key: &[u8; 16], nonce: &[u8; 12], aad: &[u8], data: &mut [u8], tag: &[u8; 16]) -> bool {
    Aes128Gcm::new(key.into())
        .decrypt_inout_detached(nonce.into(), aad, data.into(), tag.into())
        .is_ok()
}

fn challenge_mac(data: &[u8]) -> [u8; 32] {
    let mut m = Hmac::<Sha256>::new_from_slice(&CHALLENGE_KEY).expect("any key length");
    m.update(data);
    m.finalize().into_bytes().into()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub mac: [u8; 6],
    pub ip: [u8; 4],
    pub index: u8,
    pub name: Vec<u8>,
}

/// Who joined, from their authentication request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joiner {
    pub name: String,
    pub version: u16,
}

/// The values a room is made from: random, so passed in.
pub struct Seed {
    pub ssid: [u8; 16],
    pub random: [u8; 16],
    pub challenge: u64,
    pub device: [u8; 8],
    pub subnet: u8,
}

pub struct Room {
    keys: Keys,
    id: [u8; 32],
    random: [u8; 16],
    challenge: u64,
    device: [u8; 8],
    pub channel: u8,
    pub subnet: u8,
    pub app: Vec<u8>,
    /// The host first.
    pub members: Vec<Member>,
}

impl Room {
    pub fn new(
        keys: Keys,
        seed: &Seed,
        channel: u8,
        mac: [u8; 6],
        name: &[u8],
        app: Vec<u8>,
    ) -> Room {
        let mut id = [0u8; 32];
        id[0..8].copy_from_slice(&COMM_ID.to_be_bytes());
        id[10..12].copy_from_slice(&SCENE.to_be_bytes());
        id[16..32].copy_from_slice(&seed.ssid);
        let host = Member {
            mac,
            ip: [169, 254, seed.subnet, 1],
            index: 0,
            name: name.to_vec(),
        };
        Room {
            keys,
            id,
            random: seed.random,
            challenge: seed.challenge,
            device: seed.device,
            channel,
            subnet: seed.subnet,
            app,
            members: vec![host],
        }
    }

    /// The room's own address: the host's.
    pub fn host_ip(&self) -> [u8; 4] {
        [169, 254, self.subnet, 1]
    }

    pub fn ssid(&self) -> [u8; 16] {
        self.id[16..32].try_into().expect("16 bytes")
    }

    /// The network name: the SSID as 32 lowercase hex digits.
    pub fn ssid_text(&self) -> String {
        self.ssid().iter().fold(String::new(), |mut s, b| {
            use std::fmt::Write;
            let _ = write!(s, "{b:02x}");
            s
        })
    }

    /// The CCMP key every member's radio uses.
    pub fn radio_key(&self) -> [u8; 16] {
        let mut material = self.random.to_vec();
        material.extend_from_slice(&NETWORK_SEED);
        self.keys.derive(&SESSION_SOURCE, &material)
    }

    fn little_id(&self) -> [u8; 32] {
        let mut out = self.id;
        out[0..8].copy_from_slice(&COMM_ID.to_le_bytes());
        out[10..12].copy_from_slice(&SCENE.to_le_bytes());
        out
    }

    /// The advertisement: a vendor action frame's body, from its category byte on.
    pub fn advertisement(&self, nonce4: [u8; 4]) -> Vec<u8> {
        let mut p = Vec::with_capacity(400);
        p.extend_from_slice(&self.random);
        p.extend_from_slice(&self.challenge.to_be_bytes());
        p.push(1); // production security
        p.push(0); // anyone may join
        p.extend_from_slice(&GAME_VERSION.to_be_bytes());
        p.extend_from_slice(&[0; 8]);
        p.extend_from_slice(&((2u16 << 10) | self.channel as u16).to_be_bytes());
        p.push(MAX_MEMBERS);
        p.push(self.members.len() as u8);
        for m in &self.members {
            let mut q = [0u8; 48];
            q[0..4].copy_from_slice(&m.ip);
            q[4..10].copy_from_slice(&m.mac);
            q[10] = m.index;
            let n = m.name.len().min(32);
            q[12..12 + n].copy_from_slice(&m.name[..n]);
            p.extend_from_slice(&q);
        }
        p.extend_from_slice(&(self.app.len() as u16).to_be_bytes());
        p.extend_from_slice(&self.app);

        let mut out = vec![0x7f, 0x00, 0x22, 0xaa, 0x04, 0x00, 0x01, 0x01, 0, 0, 0, 0];
        out.extend_from_slice(&self.id);
        out.push(4); // advertisement version
        out.push(3); // AES-GCM
        out.extend_from_slice(&(p.len() as u16).to_be_bytes());
        out.extend_from_slice(&nonce4);
        let key = self.keys.derive(&ADVERTISE_SOURCE, &self.id);
        let mut nonce = [0u8; 12];
        nonce[..4].copy_from_slice(&nonce4);
        let tag = gcm_seal(&key, &nonce, &out[12..52], &mut p);
        out.extend_from_slice(&tag);
        out.extend_from_slice(&p);
        out
    }

    /// Answers an authentication request (an 0x88B7 payload): the reply to send back, in the
    /// request's own form. A joiner that can seal it (header byte 5 set; system 20.0.0 and later,
    /// and GB-Link's board) seals it with AES-GCM under a key from its random, and the answer is
    /// sealed the same way; an older Switch sends it plain inside the encrypted radio link, and
    /// is answered plain.
    pub fn answer(&self, frame: &[u8]) -> Result<(Vec<u8>, Joiner), String> {
        let head = AUTH_MAGIC.len() + AUTH_HEADER;
        if frame.len() < head || frame[..6] != AUTH_MAGIC {
            return Err(format!(
                "not an authentication request ({} bytes)",
                frame.len()
            ));
        }
        let header: [u8; AUTH_HEADER] = frame[6..head].try_into().expect("the header");
        if header[3] != 0 {
            return Err(format!("header type {}", header[3]));
        }
        if header[0] < LDN_VERSION {
            return Err(format!("LDN version {}, before the challenge", header[0]));
        }
        if header[8..40] != self.little_id() || header[40..56] != self.random {
            return Err("for another room".into());
        }
        let sealed = header[5] == 1;
        let tag_bytes = if sealed { GCM_TAG } else { 0 };
        let size = header[1] as usize | (header[4] as usize) << 8;
        if size != REQUEST_BYTES || frame.len() != head + tag_bytes + size {
            return Err(format!(
                "a {size}-byte request in a {}-byte frame ({})",
                frame.len(),
                if sealed { "sealed" } else { "plain" }
            ));
        }
        let joiner_random: [u8; 16] = header[56..72].try_into().expect("16 bytes");
        let key = self.keys.derive(&SESSION_SOURCE, &joiner_random);
        let mut payload = frame[head + tag_bytes..].to_vec();
        if sealed {
            let tag: [u8; GCM_TAG] = frame[head..head + GCM_TAG].try_into().expect("the tag");
            let nonce: [u8; 12] = header[..12].try_into().expect("12 bytes");
            if !gcm_open(&key, &nonce, &header, &mut payload, &tag) {
                return Err("the request does not decrypt".into());
            }
        }
        let name = String::from_utf8_lossy(&payload[..32])
            .trim_end_matches('\0')
            .to_string();
        let version = u16::from_be_bytes([payload[32], payload[33]]);
        let body = &payload[148..REQUEST_BYTES];
        if challenge_mac(body) != payload[104..136] {
            return Err("the challenge's signature does not match".into());
        }
        if u64::from_le_bytes(body[8..16].try_into().expect("8 bytes")) != self.challenge {
            return Err("an answer to another challenge".into());
        }
        let mut reply = vec![0u8; REPLY_BYTES];
        let block = &mut reply[132..];
        block[52] = 2;
        block[56..64].copy_from_slice(&body[16..24]);
        block[64..72].copy_from_slice(&body[24..32]);
        block[72..80].copy_from_slice(&self.device);
        block[80..96].copy_from_slice(&body[32..48]);
        let digest = challenge_mac(&block[48..]);
        block[4..36].copy_from_slice(&digest);
        let mut h = [0u8; AUTH_HEADER];
        h[0] = header[0];
        h[1] = (REPLY_BYTES & 0xff) as u8;
        h[3] = 1;
        h[4] = (REPLY_BYTES >> 8) as u8;
        h[5] = header[5];
        h[8..40].copy_from_slice(&self.little_id());
        h[40..56].copy_from_slice(&self.random);
        h[56..72].copy_from_slice(&joiner_random);
        let mut out = AUTH_MAGIC.to_vec();
        out.extend_from_slice(&h);
        if sealed {
            let nonce: [u8; 12] = h[..12].try_into().expect("12 bytes");
            out.extend_from_slice(&gcm_seal(&key, &nonce, &h, &mut reply));
        }
        out.extend_from_slice(&reply);
        Ok((out, Joiner { name, version }))
    }

    /// A joiner in the room: the next index and address. None when it is in already or the
    /// room is full.
    pub fn add(&mut self, mac: [u8; 6], name: &str) -> Option<Member> {
        if self.members.iter().any(|m| m.mac == mac) || self.members.len() >= MAX_MEMBERS as usize {
            return None;
        }
        let index = (1..MAX_MEMBERS).find(|i| !self.members.iter().any(|m| m.index == *i))?;
        let m = Member {
            mac,
            ip: [169, 254, self.subnet, index + 1],
            index,
            name: name.as_bytes().to_vec(),
        };
        self.members.push(m.clone());
        Some(m)
    }

    pub fn remove(&mut self, mac: [u8; 6]) -> Option<Member> {
        let at = self.members.iter().skip(1).position(|m| m.mac == mac)? + 1;
        Some(self.members.remove(at))
    }
}

/// A trainer name in the GBA's character set, as text (capitals, small letters, digits and a
/// space; anything else as '?').
pub fn name_text(name: &[u8]) -> String {
    name.iter()
        .take_while(|&&c| c != 0xff)
        .map(|&c| match c {
            0x00 => ' ',
            0xa1..=0xaa => (c - 0xa1 + b'0') as char,
            0xbb..=0xd4 => (c - 0xbb + b'A') as char,
            0xd5..=0xee => (c - 0xd5 + b'a') as char,
            _ => '?',
        })
        .collect()
}

/// The 24-byte room record, from the 24-byte wireless-adapter broadcast the handheld's game
/// sends while it leads a group. The broadcast: serial word, then the game's data: a
/// compatibility word at 2 (language 0-3, card 5, can link nationally 7, national dex 8, game
/// clear 9, version 10-13), trainer id 4, partner info 6-9, trade species (10 bits) and type at
/// 10, activity 12 (bit 7 started), gender and trade level 13, and the trainer's name at 16.
/// The record: trainer id 0, name 2, adapter id 10, partner info 12, a word at 16 (activity
/// 0-6, can link nationally 7, version 8-10, language 11-13, card 14, started 15), progress and
/// trade type 18, gender and trade level 19, trade species 22.
pub fn record_of_beacon(beacon: &[u8; 24], adapter_id: u16, started: bool) -> [u8; 24] {
    let compat = u16::from_le_bytes([beacon[2], beacon[3]]);
    let nationally = if compat & 0x80 != 0 { 3 } else { 0 };
    let mut rec = [0u8; 24];
    rec[0..2].copy_from_slice(&beacon[4..6]);
    rec[2..10].copy_from_slice(&beacon[16..24]);
    rec[10..12].copy_from_slice(&adapter_id.to_le_bytes());
    rec[12..16].copy_from_slice(&beacon[6..10]);
    let word = (beacon[12] as u16 & 0x7f)
        | (compat & 0x80)
        | ((compat >> 10) & 7) << 8
        | (compat & 7) << 11
        | (compat & 0x20) << 9
        | if started { 0x8000 } else { 0 };
    rec[16..18].copy_from_slice(&word.to_le_bytes());
    rec[18] = (beacon[11] & 0xfc) | ((compat >> 8) & 3) as u8 | nationally;
    rec[19] = beacon[13];
    let species = u16::from_le_bytes([beacon[10], beacon[11]]) & 0x3ff;
    rec[22..24].copy_from_slice(&species.to_le_bytes());
    rec
}

/// The room's application data: Pia's 92-byte header (system and game versions, players, the
/// host's name) and the room record as base-85 text: little-endian words, five digits each,
/// lowest first, a digit d written as d + 0x23 below 0x5c, else d + 0x24.
pub fn app_data(name: &str, record: &[u8; 24], players: u8) -> Vec<u8> {
    let name = &name.as_bytes()[..name.len().min(32)];
    let mut app = vec![0u8; 92];
    app[0..2].copy_from_slice(&92u16.to_be_bytes());
    app[2] = PIA_SYSTEM_VERSION;
    app[3..5].copy_from_slice(&GAME_VERSION.to_be_bytes());
    app[0x15] = 1;
    app[0x16] = players;
    app[0x17..0x1b].copy_from_slice(&(name.len() as u32).to_be_bytes());
    app[0x1b] = 1;
    app[0x1c..0x1c + name.len()].copy_from_slice(name);
    for g in record.chunks(4) {
        let mut v = u32::from_le_bytes(g.try_into().expect("4 bytes"));
        for _ in 0..5 {
            let d = (v % 85) as u8;
            app.push(if d + 0x23 < 0x5c { d + 0x23 } else { d + 0x24 });
            v /= 85;
        }
    }
    app
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::test_keys;

    fn seed() -> Seed {
        Seed {
            ssid: [5; 16],
            random: [6; 16],
            challenge: 0x1122_3344_5566_7788,
            device: [7; 8],
            subnet: 42,
        }
    }

    #[test]
    fn the_advertisement_opens_with_the_key_a_joiner_derives() {
        let room = Room::new(
            test_keys(),
            &seed(),
            6,
            [1, 2, 3, 4, 5, 6],
            b"RED",
            vec![9; 10],
        );
        let ad = room.advertisement([0xa, 0xb, 0xc, 0xd]);
        assert_eq!(&ad[..8], &[0x7f, 0x00, 0x22, 0xaa, 0x04, 0x00, 0x01, 0x01]);
        let key = test_keys().derive(&ADVERTISE_SOURCE, &ad[12..44]);
        let mut nonce = [0u8; 12];
        nonce[..4].copy_from_slice(&ad[48..52]);
        let mut body = ad[68..].to_vec();
        assert!(gcm_open(
            &key,
            &nonce,
            &ad[12..52],
            &mut body,
            &ad[52..68].try_into().unwrap()
        ));
        assert_eq!(&body[..16], &[6; 16]);
        assert_eq!((body[38], body[39]), (6, 1), "room for six, the host in it");
        assert!(body.ends_with(&[9; 10]), "the application data closes it");
    }

    /// A plain version-3 request: the joiner's name and version, and its challenge signed and
    /// carrying the room's token.
    fn request(room: &Room, token: u64) -> Vec<u8> {
        let mut payload = vec![0u8; REQUEST_BYTES];
        payload[..4].copy_from_slice(b"Koto");
        payload[32..34].copy_from_slice(&GAME_VERSION.to_be_bytes());
        payload[148 + 8..148 + 16].copy_from_slice(&token.to_le_bytes());
        payload[148 + 16..148 + 24].copy_from_slice(&[0x31; 8]); // the joiner's nonce
        let mac = challenge_mac(&payload[148..]);
        payload[104..136].copy_from_slice(&mac);
        let mut h = [0u8; AUTH_HEADER];
        h[0] = LDN_VERSION;
        h[1] = (REQUEST_BYTES & 0xff) as u8;
        h[4] = (REQUEST_BYTES >> 8) as u8;
        h[8..40].copy_from_slice(&room.little_id());
        h[40..56].copy_from_slice(&[6; 16]);
        h[56..72].copy_from_slice(&[8; 16]);
        let mut frame = AUTH_MAGIC.to_vec();
        frame.extend_from_slice(&h);
        frame.extend_from_slice(&payload);
        frame
    }

    /// A joiner's plain request is answered in kind: an answer, signed, echoing its nonce; one
    /// carrying another room's token is turned away.
    #[test]
    fn a_version_3_join_is_answered_in_plain() {
        let room = Room::new(test_keys(), &seed(), 6, [1; 6], b"RED", Vec::new());
        let (out, joiner) = room.answer(&request(&room, 0x1122_3344_5566_7788)).unwrap();
        assert_eq!(joiner.name, "Koto");
        assert_eq!(joiner.version, GAME_VERSION);
        assert_eq!(out.len(), 6 + AUTH_HEADER + REPLY_BYTES);
        let h = &out[6..78];
        assert_eq!(
            (h[0], h[3]),
            (LDN_VERSION, 1),
            "an answer, in the joiner's version"
        );
        assert_eq!(h[1] as usize | (h[4] as usize) << 8, REPLY_BYTES);
        assert_eq!(&h[56..72], &[8; 16], "the joiner's random back");
        let block = &out[78 + 132..];
        assert_eq!(&block[56..64], &[0x31; 8], "its nonce back");
        assert_eq!(&block[4..36], &challenge_mac(&block[48..]));
        assert!(
            room.answer(&request(&room, 1)).is_err(),
            "another room's token"
        );
    }

    /// A sealed request, as a system 20.0.0 Switch or GB-Link's board sends it even to a
    /// version-3 room, is opened with the key from the joiner's random and answered sealed.
    #[test]
    fn a_sealed_join_is_answered_sealed() {
        let room = Room::new(test_keys(), &seed(), 6, [1; 6], b"RED", Vec::new());
        let plain = request(&room, 0x1122_3344_5566_7788);
        let mut h: [u8; AUTH_HEADER] = plain[6..78].try_into().unwrap();
        h[5] = 1;
        let key = test_keys().derive(&SESSION_SOURCE, &[8; 16]);
        let mut payload = plain[78..].to_vec();
        let tag = gcm_seal(&key, &h[..12].try_into().unwrap(), &h, &mut payload);
        let mut frame = AUTH_MAGIC.to_vec();
        frame.extend_from_slice(&h);
        frame.extend_from_slice(&tag);
        frame.extend_from_slice(&payload);

        let (out, joiner) = room.answer(&frame).unwrap();
        assert_eq!(joiner.name, "Koto");
        assert_eq!(out.len(), 6 + AUTH_HEADER + GCM_TAG + REPLY_BYTES);
        let rh: [u8; AUTH_HEADER] = out[6..78].try_into().unwrap();
        assert_eq!((rh[3], rh[5]), (1, 1), "an answer, sealed");
        let mut reply = out[78 + GCM_TAG..].to_vec();
        let rtag: [u8; GCM_TAG] = out[78..78 + GCM_TAG].try_into().unwrap();
        assert!(gcm_open(
            &key,
            &rh[..12].try_into().unwrap(),
            &rh,
            &mut reply,
            &rtag
        ));
        assert_eq!(&reply[132 + 56..132 + 64], &[0x31; 8], "its nonce back");

        frame[100] ^= 1;
        assert!(room.answer(&frame).is_err(), "a tampered request");
    }

    #[test]
    fn joiners_get_the_next_free_place() {
        let mut room = Room::new(test_keys(), &seed(), 6, [1; 6], b"RED", Vec::new());
        assert_eq!(room.add([2; 6], "A").unwrap().ip, [169, 254, 42, 2]);
        assert_eq!(room.host_ip(), [169, 254, 42, 1]);
        assert!(room.add([2; 6], "A").is_none(), "the same radio twice");
        room.remove([2; 6]);
        assert_eq!(
            room.add([3; 6], "B").unwrap().index,
            1,
            "a freed place is reused"
        );
    }

    #[test]
    fn the_room_record_carries_the_broadcast_fields() {
        let mut beacon = [0u8; 24];
        beacon[2..4].copy_from_slice(&(0x80u16 | (4 << 10) | 2).to_le_bytes()); // nationally, version 4, language 2
        beacon[4..6].copy_from_slice(&0x1234u16.to_le_bytes());
        beacon[12] = 4; // trade
        beacon[16..19].copy_from_slice(&[0xcc, 0xbf, 0xbe]); // "RED"
        beacon[19] = 0xff;
        let rec = record_of_beacon(&beacon, 0x7c21, false);
        assert_eq!(&rec[0..2], &[0x34, 0x12]);
        assert_eq!(name_text(&rec[2..10]), "RED");
        assert_eq!(
            u16::from_le_bytes([rec[16], rec[17]]),
            4 | 0x80 | (4 << 8) | (2 << 11)
        );
        assert_eq!(rec[18] & 3, 3, "can link nationally");
        let app = app_data("RED", &rec, 1);
        assert_eq!(app.len(), 92 + 30);
        assert!(app[92..]
            .iter()
            .all(|&c| (0x23..=0x79).contains(&c) && c != 0x5c));
    }
}
