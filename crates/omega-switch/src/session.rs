//! The host side of a Pia session, as a state machine: datagrams and clock ticks in,
//! datagrams and the Switch's wireless-adapter frames out.
//!
//! The network status and the join request follow kinnay's NintendoClients wiki. Where it
//! gives no layout (the join response, the session update's records, the property, the
//! reliable stream's acknowledgements and the adapter frames carried in it), the byte layouts
//! are the ones GB-Link (switch.gblink.io) records from Switch captures.

use crate::pia::{self, Keys, Message, Seal};

pub const SESSION: u8 = 13;
pub const RTT: u8 = 3;
pub const RELIABLE: u8 = 10;

const STATUS_EVERY_MS: u64 = 500;
const PROPERTY_EVERY_MS: u64 = 500;
const JOIN_REPLY_EVERY_MS: u64 = 500;
const JOIN_REPLIES: u32 = 5;
const UPDATE_EVERY_MS: u64 = 2000;
const PROBE_FIRST_MS: u64 = 117;
const PROBE_EVERY_MS: u64 = 302;
pub(crate) const RESEND_MS: u64 = 200;
/// A frame missing from a Switch's stream this long is not coming: it does not send one again,
/// and its frames held behind the gap go on without it, or the leader's game stops hearing it.
pub(crate) const GAP_GIVE_UP_MS: u64 = 300;
/// A station's frames held behind a gap, past which the gap is given up at once.
pub(crate) const HELD: usize = 32;
/// Where both sides' reliable sequences start.
pub(crate) const FIRST_SEQ: u16 = 0xfff0;
/// Frames in flight to a station, under the 20 its receive queue holds.
const IN_FLIGHT: usize = 12;
/// Parent frames waiting for a station before the oldest is dropped.
const WAITING: usize = 12;
/// With nothing to send, a frame still goes this often, in ticks, so the child keeps running.
const IDLE_TICKS: u64 = 16;
/// Data frames a station may be sent ahead of what it sends: each datagram from it gives one
/// back. A Switch's game runs a link frame only when one of the leader's is waiting and answers
/// each run with a datagram, so this many must cover the round trip or the child stalls between
/// frames; past them, its adapter would drop what comes and lose the leader's echoes of the
/// child's commands.
const CREDITS: u32 = 6;
/// Ticks without a datagram from a station after which it is sent to again without credit, so
/// a station that has gone quiet is not left waiting on a frame from us (250 ms).
const CREDIT_TICKS: u64 = 15;
/// A per-console value in the host's record, the same in every captured session.
const HOST_BLOB: [u8; 11] = [
    0x38, 0xf9, 0x50, 0x7e, 0x55, 0xd0, 0x40, 0x19, 0x13, 0xc5, 0x89,
];

/// What a station's stream brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The station's game asks its adapter to join the group.
    Connect {
        station: u16,
    },
    /// Data the station's game sent the group's leader.
    Data {
        station: u16,
        payload: Vec<u8>,
    },
    Note(String),
}

/// What waits to go to a station: an adapter frame of our own, or the leader's game data.
enum Item {
    Control(Vec<u8>),
    Game(Vec<u8>),
}

struct Pending {
    seq: u16,
    flags: u8,
    data: Vec<u8>,
    sent_ms: u64,
}

struct Station {
    ip: [u8; 4],
    mac: [u8; 6],
    id: u16,
    join_number: u8,
    record: Vec<u8>,
    joined: bool,
    up: bool,
    status_acked: bool,
    next_status_ms: u64,
    join_replies: u32,
    next_join_reply_ms: u64,
    next_update_ms: u64,
    update_acked: u16,
    next_probe_ms: u64,
    token: [u8; 4],
    packet_ids: [u16; 2],
    // Its stream: ours to it, then its to us.
    pending: Vec<Pending>,
    next_seq: u16,
    opened: bool,
    receive_started: bool,
    receive_next: u16,
    held: Vec<(u16, Vec<u8>)>,
    /// Since when a frame from it has been missing, with later ones held behind it.
    gap_since: Option<u64>,
    ack_owed: bool,
    // The adapter: its connect id, its slot once the leader's game took it, frames waiting.
    connect_id: Option<[u8; 2]>,
    slot: Option<u8>,
    refused: bool,
    waiting: std::collections::VecDeque<Item>,
    wt_sent: bool,
    wg_owed: Option<u32>,
    uni_sent: bool,
    last_wt_tick: u64,
    // Data frames it may be sent before one of its own, and the tick its last one came.
    credits: u32,
    heard_tick: Option<u64>,
    property_acked: bool,
    next_property_ms: u64,
}

pub struct Host {
    keys: Keys,
    ip: [u8; 4],
    mac: [u8; 6],
    pub id: u16,
    name: Vec<u8>,
    nonce: u64,
    status_seq: u32,
    list_seq: u16,
    joins: u8,
    app: Vec<u8>,
    property_seq: u32,
    tick: u64,
    stations: Vec<Station>,
    /// The leader's last command-free frame: what an idle tick sends, so the child's game
    /// keeps hearing its leader while the leader's game sends nothing new.
    idle: Option<Vec<u8>>,
}

/// Datagrams to send: destination address and bytes.
pub type Out = Vec<([u8; 4], Vec<u8>)>;

pub(crate) fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

pub(crate) fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Sequence order with wraparound.
pub(crate) fn before(a: u16, b: u16) -> bool {
    (b.wrapping_sub(a) as i16) > 0
}

/// An adapter frame: 'W', its kind, the length after this header (LE), the rest.
pub(crate) fn w_frame(kind: u8, rest: &[u8]) -> Vec<u8> {
    let mut f = vec![b'W', kind];
    f.extend_from_slice(&(rest.len() as u16).to_le_bytes());
    f.extend_from_slice(rest);
    f
}

/// A data frame to the child: the leader's frame counter, the send length at 8, the data from
/// 12 padded to four bytes. The one-byte idle frame carries no data.
fn wt(data: &[u8], stamp: u32) -> Vec<u8> {
    let padded = if data == [0] {
        0
    } else {
        (data.len() + 3) & !3
    };
    let mut rest = vec![0u8; 8 + padded];
    rest[0..4].copy_from_slice(&stamp.to_le_bytes());
    rest[4] = data.len() as u8;
    if padded > 0 {
        rest[8..8 + data.len()].copy_from_slice(data);
    }
    w_frame(b'T', &rest)
}

/// A game frame in the GBA wireless link's unicast form: kind 4 in bits 14-17.
fn is_uni(p: &[u8]) -> bool {
    p.len() >= 3 && ((le32(&[p[0], p[1], p[2], 0]) >> 14) & 0xf) == 4
}

/// A leader frame that only says the game's state, which may be sent again in place of a newer
/// one: a unicast frame whose command words (the two bytes at 3, then every 14 bytes) are all
/// zero, or any other frame that is all zero.
fn command_free(p: &[u8]) -> bool {
    if is_uni(p) {
        (3..p.len())
            .step_by(14)
            .all(|i| p[i] == 0 && p.get(i + 1).is_none_or(|&b| b == 0))
    } else {
        p.iter().all(|&b| b == 0)
    }
}

impl Host {
    pub fn new(keys: Keys, ip: [u8; 4], mac: [u8; 6], id: u16, name: &[u8], nonce: u64) -> Host {
        Host {
            keys,
            ip,
            mac,
            id: id.max(2),
            name: name.to_vec(),
            nonce: nonce | 1,
            status_seq: 1,
            list_seq: 0,
            joins: 0,
            app: Vec::new(),
            property_seq: 0,
            tick: 0,
            stations: Vec::new(),
            idle: None,
        }
    }

    /// The room's application data, which accepted stations are told of.
    pub fn set_app_data(&mut self, app: Vec<u8>, now: u64) {
        if app == self.app {
            return;
        }
        self.app = app;
        self.property_seq += 1;
        for s in &mut self.stations {
            s.property_acked = false;
            s.next_property_ms = now;
        }
    }

    /// A station joined the LDN room: the network status goes to it until it answers.
    pub fn add_station(&mut self, ip: [u8; 4], mac: [u8; 6], now: u64, token: [u8; 4]) {
        if self.stations.iter().any(|s| s.ip == ip) {
            return;
        }
        self.joins = self.joins.wrapping_add(1);
        self.status_changed(now);
        self.stations.push(Station {
            ip,
            mac,
            id: 0,
            join_number: self.joins,
            record: Vec::new(),
            joined: false,
            up: false,
            status_acked: false,
            next_status_ms: now,
            join_replies: 0,
            next_join_reply_ms: 0,
            next_update_ms: 0,
            update_acked: 0,
            next_probe_ms: 0,
            token,
            packet_ids: [0, 0],
            pending: Vec::new(),
            next_seq: FIRST_SEQ,
            opened: false,
            receive_started: false,
            receive_next: 0,
            held: Vec::new(),
            gap_since: None,
            ack_owed: false,
            connect_id: None,
            slot: None,
            refused: false,
            waiting: std::collections::VecDeque::new(),
            wt_sent: false,
            wg_owed: None,
            uni_sent: false,
            last_wt_tick: 0,
            credits: CREDITS,
            heard_tick: None,
            property_acked: false,
            next_property_ms: now,
        });
    }

    fn status_changed(&mut self, now: u64) {
        self.status_seq += 1;
        for s in &mut self.stations {
            s.status_acked = false;
            s.next_status_ms = now;
        }
    }

    pub fn remove_station(&mut self, ip: [u8; 4], now: u64) {
        let before = self.stations.len();
        self.stations.retain(|s| s.ip != ip);
        if self.stations.len() != before {
            self.list_seq = self.list_seq.wrapping_add(1);
            self.status_changed(now);
        }
    }

    /// A station's Pia id, once it joined the session.
    pub fn station_id(&self, ip: [u8; 4]) -> Option<u16> {
        self.stations
            .iter()
            .find(|s| s.ip == ip && s.joined)
            .map(|s| s.id)
    }

    /// Frames waiting to go to a station.
    pub fn waiting(&self, id: u16) -> usize {
        self.stations
            .iter()
            .find(|s| s.id == id)
            .map_or(0, |s| s.waiting.len())
    }

    pub fn station_count(&self) -> usize {
        self.stations.len()
    }

    fn at(&self, station: u16) -> Option<usize> {
        self.stations
            .iter()
            .position(|s| s.id == station && s.joined)
    }

    fn next_nonce(&mut self) -> u64 {
        let n = self.nonce;
        self.nonce = self.nonce.wrapping_add(1).max(1);
        n
    }

    /// Outside a station's session (status, property): no destination, flag 2, zipped.
    fn establishing(&mut self, i: usize, src: u16, m: Message, out: &mut Out) {
        let body = pia::encode(&[m]);
        let nonce = self.next_nonce();
        let s = Seal {
            flags: 2,
            dst: 0,
            src,
            id: 0,
            nonce,
            body: &body,
            footer: &[],
            compress: true,
        };
        out.push((self.stations[i].ip, pia::seal(&self.keys, &s, self.ip)));
    }

    /// In a station's session: its id in the footer, packet ids counted per destination (the
    /// 0001 channel apart from the station's own id), bodies of 62 bytes on zipped.
    fn connected(&mut self, i: usize, dst: u16, m: &[Message], zip: bool, out: &mut Out) {
        let body = pia::encode(m);
        let nonce = self.next_nonce();
        let s = &mut self.stations[i];
        let counter = &mut s.packet_ids[usize::from(dst != 1)];
        *counter = if *counter == u16::MAX {
            1
        } else {
            *counter + 1
        };
        let seal = Seal {
            flags: 0,
            dst,
            src: self.id,
            id: *counter,
            nonce,
            body: &body,
            footer: &[s.id],
            compress: zip || body.len() >= 62,
        };
        out.push((s.ip, pia::seal(&self.keys, &seal, self.ip)));
    }

    /// Network status (net type 0x11): the host, then the stations, in six slots.
    fn send_status(&mut self, i: usize, out: &mut Out) {
        let mut p = vec![0u8; 30 + 6 * 22];
        p[0] = 1;
        p[1] = 0x11;
        p[2..4].copy_from_slice(&(6u16 * 22).to_be_bytes());
        p[4..8].copy_from_slice(&self.status_seq.to_be_bytes());
        p[8..10].copy_from_slice(&self.id.to_be_bytes());
        p[10..16].copy_from_slice(&self.mac);
        p[22..26].copy_from_slice(&self.keys.network_id.to_be_bytes());
        p[26] = 1;
        p[28] = 6;
        let ips: Vec<[u8; 4]> = std::iter::once(self.ip)
            .chain(self.stations.iter().map(|s| s.ip))
            .collect();
        for k in 0..6 {
            let e = &mut p[30 + 22 * k..52 + 22 * k];
            e[1] = 0xff;
            if let Some(ip) = ips.get(k) {
                e[1] = k as u8;
                e[4..8].copy_from_slice(ip);
                e[20..22].copy_from_slice(&pia::PORT.to_be_bytes());
            }
        }
        self.establishing(i, self.id, Message::new(pia::NET, p), out);
    }

    /// Room property (net type 0x50): the application data, Pia's header apart.
    fn send_property(&mut self, i: usize, out: &mut Out) {
        let len = self.app.len();
        let head = len.min(92);
        let mut p = vec![0u8; 38];
        p[0] = 1;
        p[1] = 0x50;
        p[2..4].copy_from_slice(&(len as u16).to_be_bytes());
        p[4..8].copy_from_slice(&self.property_seq.to_be_bytes());
        p[12..16].copy_from_slice(&self.keys.network_id.to_be_bytes());
        p[17] = 1 + self.stations.len() as u8;
        p[19] = 6;
        p[26..30].copy_from_slice(&[0x57, 0x0f, 1, 1]);
        p[30..34].copy_from_slice(&(head as u32).to_be_bytes());
        p[34..38].copy_from_slice(&((len - head) as u32).to_be_bytes());
        p.extend_from_slice(&self.app);
        self.establishing(i, self.id, Message::new(pia::NET, p), out);
    }

    /// The session update and the join response, together.
    fn send_join(&mut self, i: usize, out: &mut Out) {
        let list = self.station_list();
        let s = &self.stations[i];
        let position = 1 + self
            .stations
            .iter()
            .filter(|o| o.joined && o.join_number < s.join_number)
            .count() as u8;
        let mut r = vec![0u8; 37];
        r[..4].copy_from_slice(&[2, 0x0d, 7, 1]);
        r[8..12].copy_from_slice(&s.token);
        r[12..18].copy_from_slice(&self.mac);
        r[20..22].copy_from_slice(&self.id.to_be_bytes());
        r[22..28].copy_from_slice(&s.mac);
        r[30..32].copy_from_slice(&s.id.to_be_bytes());
        r[32] = position;
        r[34] = s.join_number;
        r[36] = s.join_number.wrapping_sub(1);
        let id = s.id;
        self.connected(i, 1, &[Message::new(SESSION, list)], true, out);
        self.connected(i, id, &[Message::new(SESSION, r)], false, out);
    }

    /// Session update (type 5): the host's record, then each joined station's in join order.
    fn station_list(&self) -> Vec<u8> {
        let mut joined: Vec<&Station> = self.stations.iter().filter(|s| s.joined).collect();
        joined.sort_by_key(|s| s.join_number);
        let address = |p: &mut Vec<u8>, mac: &[u8; 6], id: u16, ip: [u8; 4]| {
            p.extend_from_slice(mac);
            p.extend_from_slice(&[0, 0]);
            p.extend_from_slice(&id.to_be_bytes());
            p.extend_from_slice(&ip);
            p.extend_from_slice(&pia::PORT.to_be_bytes());
        };
        let mut p = vec![5];
        p.extend_from_slice(&self.list_seq.wrapping_sub(1).to_be_bytes());
        p.extend_from_slice(&[1, 0, 0, 3]);
        p.extend_from_slice(&self.mac);
        p.extend_from_slice(&[0, 0]);
        p.extend_from_slice(&self.id.to_be_bytes());
        p.push(1 + joined.len() as u8);
        p.push(0);
        p.extend_from_slice(&self.list_seq.to_be_bytes());
        p.extend_from_slice(&[0; 6]);
        address(&mut p, &self.mac, self.id, self.ip);
        p.extend_from_slice(&[0; 37]);
        p.extend_from_slice(&[1, 1, 0, 0, 0x10, 0, 0, 0, 0]);
        p.extend_from_slice(&HOST_BLOB);
        p.extend_from_slice(&[0, 0, 0]);
        p.push(self.name.len() as u8);
        p.push(1);
        p.extend_from_slice(&self.name);
        for (k, s) in joined.iter().enumerate() {
            address(&mut p, &s.mac, s.id, s.ip);
            p.extend_from_slice(&[k as u8 + 1, 0, s.join_number, 0]);
            p.extend_from_slice(&[0; 33]);
            p.extend_from_slice(&[1, 1, 0, 0]);
            p.extend_from_slice(&s.record);
        }
        p
    }

    /// A datagram from `from`: what to send back, and what it brought.
    pub fn receive(&mut self, from: [u8; 4], d: &[u8], now: u64) -> (Out, Vec<Event>) {
        let (mut out, mut events) = (Out::new(), Vec::new());
        let Some(i) = self.stations.iter().position(|s| s.ip == from) else {
            return (out, events);
        };
        let messages =
            pia::open(&self.keys, d, from).and_then(|p| Ok((p.src, pia::messages(&p.body)?)));
        match messages {
            Ok((src, messages)) => {
                let s = &mut self.stations[i];
                s.heard_tick = Some(self.tick);
                s.credits = (s.credits + 1).min(CREDITS);
                for m in messages {
                    self.dispatch(i, src, &m, now, &mut out, &mut events);
                }
            }
            Err(e) => events.push(Event::Note(format!("a datagram from {from:?}: {e}"))),
        }
        if self.stations[i].ack_owed {
            self.send_stream(i, Vec::new(), &mut out);
        }
        (out, events)
    }

    fn dispatch(
        &mut self,
        i: usize,
        src: u16,
        m: &Message,
        now: u64,
        out: &mut Out,
        events: &mut Vec<Event>,
    ) {
        let p = &m.payload;
        match m.protocol {
            pia::NET if p.len() >= 8 && p[0] == 1 => {
                let seq = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
                let s = &mut self.stations[i];
                match p[1] {
                    0x12 if seq == self.status_seq => s.status_acked = true,
                    0x51 if seq == self.property_seq => s.property_acked = true,
                    _ => {}
                }
            }
            SESSION if !p.is_empty() => match p[0] {
                0 => self.on_join(i, src, p, now, out, events),
                6 if p.len() >= 15 => self.stations[i].update_acked = be16(&p[13..]),
                _ => {}
            },
            RTT if p.len() >= 21 && p[0] == 0 && self.stations[i].joined => {
                let mut r = vec![0u8; 21];
                r[0] = 1;
                r[1..9].copy_from_slice(&p[1..9]);
                r[13..17].copy_from_slice(&((now * 1000) as u32).to_be_bytes());
                r[17..19].copy_from_slice(&self.stations[i].id.to_be_bytes());
                r[19..21].copy_from_slice(&self.id.to_be_bytes());
                self.connected(i, 1, &[Message::new(RTT, r)], false, out);
            }
            RELIABLE if self.stations[i].joined => self.on_reliable(i, p, now, events),
            _ => {}
        }
    }

    fn on_join(
        &mut self,
        i: usize,
        src: u16,
        p: &[u8],
        now: u64,
        out: &mut Out,
        events: &mut Vec<Event>,
    ) {
        // Past the protocol list: version, random, constant id, variable id, NAT, IPv6,
        // token, the host's ids, players, participants, address, then the player records.
        let Some(&protocols) = p.get(1) else { return };
        let base = 2 + 2 * protocols as usize;
        if p.len() < base + 69 {
            return;
        }
        let id = match be16(&p[base + 14..]) {
            0 => src,
            id => id,
        };
        if id == 0 || id == self.id {
            return;
        }
        let s = &mut self.stations[i];
        if s.joined {
            if id == s.id {
                self.send_join(i, out);
            }
            return;
        }
        let mac = &p[base + 6..base + 12];
        if mac.iter().any(|&b| b != 0) {
            s.mac.copy_from_slice(mac);
        }
        s.id = id;
        s.record = p[base + 69..].to_vec();
        s.joined = true;
        s.join_replies = 1;
        s.next_join_reply_ms = now + JOIN_REPLY_EVERY_MS;
        s.next_update_ms = now + UPDATE_EVERY_MS;
        s.next_probe_ms = now + PROBE_FIRST_MS;
        self.list_seq = self.list_seq.wrapping_add(1);
        for o in &mut self.stations {
            o.next_update_ms = now;
        }
        events.push(Event::Note(format!("station {id:04x} joined the session")));
        self.send_join(i, out);
    }

    fn on_reliable(&mut self, i: usize, p: &[u8], now: u64, events: &mut Vec<Event>) {
        if p.len() < 8 || p[7] != 0 || be16(&p[1..]) as usize > p.len() - 8 {
            return;
        }
        let (len, seq, low) = (be16(&p[1..]) as usize, be16(&p[3..]), be16(&p[5..]));
        let inner = &p[8..8 + len];
        let s = &mut self.stations[i];
        if p[0] & 1 == 0 {
            // An acknowledgement: everything before `next`, and a bitmap past it.
            if inner.len() >= 20 {
                let next = be16(&inner[2..]);
                s.pending.retain(|e| {
                    let bit = e.seq.wrapping_sub(next).wrapping_sub(1) as usize;
                    !(before(e.seq, next)
                        || (bit < 128 && inner[4 + bit / 8] & (1 << (bit % 8)) != 0))
                });
            }
            return;
        }
        s.up = true;
        s.ack_owed = true;
        if !s.receive_started {
            s.receive_started = true;
            s.receive_next = low;
        }
        let mut ready = Vec::new();
        if seq == s.receive_next {
            ready.push(inner.to_vec());
            s.receive_next = s.receive_next.wrapping_add(1);
            while let Some(k) = s.held.iter().position(|(q, _)| *q == s.receive_next) {
                ready.push(s.held.remove(k).1);
                s.receive_next = s.receive_next.wrapping_add(1);
            }
        } else if before(s.receive_next, seq) && !s.held.iter().any(|(q, _)| *q == seq) {
            if s.held.len() >= HELD {
                // full: the gap is given up now rather than this frame lost too
                s.gap_since = Some(now.saturating_sub(GAP_GIVE_UP_MS));
            }
            s.held.push((seq, inner.to_vec()));
        }
        if s.held.is_empty() {
            s.gap_since = None;
        } else if s.gap_since.is_none() {
            s.gap_since = Some(now);
        } else if s.gap_since.is_some_and(|t| now - t >= GAP_GIVE_UP_MS) {
            // past the gap to the oldest frame held, and on from there
            s.held.sort_by_key(|(q, _)| q.wrapping_sub(s.receive_next));
            s.receive_next = s.held[0].0;
            while let Some(k) = s.held.iter().position(|(q, _)| *q == s.receive_next) {
                ready.push(s.held.remove(k).1);
                s.receive_next = s.receive_next.wrapping_add(1);
            }
            s.gap_since = (!s.held.is_empty()).then_some(now);
        }
        for f in ready {
            self.on_frame(i, &f, events);
        }
    }

    /// An adapter frame from a station, in order. Other frames (the stream's opening
    /// metadata) say nothing the leader's game needs.
    fn on_frame(&mut self, i: usize, f: &[u8], events: &mut Vec<Event>) {
        if f.len() < 4 || f[0] != b'W' || u16::from_le_bytes([f[2], f[3]]) as usize + 4 != f.len() {
            return;
        }
        let s = &mut self.stations[i];
        match f[1] {
            b'C' if f.len() >= 6 && !s.refused => {
                let first = s.connect_id.is_none();
                s.connect_id = Some([f[4], f[5]]);
                if first || s.slot.is_none() {
                    events.push(Event::Connect { station: s.id });
                }
            }
            b'T' if f.len() >= 12 => {
                let Some(slot) = s.slot else { return };
                let mut n = ((le32(&f[8..]) >> (8 + 5 * slot as u32)) & 0x1f) as usize;
                if n == 0 {
                    n = (f[8] & 0x7f) as usize;
                }
                let n = n.min(f.len() - 12);
                if n > 0 {
                    events.push(Event::Data {
                        station: s.id,
                        payload: f[12..12 + n].to_vec(),
                    });
                }
            }
            _ => {}
        }
    }

    /// The leader's game took the station into its group as client `slot`.
    pub fn accept(&mut self, station: u16, slot: u8, adapter_id: u16, now: u64) {
        let Some(i) = self.at(station) else { return };
        let running = self
            .stations
            .iter()
            .any(|s| s.slot.is_some() && s.id != station);
        let s = &mut self.stations[i];
        let Some(connect) = s.connect_id else { return };
        // joining a group already under way, it hears the leader from here on
        if running {
            s.waiting.retain(|w| matches!(w, Item::Control(_)));
        }
        s.slot = Some(slot);
        s.last_wt_tick = self.tick;
        let mut rest = adapter_id.to_le_bytes().to_vec();
        rest.extend_from_slice(&connect);
        rest.extend_from_slice(&[slot, 0]);
        s.waiting.push_front(Item::Control(w_frame(b'A', &rest)));
        s.next_property_ms = now;
    }

    /// The leader's game would not take the station, or let it go.
    pub fn refuse(&mut self, station: u16) {
        let Some(i) = self.at(station) else { return };
        let s = &mut self.stations[i];
        s.waiting.retain(|w| matches!(w, Item::Control(_)));
        if let Some(connect) = s.connect_id {
            s.waiting.push_back(Item::Control(w_frame(b'D', &connect)));
        }
        s.refused = true;
        s.slot = None;
    }

    /// A frame the leader's game sent its group: to every station in it, or, until a group is
    /// running, to every station in the room, kept for when it is taken in. A command-free
    /// frame takes the place of one still waiting behind the others.
    pub fn parent_frame(&mut self, payload: &[u8]) {
        let free = command_free(payload);
        if free && !self.stations.is_empty() {
            self.idle = Some(payload.to_vec());
        }
        let running = self.stations.iter().any(|s| s.slot.is_some());
        for s in &mut self.stations {
            if s.slot.is_none() && (running || s.refused) {
                continue;
            }
            if free {
                if let Some(Item::Game(back)) = s.waiting.back_mut() {
                    if command_free(back) {
                        *back = payload.to_vec();
                        continue;
                    }
                }
            }
            // Full, a frame that says only the state is the one to lose: a command carries the
            // leader's echo of the child's block fragments, and one lost leaves the child's send
            // open until the leader drops it.
            if s.waiting.len() >= WAITING {
                if free {
                    continue;
                }
                let game = |w: &Item| matches!(w, Item::Game(_));
                let stale = s
                    .waiting
                    .iter()
                    .position(|w| matches!(w, Item::Game(g) if command_free(g)))
                    .or_else(|| s.waiting.iter().position(game));
                if let Some(at) = stale {
                    s.waiting.remove(at);
                }
            }
            s.waiting.push_back(Item::Game(payload.to_vec()));
        }
    }

    fn stream_frame(s: &mut Station, frame: Vec<u8>, now: u64) -> Option<Vec<u8>> {
        if s.pending.len() >= IN_FLIGHT {
            return None;
        }
        let flags = if s.opened { 7 } else { 15 };
        s.opened = true;
        let seq = s.next_seq;
        s.next_seq = s.next_seq.wrapping_add(1);
        let low = s.pending.first().map_or(seq, |e| e.seq);
        let w = wrap(flags, seq, low, &frame);
        s.pending.push(Pending {
            seq,
            flags,
            data: frame,
            sent_ms: now,
        });
        Some(w)
    }

    /// Stream messages in one datagram, with our acknowledgement if one is owed.
    fn send_stream(&mut self, i: usize, mut m: Vec<Message>, out: &mut Out) {
        let s = &mut self.stations[i];
        if s.ack_owed || !s.held.is_empty() {
            s.ack_owed = false;
            let mut a = vec![0u8; 20];
            a[1] = 1;
            a[2..4].copy_from_slice(&s.receive_next.to_be_bytes());
            for (q, _) in &s.held {
                let bit = q.wrapping_sub(s.receive_next).wrapping_sub(1) as usize;
                if bit < 128 {
                    a[4 + bit / 8] |= 1 << (bit % 8);
                }
            }
            let low = s.pending.first().map_or(s.next_seq, |e| e.seq);
            m.push(Message {
                flags: 0x40,
                protocol: RELIABLE,
                payload: wrap(0, FIRST_SEQ, low, &a),
            });
        }
        if !m.is_empty() {
            let id = s.id;
            self.connected(i, id, &m, false, out);
        }
    }

    /// Each station's stream, for the room's trace: its slot, our frames unacknowledged and the
    /// next one's sequence, what waits to go, and its frames held out of order.
    pub fn trace(&self) -> String {
        self.stations
            .iter()
            .map(|s| {
                format!(
                    "{:04x} slot {:?} up {} unacked {} next {:04x} waiting {} recv {:04x} held {}",
                    s.id,
                    s.slot,
                    s.up,
                    s.pending.len(),
                    s.next_seq,
                    s.waiting.len(),
                    s.receive_next,
                    s.held.len()
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// One clock tick, once a GBA frame: timers, and a frame of the stream to each station.
    pub fn tick(&mut self, now: u64) -> Out {
        self.tick += 1;
        let stamp = self.tick as u32;
        let mut out = Out::new();
        for i in 0..self.stations.len() {
            let s = &self.stations[i];
            if (!s.status_acked || !s.joined) && now >= s.next_status_ms {
                self.stations[i].next_status_ms = now + STATUS_EVERY_MS;
                self.send_status(i, &mut out);
            }
            let s = &self.stations[i];
            if !s.joined {
                continue;
            }
            if !s.up && s.join_replies < JOIN_REPLIES && now >= s.next_join_reply_ms {
                let s = &mut self.stations[i];
                s.join_replies += 1;
                s.next_join_reply_ms = now + JOIN_REPLY_EVERY_MS;
                s.next_update_ms = now + UPDATE_EVERY_MS;
                self.send_join(i, &mut out);
            } else if s.up && s.update_acked != self.list_seq && now >= s.next_update_ms {
                self.stations[i].next_update_ms = now + UPDATE_EVERY_MS;
                let list = self.station_list();
                self.connected(i, 1, &[Message::new(SESSION, list)], true, &mut out);
            }
            let s = &self.stations[i];
            if s.slot.is_some()
                && !self.app.is_empty()
                && !s.property_acked
                && now >= s.next_property_ms
            {
                self.stations[i].next_property_ms = now + PROPERTY_EVERY_MS;
                self.send_property(i, &mut out);
            }
            if now >= self.stations[i].next_probe_ms {
                self.stations[i].next_probe_ms = now + PROBE_EVERY_MS;
                let mut p = vec![0u8; 21];
                p[1..9].copy_from_slice(&(now * 19200).to_be_bytes());
                p[13..17].copy_from_slice(&((now * 1000) as u32).to_be_bytes());
                p[19..21].copy_from_slice(&self.id.to_be_bytes());
                self.connected(i, 1, &[Message::new(RTT, p)], false, &mut out);
            }
            let m = self.stream_tick(i, stamp, now);
            if !m.is_empty() || self.stations[i].ack_owed {
                self.send_stream(i, m, &mut out);
            }
        }
        out
    }

    /// Resends first, then a control frame or the next game frame, or the idle frame.
    fn stream_tick(&mut self, i: usize, stamp: u32, now: u64) -> Vec<Message> {
        let tick = self.tick;
        let idle = self.idle.clone().unwrap_or_else(|| vec![0]);
        let s = &mut self.stations[i];
        let mut m = Vec::new();
        let low = s.pending.first().map_or(s.next_seq, |e| e.seq);
        for e in s
            .pending
            .iter_mut()
            .filter(|e| now.saturating_sub(e.sent_ms) >= RESEND_MS)
            .take(2)
        {
            e.sent_ms = now;
            m.push(Message::new(RELIABLE, wrap(e.flags, e.seq, low, &e.data)));
        }
        // The first frame after a data frame: WG 0. Before the first unicast game frame: WG 1.
        if let Some(v) = s.wg_owed {
            if let Some(w) = Host::stream_frame(s, w_frame(b'G', &v.to_le_bytes()), now) {
                m.push(Message::new(RELIABLE, w));
                s.wg_owed = None;
            }
        }
        // only the room's stations taken into the group hear the leader
        if s.slot.is_none() && matches!(s.waiting.front(), Some(Item::Game(_))) {
            return m;
        }
        let (frame, queued) = match s.waiting.front() {
            Some(Item::Control(f)) => (f.clone(), true),
            Some(Item::Game(f)) if is_uni(f) && !s.uni_sent => {
                if let Some(w) = Host::stream_frame(s, w_frame(b'G', &1u32.to_le_bytes()), now) {
                    m.push(Message::new(RELIABLE, w));
                    s.uni_sent = true;
                }
                return m;
            }
            Some(Item::Game(f)) => (wt(f, stamp), true),
            None if s.slot.is_some() && tick - s.last_wt_tick >= IDLE_TICKS => {
                (wt(&idle, stamp), false)
            }
            None => return m,
        };
        let data = frame[1] == b'T';
        // A station heard from lately is sent data at its own pace.
        let pacing = s.heard_tick.is_some_and(|h| tick - h < CREDIT_TICKS);
        if data && pacing && s.credits == 0 {
            return m;
        }
        if let Some(w) = Host::stream_frame(s, frame, now) {
            m.push(Message::new(RELIABLE, w));
            if queued {
                s.waiting.pop_front();
            }
            if data {
                s.last_wt_tick = tick;
                s.credits = s.credits.saturating_sub(1);
                if !s.wt_sent {
                    s.wt_sent = true;
                    s.wg_owed = Some(0);
                }
            }
        }
        m
    }
}

/// A stream message: flags (15 opens the stream, 7 after, 0 an acknowledgement), length,
/// sequence, the sender's oldest unacknowledged, 0, the frame.
pub(crate) fn wrap(flags: u8, seq: u16, low: u16, data: &[u8]) -> Vec<u8> {
    let mut w = vec![flags];
    w.extend_from_slice(&(data.len() as u16).to_be_bytes());
    w.extend_from_slice(&seq.to_be_bytes());
    w.extend_from_slice(&low.to_be_bytes());
    w.push(0);
    w.extend_from_slice(data);
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST_IP: [u8; 4] = [169, 254, 9, 1];
    const STATION_IP: [u8; 4] = [169, 254, 9, 2];
    const STATION: u16 = 0xbfd4;

    fn from_station(keys: &Keys, m: Vec<Message>) -> Vec<u8> {
        let body = pia::encode(&m);
        let s = Seal {
            flags: 2,
            dst: 0,
            src: STATION,
            id: 0,
            nonce: 7,
            body: &body,
            footer: &[],
            compress: true,
        };
        pia::seal(keys, &s, STATION_IP)
    }

    fn opened(keys: &Keys, out: &Out) -> Vec<Message> {
        out.iter()
            .flat_map(|(_, d)| pia::messages(&pia::open(keys, d, HOST_IP).unwrap().body).unwrap())
            .collect()
    }

    fn join_request() -> Vec<u8> {
        let mut p = vec![0, 1, 13, 7, 0, 88, 1, 2, 3, 4];
        p.extend_from_slice(&[9; 6]);
        p.extend_from_slice(&[0, 0]);
        p.extend_from_slice(&STATION.to_be_bytes());
        p.extend_from_slice(&[0; 2 + 32 + 8 + 2]);
        p.extend_from_slice(&[1, 1, 0, 169, 254, 9, 2, 0x30, 0x39]);
        p.extend_from_slice(b"player record");
        p
    }

    fn frame(seq: u16, f: &[u8]) -> Message {
        Message::new(
            RELIABLE,
            wrap(if seq == FIRST_SEQ { 15 } else { 7 }, seq, FIRST_SEQ, f),
        )
    }

    fn joined() -> (Keys, Host) {
        let keys = Keys::for_ssid(&[3; 16]);
        let mut host = Host::new(
            keys.clone(),
            HOST_IP,
            [1, 2, 3, 4, 5, 6],
            0x1234,
            b"RED",
            99,
        );
        host.add_station(STATION_IP, [9; 6], 0, [7; 4]);
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![Message::new(SESSION, join_request())]),
            0,
        );
        (keys, host)
    }

    #[test]
    fn a_station_hears_the_status_and_then_is_answered_when_it_joins() {
        let keys = Keys::for_ssid(&[3; 16]);
        let mut host = Host::new(
            keys.clone(),
            HOST_IP,
            [1, 2, 3, 4, 5, 6],
            0x1234,
            b"RED",
            99,
        );
        host.add_station(STATION_IP, [9; 6], 0, [7; 4]);
        let first = opened(&keys, &host.tick(0));
        assert_eq!((first[0].protocol, first[0].payload[1]), (pia::NET, 0x11));
        assert!(host.tick(100).is_empty(), "repeated only every 500 ms");
        let join = from_station(&keys, vec![Message::new(SESSION, join_request())]);
        let (out, events) = host.receive(STATION_IP, &join, 200);
        assert!(events.contains(&Event::Note("station bfd4 joined the session".into())));
        let answer = opened(&keys, &out);
        assert_eq!(
            answer.iter().map(|m| m.payload[0]).collect::<Vec<_>>(),
            vec![5, 2]
        );
        assert!(answer[0].payload.ends_with(b"player record"));
        assert_eq!(&answer[1].payload[30..32], &STATION.to_be_bytes());
    }

    #[test]
    fn frames_are_taken_in_order_and_acknowledged() {
        let (keys, mut host) = joined();
        let connect = w_frame(b'C', &[0x15, 0xe5]);
        let (_, events) = host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ + 1, &connect)]),
            10,
        );
        assert!(events.is_empty(), "held until the frame before it comes");
        let (out, events) = host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, b"J\x00")]),
            20,
        );
        assert_eq!(events, vec![Event::Connect { station: STATION }]);
        let ack = opened(&keys, &out)
            .into_iter()
            .find(|m| m.protocol == RELIABLE)
            .expect("an acknowledgement");
        assert_eq!(
            (ack.flags, &ack.payload[10..12]),
            (0x40, &(FIRST_SEQ + 2).to_be_bytes()[..])
        );
    }

    #[test]
    fn once_accepted_the_leaders_frames_go_out_as_data_frames() {
        let (keys, mut host) = joined();
        let connect = w_frame(b'C', &[0x15, 0xe5]);
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &connect)]),
            10,
        );
        host.accept(STATION, 0, 1, 20);
        host.parent_frame(&[1, 2, 3, 4, 5]);
        let sent: Vec<Vec<u8>> = (0..4)
            .flat_map(|t| opened(&keys, &host.tick(30 + t)))
            .filter(|m| m.protocol == RELIABLE && m.flags == 0)
            .map(|m| m.payload[8..].to_vec())
            .collect();
        assert_eq!(
            &sent[0],
            &w_frame(b'A', &[1, 0, 0x15, 0xe5, 0, 0]),
            "WA first"
        );
        assert_eq!(&sent[1][..2], b"WT");
        assert_eq!(&sent[1][12..17], &[1, 2, 3, 4, 5]);
        assert_eq!(
            sent[2],
            w_frame(b'G', &[0; 4]),
            "WG 0 after the first data frame"
        );

        // The child's data, in its slot's bits of the send header.
        let mut rest = vec![0u8; 8 + 4];
        rest[4..8].copy_from_slice(&(3u32 << 8).to_le_bytes());
        rest[8..11].copy_from_slice(&[7, 8, 9]);
        let (_, events) = host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ + 1, &w_frame(b'T', &rest))]),
            40,
        );
        assert_eq!(
            events,
            vec![Event::Data {
                station: STATION,
                payload: vec![7, 8, 9]
            }]
        );
    }

    /// The leader's frames from before it took the station in still reach it, after its WA:
    /// the child's game hears what its leader said while asking whether to accept.
    #[test]
    fn frames_sent_before_the_accept_follow_it() {
        let (keys, mut host) = joined();
        let connect = w_frame(b'C', &[0x15, 0xe5]);
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &connect)]),
            10,
        );
        host.parent_frame(&[1, 2, 3]);
        let early: Vec<_> = opened(&keys, &host.tick(15))
            .into_iter()
            .filter(|m| m.protocol == RELIABLE && m.flags == 0)
            .collect();
        assert!(
            early.iter().all(|m| &m.payload[8..10] != b"WT"),
            "nothing before WA"
        );
        host.accept(STATION, 0, 1, 20);
        let sent: Vec<Vec<u8>> = (0..3)
            .flat_map(|t| opened(&keys, &host.tick(30 + t)))
            .filter(|m| m.protocol == RELIABLE && m.flags == 0)
            .map(|m| m.payload[8..].to_vec())
            .collect();
        assert_eq!(&sent[0][..2], b"WA");
        assert_eq!(&sent[1][..2], b"WT");
        assert_eq!(&sent[1][12..15], &[1, 2, 3]);
    }

    /// With nothing new from its game, the leader's last command-free frame goes again, not an
    /// empty one: a child's adapter given only empty frames drops the link after 4 s.
    #[test]
    fn an_idle_tick_repeats_the_last_command_free_frame() {
        let (keys, mut host) = joined();
        let connect = w_frame(b'C', &[0x15, 0xe5]);
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &connect)]),
            10,
        );
        host.accept(STATION, 0, 1, 20);
        // a unicast frame (kind 4 in bits 14-17) whose command words are zero
        let state = [0x00, 0x00, 0x01, 0, 0, 5, 6];
        assert!(command_free(&state));
        host.parent_frame(&state);
        let wts: Vec<Vec<u8>> = (0..40)
            .flat_map(|t| opened(&keys, &host.tick(30 + t)))
            .filter(|m| m.protocol == RELIABLE && m.flags == 0)
            .map(|m| m.payload[8..].to_vec())
            .filter(|f| &f[..2] == b"WT")
            .collect();
        assert!(wts.len() >= 2, "the frame, then an idle repeat");
        assert!(wts.iter().all(|f| f[12..19] == state), "{wts:?}");
    }

    #[test]
    fn a_command_free_frame_replaces_one_still_waiting() {
        let (keys, mut host) = joined();
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &w_frame(b'C', &[1, 2]))]),
            10,
        );
        host.accept(STATION, 0, 1, 20);
        let (a, b) = ([0x00, 0x00, 0x01, 0, 0, 1], [0x00, 0x00, 0x01, 0, 0, 2]);
        let command = [0x00, 0x00, 0x01, 0x22, 0x11, 3];
        assert!(!command_free(&command));
        host.parent_frame(&a);
        host.parent_frame(&b);
        host.parent_frame(&command);
        host.parent_frame(&a);
        let games: Vec<_> = host.stations[0]
            .waiting
            .iter()
            .filter_map(|w| match w {
                Item::Game(g) => Some(g.clone()),
                Item::Control(_) => None,
            })
            .collect();
        assert_eq!(games, vec![b.to_vec(), command.to_vec(), a.to_vec()]);
    }

    /// With the queue full, a command frame is never the one lost: a command-free frame makes
    /// way for it, and a new command-free frame is the one left out.
    #[test]
    fn a_full_queue_keeps_the_leaders_commands() {
        let (keys, mut host) = joined();
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &w_frame(b'C', &[1, 2]))]),
            10,
        );
        host.accept(STATION, 0, 1, 20);
        let command = |n: u8| [0x00, 0x00, 0x01, 0x88, 0x00, n];
        let state = [0x00, 0x00, 0x01, 0, 0, 0xee];
        host.parent_frame(&state);
        // the WA waits too: with it, the state frame and these, the queue is full
        for n in 0..WAITING as u8 - 2 {
            host.parent_frame(&command(n));
        }
        host.parent_frame(&command(100));
        host.parent_frame(&[0x00, 0x00, 0x01, 0, 0, 0xdd]);
        let games: Vec<Vec<u8>> = host.stations[0]
            .waiting
            .iter()
            .filter_map(|w| match w {
                Item::Game(g) => Some(g.clone()),
                Item::Control(_) => None,
            })
            .collect();
        assert!(
            games.iter().all(|g| !command_free(g)),
            "the state frame made way"
        );
        assert_eq!(games.last().unwrap(), &command(100).to_vec());
        assert_eq!(
            games.first().unwrap(),
            &command(0).to_vec(),
            "no command lost"
        );
    }

    /// A frame lost from a Switch's stream holds the ones behind it back, but only for a
    /// while: it does not send it again, so after 300 ms they go on to the game without it.
    #[test]
    fn a_gap_in_a_childs_stream_is_given_up() {
        let (keys, mut host) = joined();
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &w_frame(b'C', &[0x15, 0xe5]))]),
            10,
        );
        host.accept(STATION, 0, 1, 20);
        let send = |host: &mut Host, seq: u16, k: u8, now: u64| {
            let (_, events) = host.receive(
                STATION_IP,
                &from_station(&keys, vec![frame(FIRST_SEQ + seq, &wt(&[0x10, k], 1))]),
                now,
            );
            events
                .into_iter()
                .filter_map(|e| match e {
                    Event::Data { payload, .. } => Some(payload[1]),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(send(&mut host, 1, 1, 100), vec![1]);
        // the second is lost
        assert!(send(&mut host, 3, 3, 110).is_empty(), "held behind the gap");
        assert!(send(&mut host, 4, 4, 200).is_empty(), "still held");
        assert_eq!(
            send(&mut host, 5, 5, 110 + GAP_GIVE_UP_MS),
            vec![3, 4, 5],
            "the gap given up, the rest in order"
        );
        assert_eq!(send(&mut host, 6, 6, 500), vec![6], "and on as before");
    }

    /// A child heard from lately is sent the leader's frames only as fast as it sends: past its
    /// credits nothing goes, each datagram from it lets one more go, and once it has been quiet
    /// 250 ms frames go again regardless.
    #[test]
    fn a_busy_child_is_sent_frames_at_its_own_pace() {
        let (keys, mut host) = joined();
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &w_frame(b'C', &[0x15, 0xe5]))]),
            10,
        );
        host.accept(STATION, 0, 1, 20);
        let wts = |host: &mut Host, from: u64, ticks: u64| {
            (from..from + ticks)
                .flat_map(|t| opened(&keys, &host.tick(t)))
                .filter(|m| m.protocol == RELIABLE && m.flags == 0)
                .filter(|m| &m.payload[8..10] == b"WT")
                .count()
        };
        // the child's first frame starts the pacing
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ + 1, &wt(&[0x10, 0x20], 1))]),
            25,
        );
        for n in 0..10u8 {
            host.parent_frame(&[0x00, 0x00, 0x01, 0x88, 0x00, n]);
        }
        assert_eq!(
            wts(&mut host, 30, 13),
            CREDITS as usize,
            "the credits, then nothing"
        );
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ + 2, &wt(&[0x10, 0x21], 2))]),
            43,
        );
        assert_eq!(wts(&mut host, 43, 3), 1, "one of its frames, one of ours");
        assert!(wts(&mut host, 46, 20) > 0, "a quiet child is sent to again");
    }

    /// A child that answers every frame is sent one every tick: the leader's whole pace, with no
    /// backlog for its frames to be dropped from.
    #[test]
    fn a_child_that_keeps_answering_gets_a_frame_every_tick() {
        let (keys, mut host) = joined();
        host.receive(
            STATION_IP,
            &from_station(&keys, vec![frame(FIRST_SEQ, &w_frame(b'C', &[0x15, 0xe5]))]),
            10,
        );
        host.accept(STATION, 0, 1, 20);
        for n in 0..12u8 {
            host.parent_frame(&[0x00, 0x00, 0x01, 0x88, 0x00, n]);
        }
        let mut sent_at = Vec::new();
        for t in 0..12u64 {
            // the child keeps sending, so it never runs short of credits
            host.receive(
                STATION_IP,
                &from_station(
                    &keys,
                    vec![frame(FIRST_SEQ + 1 + t as u16, &wt(&[0x10], 1))],
                ),
                25 + t,
            );
            let wts = opened(&keys, &host.tick(30 + t))
                .into_iter()
                .filter(|m| m.protocol == RELIABLE && m.flags == 0)
                .filter(|m| &m.payload[8..10] == b"WT")
                .count();
            if wts > 0 {
                sent_at.push(t);
            }
        }
        // the first ticks carry the accept; from then on, one every tick
        assert!(sent_at.len() >= 9, "{sent_at:?}");
        assert!(sent_at.windows(2).all(|w| w[1] - w[0] == 1), "{sent_at:?}");
    }
}
