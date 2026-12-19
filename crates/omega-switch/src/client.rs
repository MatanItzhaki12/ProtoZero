//! The joining side of a Pia session, as a state machine: the handheld as a station of a
//! Switch's room, its game the group's child. Datagrams and clock ticks in, datagrams and the
//! leader's wireless-adapter frames out.
//!
//! The mirror of [`crate::session::Host`]. Where the host's side gives no layout (the join
//! request's player record, the session update's acknowledgement, the stream's opening
//! metadata and the child's acknowledgement of the leader's data frames, WK), the byte
//! layouts are the ones GB-Link (switch.gblink.io) records for its board joining a Switch.

use std::collections::VecDeque;

use crate::pia::{self, Keys, Message, Seal};
use crate::session::{
    be16, before, le32, w_frame, wrap, Out, FIRST_SEQ, GAP_GIVE_UP_MS, HELD, RELIABLE, RESEND_MS,
    RTT, SESSION,
};

/// The protocols and versions a join request names: Pia's own (1), RTT (3), 5, the reliable
/// stream (10), the session (13) and 15.
const PROTOCOLS: [(u8, u8); 6] = [(1, 0), (3, 5), (5, 1), (10, 3), (13, 7), (15, 0)];
/// The stream's first frame: 'J', its game's version and title.
const TITLE: &[u8] = b"LeafGreen_e";
/// Frames of ours the host has not acknowledged, past which no new one goes.
const IN_FLIGHT: usize = 6;
/// Acknowledgements of the leader's data frames (WK) in flight at once, and new ones a tick.
const WK_IN_FLIGHT: usize = 3;
/// WKs waiting to go, past which the oldest is dropped.
const WK_WAITING: usize = 32;
/// Data frames the child may send ahead: each of the leader's gives one back. A Switch's host
/// runs a link frame only when one of the child's is waiting, so the child keeps pace with it.
const CREDITS: u32 = 2;
/// The leader's frame counters remembered, so a frame sent again is acknowledged once.
const STAMPS_KEPT: usize = 256;
/// The child's frames waiting for credit, past which an idle one, else the oldest, goes.
const OUTBOUND: usize = 64;
/// Our acknowledgement goes at most this often, in ticks.
const ACK_TICKS: u64 = 2;
/// Our own round-trip probe, in ticks, once the host has probed us.
const RTT_TICKS: u64 = 10;
/// The counter our data frames carry starts here.
const STAMP_BASE: u32 = 0x1000;

/// What the host's stream brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientEvent {
    /// The leader's game took us into its group as client `slot`.
    Accepted {
        slot: u8,
    },
    /// The leader's game would not take us, or let us go.
    Dropped,
    /// A frame the leader's game sent its group.
    Data(Vec<u8>),
    Note(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Phase {
    /// Waiting for the host's network status.
    Waiting,
    /// Our join request sent.
    Joining,
    /// The host's session update came.
    Joined,
    /// Its stream or probes too: the session is up.
    Up,
}

struct Pending {
    seq: u16,
    flags: u8,
    data: Vec<u8>,
    sent_ms: u64,
}

/// Who we are in the room: our address and radio, the host's, our Pia id and name.
pub struct Station {
    pub ip: [u8; 4],
    pub mac: [u8; 6],
    pub host_ip: [u8; 4],
    pub host_mac: [u8; 6],
    pub id: u16,
    pub name: Vec<u8>,
}

pub struct Client {
    keys: Keys,
    me: Station,
    host_id: u16,
    random: [u8; 4],
    phase: Phase,
    nonce: u64,
    packet_ids: [u16; 4],
    tick: u64,
    /// When a datagram from the host last came.
    heard_ms: Option<u64>,
    rtt_template: Option<[u8; 21]>,
    rtt_tick: u64,
    rtt_stamp: u64,
    // Our stream to the host.
    pending: Vec<Pending>,
    next_seq: u16,
    opened: bool,
    // The host's stream to us.
    receive_started: bool,
    receive_next: u16,
    held: Vec<(u16, Vec<u8>)>,
    gap_since: Option<u64>,
    ack_owed: bool,
    ack_tick: u64,
    // The adapter: our connect id, whether the game asked to connect, the slot we were given.
    connect_id: [u8; 2],
    connect_wanted: bool,
    connect_sent: bool,
    slot: Option<u8>,
    wk_waiting: VecDeque<(u32, u32)>,
    wk_seq: u32,
    wk_in_flight: Vec<u16>,
    stamps: VecDeque<u32>,
    credits: u32,
    outbound: VecDeque<Vec<u8>>,
    last_queued: Vec<u8>,
    idle: Option<Vec<u8>>,
    /// For the trace: the host's messages by protocol (net, session, RTT, stream) and its
    /// stream's frames by first letter.
    heard: [u32; 4],
    frames: String,
}

/// The stream's first frame: 'J', 0, its length, then the game's version and title. Not an
/// adapter frame: it has no 'W'.
fn opening() -> Vec<u8> {
    let mut title = vec![crate::ldn::GAME_VERSION as u8, 1, 0];
    title.extend_from_slice(TITLE);
    title.resize(42, 0);
    let mut f = vec![b'J', 0];
    f.extend_from_slice(&(title.len() as u16).to_le_bytes());
    f.extend_from_slice(&title);
    f
}

/// A child frame that says nothing: past its two header bytes, all zero.
fn is_idle(p: &[u8]) -> bool {
    p.iter().skip(2).all(|&b| b == 0)
}

impl Client {
    /// `random` fills the join request's random and connect id; `nonce` starts the datagrams'.
    pub fn new(keys: Keys, me: Station, random: [u8; 6], nonce: u64) -> Client {
        Client {
            keys,
            me,
            host_id: 0,
            random: random[..4].try_into().expect("4 bytes"),
            phase: Phase::Waiting,
            nonce: nonce | 1,
            packet_ids: [0; 4],
            tick: 0,
            heard_ms: None,
            rtt_template: None,
            rtt_tick: 0,
            rtt_stamp: 0x10000,
            pending: Vec::new(),
            next_seq: FIRST_SEQ,
            opened: false,
            receive_started: false,
            receive_next: 0,
            held: Vec::new(),
            gap_since: None,
            ack_owed: false,
            ack_tick: 0,
            connect_id: [random[4] | 1, random[5]],
            connect_wanted: false,
            connect_sent: false,
            slot: None,
            wk_waiting: VecDeque::new(),
            wk_seq: 0,
            wk_in_flight: Vec::new(),
            stamps: VecDeque::new(),
            credits: 0,
            outbound: VecDeque::new(),
            last_queued: Vec::new(),
            idle: None,
            heard: [0; 4],
            frames: String::new(),
        }
    }

    /// The session is up: the host took our join and its stream runs.
    pub fn is_up(&self) -> bool {
        self.phase == Phase::Up
    }

    /// When a datagram from the host last came.
    pub fn heard_ms(&self) -> Option<u64> {
        self.heard_ms
    }

    /// The slot the leader's game gave us, once it took us in.
    pub fn slot(&self) -> Option<u8> {
        self.slot
    }

    /// Our game asks its adapter to join the leader's group.
    pub fn connect(&mut self) {
        self.connect_wanted = true;
    }

    /// A frame our game sends its leader. An exact repeat of the last is the adapter sending it
    /// again and goes once; a frame that says nothing is also kept to send when nothing waits.
    pub fn send(&mut self, payload: &[u8]) {
        if is_idle(payload) {
            self.idle = Some(payload.to_vec());
        }
        if payload == self.last_queued.as_slice() {
            return;
        }
        if self.outbound.len() >= OUTBOUND {
            if is_idle(payload) {
                return;
            }
            let at = self.outbound.iter().position(|f| is_idle(f)).unwrap_or(0);
            self.outbound.remove(at);
        }
        self.outbound.push_back(payload.to_vec());
        self.last_queued = payload.to_vec();
    }

    fn next_nonce(&mut self) -> u64 {
        let n = self.nonce;
        self.nonce = self.nonce.wrapping_add(1).max(1);
        n
    }

    /// Before the session (acknowledgements of the host's requests, the join): no destination,
    /// flag 2, packet id 0, no footer.
    fn establishing(&mut self, src: u16, m: Message, compress: bool, out: &mut Out) {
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
            compress,
        };
        out.push((self.me.host_ip, pia::seal(&self.keys, &s, self.me.ip)));
    }

    /// In the session: the host's id in the footer, packet ids counted per destination's low
    /// two bits, bodies of 62 bytes on zipped.
    fn connected(&mut self, dst: u16, m: &[Message], out: &mut Out) {
        if m.is_empty() {
            return;
        }
        let body = pia::encode(m);
        let nonce = self.next_nonce();
        let counter = &mut self.packet_ids[usize::from(dst & 3)];
        *counter = if *counter == u16::MAX || *counter == 0 {
            1
        } else {
            *counter + 1
        };
        let seal = Seal {
            flags: 0,
            dst,
            src: self.me.id,
            id: *counter,
            nonce,
            body: &body,
            footer: &[self.host_id],
            compress: body.len() >= 62,
        };
        out.push((self.me.host_ip, pia::seal(&self.keys, &seal, self.me.ip)));
    }

    /// Acknowledges one of the host's requests (status, property, keep-alive): its type plus
    /// one and its sequence, from source 0, the form a host takes, and from our id too.
    fn net_ack(&mut self, p: &[u8], both: bool, out: &mut Out) {
        let reply = vec![1, p[1] + 1, 0, 0, p[4], p[5], p[6], p[7]];
        self.establishing(0, Message::new(pia::NET, reply.clone()), false, out);
        if both {
            let id = self.me.id;
            self.establishing(id, Message::new(pia::NET, reply), false, out);
        }
    }

    /// The join request: the protocols, the game's version, our random, constant id (radio and
    /// 00 00) and station id, the host's, our address, and our player record (its name last).
    fn join_request(&self) -> Vec<u8> {
        let mut p = vec![0, PROTOCOLS.len() as u8];
        for (protocol, version) in PROTOCOLS {
            p.extend_from_slice(&[protocol, version]);
        }
        p.extend_from_slice(&crate::ldn::GAME_VERSION.to_be_bytes());
        p.extend_from_slice(&self.random);
        p.extend_from_slice(&self.me.mac);
        p.extend_from_slice(&[0, 0]);
        p.extend_from_slice(&self.me.id.to_be_bytes());
        p.extend_from_slice(&[0; 34]);
        p.extend_from_slice(&self.me.host_mac);
        p.extend_from_slice(&[0, 0]);
        p.extend_from_slice(&self.host_id.to_be_bytes());
        p.extend_from_slice(&[1, 1, 0]);
        p.extend_from_slice(&self.me.ip);
        p.extend_from_slice(&pia::PORT.to_be_bytes());
        let mut record = [0u8; 19];
        record[7] = 1;
        p.extend_from_slice(&record);
        let name = &self.me.name[..self.me.name.len().min(32)];
        p.extend_from_slice(&[name.len() as u8, 1]);
        p.extend_from_slice(name);
        p
    }

    /// A datagram from `from`: what to send back, and what it brought.
    pub fn receive(&mut self, from: [u8; 4], d: &[u8], now: u64) -> (Out, Vec<ClientEvent>) {
        let (mut out, mut events) = (Out::new(), Vec::new());
        if from != self.me.host_ip {
            return (out, events);
        }
        match pia::open(&self.keys, d, from).and_then(|p| Ok((p.src, pia::messages(&p.body)?))) {
            Ok((src, messages)) => {
                self.heard_ms = Some(now);
                if self.host_id == 0 && src != 0 {
                    self.host_id = src;
                }
                for m in messages {
                    self.dispatch(&m, now, &mut out, &mut events);
                }
            }
            Err(e) => events.push(ClientEvent::Note(format!("a datagram from the host: {e}"))),
        }
        (out, events)
    }

    fn dispatch(&mut self, m: &Message, now: u64, out: &mut Out, events: &mut Vec<ClientEvent>) {
        let p = &m.payload;
        let kind = match m.protocol {
            pia::NET => 0,
            SESSION => 1,
            RTT => 2,
            _ => 3,
        };
        self.heard[kind] += 1;
        match m.protocol {
            pia::NET if p.len() >= 8 && p[0] == 1 => {
                let request = matches!(p[1], 0x11 | 0x50 | 0x80);
                if p[1] == 0x11 && self.phase == Phase::Waiting && p.len() >= 16 {
                    self.me.host_mac.copy_from_slice(&p[10..16]);
                    if self.host_id == 0 {
                        self.host_id = be16(&p[8..]);
                    }
                    if self.me.id == self.host_id {
                        self.me.id ^= 0x5a5a;
                    }
                    self.net_ack(p, false, out);
                    let join = self.join_request();
                    let id = self.me.id;
                    self.establishing(id, Message::new(SESSION, join), true, out);
                    self.phase = Phase::Joining;
                } else if request {
                    self.net_ack(p, true, out);
                }
            }
            SESSION if !p.is_empty() && self.phase >= Phase::Joining => {
                // Every session update is acknowledged, repeats too: our constant id, then its
                // counter and its sequence.
                if p[0] == 5 && p.len() >= 21 && p[3] == 1 && p[4] == 0 && self.host_id != 0 {
                    let mut ack = vec![6];
                    ack.extend_from_slice(&self.me.mac);
                    ack.extend_from_slice(&[0, 0, 0, 0]);
                    ack.extend_from_slice(&[p[1], p[2], p[19], p[20]]);
                    let host = self.host_id;
                    self.connected(host, &[Message::new(SESSION, ack)], out);
                }
                if self.phase == Phase::Joining {
                    self.phase = Phase::Joined;
                }
            }
            RTT | RELIABLE if self.phase >= Phase::Joined => {
                if self.phase == Phase::Joined {
                    self.phase = Phase::Up;
                    events.push(ClientEvent::Note(format!(
                        "in the session of host {:04x} as {:04x}",
                        self.host_id, self.me.id
                    )));
                }
                if m.protocol == RELIABLE {
                    self.on_reliable(p, now, events);
                } else if p.len() >= 21 && p[0] == 0 {
                    let mut t = [0u8; 21];
                    t.copy_from_slice(&p[..21]);
                    self.rtt_template = Some(t);
                    let mut answer = t.to_vec();
                    answer[0] = 1;
                    self.connected(1, &[Message::new(RTT, answer)], out);
                }
            }
            _ => {}
        }
    }

    fn on_reliable(&mut self, p: &[u8], now: u64, events: &mut Vec<ClientEvent>) {
        if p.len() < 8 || p[7] != 0 || be16(&p[1..]) as usize > p.len() - 8 {
            return;
        }
        let (len, seq, low) = (be16(&p[1..]) as usize, be16(&p[3..]), be16(&p[5..]));
        let inner = &p[8..8 + len];
        if p[0] & 1 == 0 {
            // An acknowledgement: everything before `next`, and a bitmap past it.
            if inner.len() >= 20 {
                let next = be16(&inner[2..]);
                self.pending.retain(|e| {
                    let bit = e.seq.wrapping_sub(next).wrapping_sub(1) as usize;
                    !(before(e.seq, next)
                        || (bit < 128 && inner[4 + bit / 8] & (1 << (bit % 8)) != 0))
                });
            }
            return;
        }
        self.ack_owed = true;
        if !self.receive_started {
            self.receive_started = true;
            self.receive_next = low;
        }
        let mut ready = Vec::new();
        if seq == self.receive_next {
            ready.push(inner.to_vec());
            self.receive_next = self.receive_next.wrapping_add(1);
            self.take_held(&mut ready);
        } else if before(self.receive_next, seq) && !self.held.iter().any(|(q, _)| *q == seq) {
            if self.held.len() >= HELD {
                self.gap_since = Some(now.saturating_sub(GAP_GIVE_UP_MS));
            }
            self.held.push((seq, inner.to_vec()));
        }
        if self.held.is_empty() {
            self.gap_since = None;
        } else if self.gap_since.is_none() {
            self.gap_since = Some(now);
        } else if self.gap_since.is_some_and(|t| now - t >= GAP_GIVE_UP_MS) {
            // past the gap to the oldest frame held, and on from there
            let next = self.receive_next;
            self.held.sort_by_key(|(q, _)| q.wrapping_sub(next));
            self.receive_next = self.held[0].0;
            self.take_held(&mut ready);
            self.gap_since = (!self.held.is_empty()).then_some(now);
        }
        for f in ready {
            self.on_frame(&f, events);
        }
    }

    fn take_held(&mut self, ready: &mut Vec<Vec<u8>>) {
        while let Some(k) = self.held.iter().position(|(q, _)| *q == self.receive_next) {
            ready.push(self.held.remove(k).1);
            self.receive_next = self.receive_next.wrapping_add(1);
        }
    }

    /// An adapter frame from the host, in order. WA and WD go to every station in the room:
    /// the connect id says whose they are.
    fn on_frame(&mut self, f: &[u8], events: &mut Vec<ClientEvent>) {
        if self.frames.len() < 24 {
            let c = f.get(1).filter(|_| f[0] == b'W').copied().unwrap_or(b'?');
            self.frames.push(c as char);
        }
        if f.len() < 4 || f[0] != b'W' || u16::from_le_bytes([f[2], f[3]]) as usize + 4 != f.len() {
            return;
        }
        match f[1] {
            b'A' if f.len() >= 10 && f[6..8] == self.connect_id => {
                let slot = f[8] & 3;
                self.slot = Some(slot);
                events.push(ClientEvent::Accepted { slot });
            }
            b'D' if f.len() >= 6 && f[4..6] == self.connect_id => {
                self.slot = None;
                self.connect_sent = false;
                self.connect_wanted = false;
                events.push(ClientEvent::Dropped);
            }
            b'T' if f.len() >= 12 => {
                let stamp = le32(&f[4..]);
                if !self.stamps.contains(&stamp) {
                    if self.stamps.len() >= STAMPS_KEPT {
                        self.stamps.pop_front();
                    }
                    self.stamps.push_back(stamp);
                    if self.wk_waiting.len() >= WK_WAITING {
                        self.wk_waiting.pop_front();
                    }
                    self.wk_seq = self.wk_seq.wrapping_add(1);
                    self.wk_waiting.push_back((self.wk_seq, stamp));
                }
                self.credits = (self.credits + 1).min(CREDITS);
                let n = ((f[8] & 0x7f) as usize).min(f.len() - 12).min(92);
                if n > 0 {
                    events.push(ClientEvent::Data(f[12..12 + n].to_vec()));
                }
            }
            _ => {}
        }
    }

    /// One of our frames into the stream: kept until the host acknowledges it.
    fn queue(&mut self, frame: Vec<u8>, now: u64) -> Message {
        let flags = if self.opened { 7 } else { 15 };
        self.opened = true;
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        let low = self.pending.first().map_or(seq, |e| e.seq);
        let w = wrap(flags, seq, low, &frame);
        self.pending.push(Pending {
            seq,
            flags,
            data: frame,
            sent_ms: now,
        });
        Message::new(RELIABLE, w)
    }

    /// A data frame of the child's: our counter, the length in our slot's bits of the send
    /// header (byte 9 for the first client, and byte 8 too for a later one), the data from 12.
    fn wt(&self, data: &[u8]) -> Vec<u8> {
        let padded = (data.len() + 3) & !3;
        let mut rest = vec![0u8; 8 + padded];
        let stamp = STAMP_BASE.wrapping_add(self.tick as u32);
        rest[0..4].copy_from_slice(&stamp.to_le_bytes());
        match self.slot.unwrap_or(0) {
            0 => rest[5] = data.len() as u8,
            slot => {
                let header = (data.len() as u32) << (8 + 5 * slot as u32);
                rest[4..8].copy_from_slice(&header.to_le_bytes());
                rest[4] = data.len() as u8;
            }
        }
        rest[8..8 + data.len()].copy_from_slice(data);
        w_frame(b'T', &rest)
    }

    /// One clock tick, once a GBA frame: our probe, resends, the opening frame, the connect,
    /// the leader's frames acknowledged, a frame of the child's within credit, our
    /// acknowledgement.
    pub fn tick(&mut self, now: u64) -> Out {
        self.tick += 1;
        let mut out = Out::new();
        if self.phase != Phase::Up {
            return out;
        }
        if let Some(t) = self.rtt_template {
            if self.tick - self.rtt_tick >= RTT_TICKS {
                self.rtt_tick = self.tick;
                self.rtt_stamp += 1;
                let mut probe = t.to_vec();
                probe[0] = 0;
                probe[8..16].copy_from_slice(&self.rtt_stamp.to_le_bytes());
                self.connected(1, &[Message::new(RTT, probe)], &mut out);
            }
        }
        let mut m = Vec::new();
        if !self.opened {
            let j = self.queue(opening(), now);
            let host = self.host_id;
            self.connected(host, &[j], &mut out);
            return out;
        }
        let low = self.pending.first().map_or(self.next_seq, |e| e.seq);
        let resends = if self.slot.is_some() { 1 } else { 2 };
        for e in self
            .pending
            .iter_mut()
            .filter(|e| now.saturating_sub(e.sent_ms) >= RESEND_MS)
            .take(resends)
        {
            e.sent_ms = now;
            m.push(Message::new(RELIABLE, wrap(e.flags, e.seq, low, &e.data)));
        }
        if self.connect_wanted && !self.connect_sent {
            let id = self.connect_id;
            m.push(self.queue(w_frame(b'C', &id), now));
            self.connect_sent = true;
        }
        if self.connect_sent {
            let pending: Vec<u16> = self.pending.iter().map(|e| e.seq).collect();
            self.wk_in_flight.retain(|s| pending.contains(s));
            let mut middle = 0u32;
            while self.pending.len() < IN_FLIGHT && self.wk_in_flight.len() < WK_IN_FLIGHT {
                let Some((seq, stamp)) = self.wk_waiting.pop_front() else {
                    break;
                };
                middle += 1;
                let mut rest = seq.to_le_bytes().to_vec();
                rest.extend_from_slice(&middle.to_le_bytes());
                rest.extend_from_slice(&stamp.to_le_bytes());
                let wk = self.queue(w_frame(b'K', &rest), now);
                self.wk_in_flight.push(self.next_seq.wrapping_sub(1));
                m.push(wk);
            }
        }
        if self.slot.is_some() && self.pending.len() < IN_FLIGHT && self.credits > 0 {
            if let Some(f) = self.outbound.pop_front().or_else(|| self.idle.clone()) {
                let wt = self.wt(&f);
                m.push(self.queue(wt, now));
                self.credits -= 1;
            }
        }
        if self.tick - self.ack_tick >= ACK_TICKS && (self.ack_owed || !self.held.is_empty()) {
            self.ack_owed = false;
            self.ack_tick = self.tick;
            let mut a = vec![0u8; 20];
            a[1] = 1;
            a[2..4].copy_from_slice(&self.receive_next.to_be_bytes());
            for (q, _) in &self.held {
                let bit = q.wrapping_sub(self.receive_next).wrapping_sub(1) as usize;
                if bit < 128 {
                    a[4 + bit / 8] |= 1 << (bit % 8);
                }
            }
            let low = self.pending.first().map_or(self.next_seq, |e| e.seq);
            m.push(Message {
                flags: 0x40,
                protocol: RELIABLE,
                payload: wrap(0, FIRST_SEQ, low, &a),
            });
        }
        let host = self.host_id;
        for chunk in m.chunks(9) {
            self.connected(host, chunk, &mut out);
        }
        out
    }

    /// Our stream, for the room's trace: the slot, frames unacknowledged and waiting, credits,
    /// the host's next frame we expect and its frames held out of order.
    pub fn trace(&mut self) -> String {
        let heard = std::mem::take(&mut self.heard);
        let frames = std::mem::take(&mut self.frames);
        format!(
            "{:04x} {:?} heard {heard:?} frames [{frames}] opened {} connect {} slot {:?} \
             unacked {} waiting {} credits {} wk {} recv {:04x} held {}",
            self.me.id,
            self.phase,
            self.opened,
            self.connect_sent,
            self.slot,
            self.pending.len(),
            self.outbound.len(),
            self.credits,
            self.wk_waiting.len(),
            self.receive_next,
            self.held.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Event, Host};

    const HOST_IP: [u8; 4] = [169, 254, 9, 1];
    const OUR_IP: [u8; 4] = [169, 254, 9, 2];
    const HOST_MAC: [u8; 6] = [1, 2, 3, 4, 5, 6];
    const OUR_MAC: [u8; 6] = [9; 6];

    fn pair() -> (Host, Client) {
        let keys = Keys::for_ssid(&[3; 16]);
        let mut host = Host::new(keys.clone(), HOST_IP, HOST_MAC, 0x1234, b"RED", 99);
        host.add_station(OUR_IP, OUR_MAC, 0, [7; 4]);
        let me = Station {
            ip: OUR_IP,
            mac: OUR_MAC,
            host_ip: HOST_IP,
            host_mac: [0; 6],
            id: 0xbfd4,
            name: b"Proto-Zero".to_vec(),
        };
        (host, Client::new(keys, me, [1, 2, 3, 4, 5, 6], 5))
    }

    /// Runs both sides for `ticks` GBA frames from `t`: every datagram delivered, and what
    /// each side's stream brought.
    fn run(
        host: &mut Host,
        client: &mut Client,
        t: &mut u64,
        ticks: u64,
    ) -> (Vec<Event>, Vec<ClientEvent>) {
        let (mut he, mut ce) = (Vec::new(), Vec::new());
        for _ in 0..ticks {
            *t += 17;
            let mut to_client = host.tick(*t);
            let mut to_host = client.tick(*t);
            while !to_client.is_empty() || !to_host.is_empty() {
                for (_, d) in std::mem::take(&mut to_client) {
                    let (back, events) = client.receive(HOST_IP, &d, *t);
                    to_host.extend(back);
                    ce.extend(events);
                }
                for (_, d) in std::mem::take(&mut to_host) {
                    let (back, events) = host.receive(OUR_IP, &d, *t);
                    to_client.extend(back);
                    he.extend(events);
                }
            }
        }
        (he, ce)
    }

    /// Against our own host: the client answers the status, joins, opens its stream, asks to
    /// connect, and once taken in its frames and the leader's pass each way.
    #[test]
    fn a_client_joins_our_host_and_trades_frames_with_it() {
        let (mut host, mut client) = pair();
        let mut t = 0;
        let (he, ce) = run(&mut host, &mut client, &mut t, 60);
        assert!(he.contains(&Event::Note("station bfd4 joined the session".into())));
        assert!(client.is_up(), "{ce:?}");
        assert_eq!(host.station_id(OUR_IP), Some(0xbfd4));

        client.connect();
        let (he, _) = run(&mut host, &mut client, &mut t, 10);
        assert!(he.contains(&Event::Connect { station: 0xbfd4 }), "{he:?}");

        host.accept(0xbfd4, 0, 0x77, t);
        host.parent_frame(&[0x11, 0x22, 0x33]);
        let (_, ce) = run(&mut host, &mut client, &mut t, 10);
        assert!(ce.contains(&ClientEvent::Accepted { slot: 0 }), "{ce:?}");
        assert!(
            ce.contains(&ClientEvent::Data(vec![0x11, 0x22, 0x33])),
            "{ce:?}"
        );

        client.send(&[0x10, 0x20, 0x30]);
        let (he, _) = run(&mut host, &mut client, &mut t, 10);
        assert!(
            he.contains(&Event::Data {
                station: 0xbfd4,
                payload: vec![0x10, 0x20, 0x30]
            }),
            "{he:?}"
        );
    }

    /// The child sends only as fast as the leader does: no frame without one of the leader's
    /// to answer, and each of the leader's is acknowledged once with a WK.
    #[test]
    fn the_child_keeps_to_the_leaders_pace_and_acknowledges_its_frames() {
        let (mut host, mut client) = pair();
        let mut t = 0;
        run(&mut host, &mut client, &mut t, 60);
        client.connect();
        run(&mut host, &mut client, &mut t, 10);
        host.accept(0xbfd4, 0, 0x77, t);
        run(&mut host, &mut client, &mut t, 5);
        // with the leader quiet but for its idle frames, the child's queue drains slowly
        for n in 0..20u8 {
            client.send(&[0x10, n + 1]);
        }
        client.credits = 0;
        let before = client.outbound.len();
        assert!(client.tick(t + 17).iter().all(|_| true));
        assert_eq!(client.outbound.len(), before, "no credit, no frame");

        let wt = |stamp: u32| {
            let mut rest = vec![0u8; 12];
            rest[0..4].copy_from_slice(&stamp.to_le_bytes());
            rest[4] = 3;
            rest[8..11].copy_from_slice(&[1, 2, 3]);
            w_frame(b'T', &rest)
        };
        let mut events = Vec::new();
        client.on_frame(&wt(500), &mut events);
        client.on_frame(&wt(500), &mut events);
        client.on_frame(&wt(501), &mut events);
        assert_eq!(client.credits, CREDITS, "credit, up to its cap");
        assert_eq!(
            client.wk_waiting.iter().map(|w| w.1).collect::<Vec<_>>(),
            vec![500, 501],
            "a frame sent again is acknowledged once"
        );
        assert_eq!(events.len(), 3, "each one's data still goes to the game");
    }

    /// The host's WA and WD name a station by its connect id: another station's are ignored.
    #[test]
    fn an_accept_for_another_station_is_ignored() {
        let (_, mut client) = pair();
        let mut events = Vec::new();
        client.on_frame(&w_frame(b'A', &[0x77, 0, 0xee, 0xee, 1, 0]), &mut events);
        assert!(events.is_empty());
        let id = client.connect_id;
        client.on_frame(&w_frame(b'A', &[0x77, 0, id[0], id[1], 1, 0]), &mut events);
        assert_eq!(events, vec![ClientEvent::Accepted { slot: 1 }]);
        client.on_frame(&w_frame(b'D', &id), &mut events);
        assert_eq!(events.last(), Some(&ClientEvent::Dropped));
        assert_eq!(client.slot(), None);
    }

    /// A child frame sent again is the adapter's resend and goes once; a frame that says
    /// nothing is what goes when the queue is empty.
    #[test]
    fn the_childs_repeats_go_once_and_its_idle_frame_fills_in() {
        let (_, mut client) = pair();
        client.send(&[0x10, 0x00, 0x00]);
        client.send(&[0x10, 0x00, 0x00]);
        client.send(&[0x10, 0x00, 0x05]);
        assert_eq!(client.outbound.len(), 2);
        assert_eq!(client.idle, Some(vec![0x10, 0, 0]));
    }

    /// The stream opens with 'J', 0 and its length, 42: the game's version and title after.
    #[test]
    fn the_stream_opens_with_the_games_title() {
        let f = opening();
        assert_eq!(f.len(), 46);
        assert_eq!(f[..7], [0x4a, 0x00, 0x2a, 0x00, 0x58, 0x01, 0x00]);
        assert_eq!(&f[7..18], b"LeafGreen_e");
        assert!(f[18..].iter().all(|&b| b == 0));
    }

    /// A later client's data frame carries its length in its slot's bits and in byte 8.
    #[test]
    fn a_data_frame_puts_the_length_where_the_slot_says() {
        let (_, mut client) = pair();
        client.slot = Some(0);
        let f = client.wt(&[1, 2, 3]);
        assert_eq!((f[8], f[9]), (0, 3));
        client.slot = Some(1);
        let f = client.wt(&[1, 2, 3]);
        assert_eq!(le32(&f[8..]) >> 13 & 0x1f, 3);
        assert_eq!(f[8], 3);
        assert_eq!(f.len(), 4 + 8 + 4);
    }
}
