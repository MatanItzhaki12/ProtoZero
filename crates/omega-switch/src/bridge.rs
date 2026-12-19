//! The Switch as a client of the handheld's group, in the packets gpSP's wireless adapter
//! trades with another handheld ("RFU1": big-endian words, a type and a header word): the
//! game's group broadcast becomes the room's record, a Switch's connect request becomes the
//! adapter's, and their data frames pass each way.

use std::collections::VecDeque;

use crate::client::{Client as PiaClient, ClientEvent};
use crate::session::{Event, Host};
use crate::shim::{self, Lead};

pub(crate) const MAGIC: [u8; 4] = *b"RFU1";
const BROADCAST: u32 = 0;
const CONNECT_REQ: u32 = 1;
const CONNECT_ACK: u32 = 2;
const CONNECT_NACK: u32 = 3;
const DISCONNECT: u32 = 4;
pub(crate) const HOST_SEND: u32 = 5;
pub(crate) const CLIENT_SEND: u32 = 6;
const CLIENT_ACK: u32 = 7;
/// gpSP drops a client it has not heard from in 4 s.
const CLIENT_ACK_MS: u64 = 500;
/// gpSP's adapter holds four frames from each client and drops any more, so a client's frames
/// go to the game one per frame of the leader's, or one per two GBA frames when it sends none:
/// a run that reached us together would otherwise lose the child's commands past the fourth.
const GIVE_MS: u64 = 34;
/// A client's frames waiting for the game, past which the oldest goes.
const PENDING: usize = 32;
/// Each group the leader's game starts gets the next adapter id, this many on from the last.
const GROUP_ID_STEP: u16 = 3;

/// A wireless-adapter packet's kind, for the room's trace: `None` for anything else.
pub fn kind_of(p: &[u8]) -> Option<usize> {
    (p.len() >= 12 && p[..4] == MAGIC).then(|| (be32(&p[4..]) as usize).min(KINDS - 1))
}

/// The kinds a trace counts, the last for any unknown one.
pub const KINDS: usize = 9;

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn packet(kind: u32, header: u32, data: &[u8], size: usize) -> Vec<u8> {
    let mut p = vec![0u8; size.max(12 + data.len())];
    p[0..4].copy_from_slice(&MAGIC);
    p[4..8].copy_from_slice(&kind.to_be_bytes());
    p[8..12].copy_from_slice(&header.to_be_bytes());
    p[12..12 + data.len()].copy_from_slice(data);
    p
}

struct Client {
    station: u16,
    devid: u16,
    slot: u8,
    next_ack_ms: u64,
    /// Its frames not yet given to the game, and when one last was.
    pending: VecDeque<Vec<u8>>,
    given_ms: u64,
}

#[derive(Default)]
pub struct Bridge {
    /// The game's group broadcast (24 bytes) and its adapter's device id.
    beacon: Option<([u8; 24], u16)>,
    beacon_changed: bool,
    /// A station whose connect request went to the game, not yet answered.
    connecting: Option<u16>,
    /// The adapter id the stations in the running group were given, and how many groups the
    /// leader's game has started since its device id last changed.
    group_id: u16,
    groups: u16,
    asked: Vec<u16>,
    clients: Vec<Client>,
    to_core: VecDeque<Vec<u8>>,
    /// What a trade with a Switch needs while the game leads two players.
    lead: Lead,
}

impl Bridge {
    pub fn new() -> Bridge {
        Bridge::default()
    }

    /// The game's broadcast, once it leads a group.
    pub fn beacon(&self) -> Option<&[u8; 24]> {
        self.beacon.as_ref().map(|(b, _)| b)
    }

    /// The leader's adapter's device id, from its broadcast: the room's record names it.
    pub fn leader_id(&self) -> Option<u16> {
        self.beacon.map(|(_, id)| id)
    }

    /// The broadcast changed since this was last asked.
    pub fn take_beacon_changed(&mut self) -> bool {
        std::mem::take(&mut self.beacon_changed)
    }

    /// What the trade help did, for the log.
    pub fn take_notes(&mut self) -> Vec<String> {
        self.lead.take_notes()
    }

    /// The game leads two players, not a group of more.
    fn two_players(&self) -> bool {
        self.beacon
            .is_some_and(|(b, _)| !shim::group_activity(b[12]))
    }

    /// A Switch is in the game's group.
    pub fn has_client(&self) -> bool {
        !self.clients.is_empty()
    }

    /// A packet the core sent to its peers.
    pub fn from_core(&mut self, p: &[u8], host: Option<&mut Host>, now: u64) {
        if p.len() < 12 || p[..4] != MAGIC {
            return;
        }
        let (kind, header) = (be32(&p[4..]), be32(&p[8..]));
        if kind == BROADCAST && p.len() >= 36 {
            let mut b = [0u8; 24];
            for i in 0..6 {
                b[4 * i..4 * i + 4].copy_from_slice(&be32(&p[12 + 4 * i..]).to_le_bytes());
            }
            let beacon = (b, header as u16);
            if self.beacon.map(|(_, id)| id) != Some(beacon.1) {
                self.groups = 0;
            }
            if self.beacon != Some(beacon) {
                self.beacon = Some(beacon);
                self.beacon_changed = true;
            }
            return;
        }
        let Some(host) = host else { return };
        let (devid, slot) = (header as u16, ((header >> 16) & 3) as u8);
        match kind {
            CONNECT_ACK | CONNECT_NACK => {
                let Some(station) = self.connecting.take() else {
                    return;
                };
                if kind == CONNECT_NACK {
                    host.refuse(station);
                    return;
                }
                self.clients.retain(|c| c.station != station);
                // A Switch takes the accept only under the id its game saw the leader's
                // adapter broadcast with: the leader's device id for the first group, each
                // later group's three on.
                if self.clients.is_empty() {
                    // a new session: nothing of an earlier one's exchange carries into it
                    self.lead = Lead::new();
                    let leader = self.beacon.map_or(0, |(_, id)| id);
                    self.group_id = leader.wrapping_add(GROUP_ID_STEP * self.groups);
                    self.groups += 1;
                }
                self.clients.push(Client {
                    station,
                    devid,
                    slot,
                    next_ack_ms: now + CLIENT_ACK_MS,
                    pending: VecDeque::new(),
                    given_ms: now,
                });
                host.accept(station, slot, self.group_id, now);
            }
            HOST_SEND => {
                let n = ((header & 0x7f) as usize).min(92).min(p.len() - 12);
                let mut frame = p[12..12 + n].to_vec();
                if self.two_players() {
                    self.lead.parent(&mut frame, now);
                }
                host.parent_frame(&frame);
                for c in &mut self.clients {
                    if let Some(f) = c.pending.pop_front() {
                        c.given_ms = now;
                        self.to_core.push_back(f);
                    }
                }
            }
            DISCONNECT => {
                if let Some(at) = self
                    .clients
                    .iter()
                    .position(|c| c.devid == devid && c.slot == slot)
                {
                    host.refuse(self.clients.remove(at).station);
                }
            }
            _ => {}
        }
    }

    /// What a station's stream brought.
    pub fn from_session(&mut self, events: Vec<Event>, mut host: Option<&mut Host>, now: u64) {
        let two = self.two_players();
        for e in events {
            match e {
                Event::Connect { station } => {
                    if let Some(c) = self.clients.iter().find(|c| c.station == station) {
                        // Asked again after it was taken: the answer went astray.
                        let header = c.devid as u32 | (c.slot as u32) << 16;
                        self.to_core.push_back(packet(CLIENT_ACK, header, &[], 16));
                    } else if !self.asked.contains(&station) {
                        self.asked.push(station);
                    }
                }
                Event::Data {
                    station,
                    mut payload,
                } => {
                    let Some(c) = self.clients.iter_mut().find(|c| c.station == station) else {
                        continue;
                    };
                    if two {
                        if let Some(answer) = self.lead.child(&mut payload, now) {
                            if let Some(h) = host.as_deref_mut() {
                                h.parent_frame(&answer);
                            }
                        }
                    }
                    let n = payload.len().min(16);
                    let header = c.devid as u32 | (c.slot as u32) << 16 | (n as u32) << 24;
                    if c.pending.len() >= PENDING {
                        c.pending.pop_front();
                    }
                    c.pending
                        .push_back(packet(CLIENT_SEND, header, &payload[..n], 104));
                }
                Event::Note(_) => {}
            }
        }
    }

    /// A station left the room.
    pub fn station_left(&mut self, station: u16) {
        self.asked.retain(|&s| s != station);
        if self.connecting == Some(station) {
            self.connecting = None;
        }
        if let Some(at) = self.clients.iter().position(|c| c.station == station) {
            let c = self.clients.remove(at);
            let header = c.devid as u32 | (c.slot as u32) << 16;
            self.to_core.push_back(packet(DISCONNECT, header, &[], 16));
        }
    }

    /// Timers: the next connect request to the game, each client's keep-alive, and the trade
    /// help's frames for the Switch, put to it only while its queue is nearly empty.
    pub fn tick(&mut self, now: u64, host: Option<&mut Host>) {
        if let Some(h) = host {
            if self.two_players() {
                if let Some(c) = self.clients.first() {
                    if h.waiting(c.station) < 2 {
                        if let Some(f) = self.lead.inject(now) {
                            h.parent_frame(&f);
                        }
                    }
                }
            }
        }
        if self.connecting.is_none() && !self.asked.is_empty() {
            if let Some((_, devid)) = self.beacon {
                let station = self.asked.remove(0);
                self.connecting = Some(station);
                self.to_core
                    .push_back(packet(CONNECT_REQ, devid as u32, &[], 16));
            }
        }
        for c in &mut self.clients {
            if now.saturating_sub(c.given_ms) >= GIVE_MS {
                if let Some(f) = c.pending.pop_front() {
                    c.given_ms = now;
                    self.to_core.push_back(f);
                }
            }
            if now >= c.next_ack_ms {
                c.next_ack_ms = now + CLIENT_ACK_MS;
                let header = c.devid as u32 | (c.slot as u32) << 16;
                self.to_core.push_back(packet(CLIENT_ACK, header, &[], 16));
            }
        }
    }

    pub fn to_core(&mut self) -> Option<Vec<u8>> {
        self.to_core.pop_front()
    }
}

/// How often a Switch's room is broadcast to the game: gpSP forgets a group it has not heard
/// from in 255 frames.
const FOLLOW_BROADCAST_MS: u64 = 1000;

/// What the game did that the room it follows must hear of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowStep {
    /// Nothing more.
    None,
    /// The game broadcasts: it leads a group of its own, and the room is left for that.
    Leads,
}

/// The handheld's game as the child of a Switch's group: the Switch's room shown to the game as
/// a group to join, its connect request put to the Switch, and their data frames passed each
/// way.
pub struct Follow {
    beacon: [u8; 24],
    /// The group's adapter id as the game sees it, and the one the game is given on joining.
    devid: u16,
    child_devid: u16,
    asked: bool,
    slot: Option<u8>,
    next_broadcast_ms: u64,
    to_core: VecDeque<Vec<u8>>,
    /// The trade's rounds between the Switch leading and the game, except in a group
    /// activity; and the time of the last tick.
    shim: Option<shim::Follow>,
    now: u64,
    last_sent: Vec<u8>,
}

impl Follow {
    pub fn new(beacon: [u8; 24], devid: u16, child_devid: u16) -> Follow {
        Follow {
            beacon,
            devid: devid.max(1),
            child_devid: child_devid.max(1),
            asked: false,
            slot: None,
            next_broadcast_ms: 0,
            to_core: VecDeque::new(),
            shim: (!shim::group_activity(beacon[12])).then(shim::Follow::new),
            now: 0,
            last_sent: Vec::new(),
        }
    }

    /// The room's record changed.
    pub fn set_beacon(&mut self, beacon: [u8; 24]) {
        self.beacon = beacon;
    }

    /// The game is in the Switch's group.
    pub fn joined(&self) -> bool {
        self.slot.is_some()
    }

    fn accept(&mut self, slot: u8) {
        self.slot = Some(slot);
        let header = self.child_devid as u32 | (slot as u32) << 16;
        self.to_core.push_back(packet(CONNECT_ACK, header, &[], 16));
    }

    /// A packet the core sent its peers.
    pub fn from_core(&mut self, p: &[u8], client: &mut PiaClient) -> FollowStep {
        if p.len() < 12 || p[..4] != MAGIC {
            return FollowStep::None;
        }
        let (kind, header) = (be32(&p[4..]), be32(&p[8..]));
        match kind {
            BROADCAST => return FollowStep::Leads,
            CONNECT_REQ if header as u16 == self.devid => {
                self.asked = true;
                client.connect();
                match (self.slot, client.slot()) {
                    // asked again after it was taken: the answer went astray
                    (Some(slot), _) => {
                        let header = self.child_devid as u32 | (slot as u32) << 16;
                        self.to_core.push_back(packet(CONNECT_ACK, header, &[], 16));
                    }
                    (None, Some(slot)) => self.accept(slot),
                    (None, None) => {}
                }
            }
            CLIENT_SEND if self.slot.is_some() => {
                let n = ((header >> 24) as usize).min(16).min(p.len() - 12);
                let mut frame = p[12..12 + n].to_vec();
                // an exact repeat is the adapter sending it again: it goes once, untouched
                if frame != self.last_sent {
                    self.last_sent.clone_from(&frame);
                    if let Some(s) = self.shim.as_mut() {
                        s.to_switch(&mut frame, self.now);
                    }
                    client.send(&frame);
                }
            }
            DISCONNECT => {
                self.slot = None;
                self.asked = false;
            }
            _ => {}
        }
        FollowStep::None
    }

    /// What the Switch's stream brought.
    pub fn from_client(&mut self, events: Vec<ClientEvent>) {
        for e in events {
            match e {
                ClientEvent::Accepted { slot } if self.asked && self.slot.is_none() => {
                    self.accept(slot);
                }
                ClientEvent::Data(mut d) if self.slot.is_some() => {
                    if let (Some(s), Some(slot)) = (self.shim.as_mut(), self.slot) {
                        s.to_game(&mut d, usize::from(slot) + 1, self.now);
                    }
                    let n = d.len().min(92);
                    self.to_core
                        .push_back(packet(HOST_SEND, n as u32, &d[..n], 104));
                }
                ClientEvent::Dropped => self.leave(),
                _ => {}
            }
        }
    }

    /// The Switch let the game go, or its room is gone: the game hears of it.
    pub fn leave(&mut self) {
        if let Some(slot) = self.slot.take() {
            let header = self.child_devid as u32 | (slot as u32) << 16;
            self.to_core.push_back(packet(DISCONNECT, header, &[], 16));
        } else if self.asked {
            self.to_core.push_back(packet(CONNECT_NACK, 0, &[], 16));
        }
        self.asked = false;
    }

    /// What the trade's rounds did, for the log.
    pub fn take_notes(&mut self) -> Vec<String> {
        self.shim
            .as_mut()
            .map(shim::Follow::take_notes)
            .unwrap_or_default()
    }

    /// The room's broadcast, again before the game forgets it, and a round the Switch waits
    /// for that the game never sends.
    pub fn tick(&mut self, now: u64, client: &mut PiaClient) {
        self.now = now;
        if self.slot.is_some() {
            if let Some(f) = self.shim.as_mut().and_then(|s| s.extra_round(now)) {
                client.send(&f);
            }
        }
        if now >= self.next_broadcast_ms {
            self.next_broadcast_ms = now + FOLLOW_BROADCAST_MS;
            let mut data = [0u8; 24];
            for i in 0..6 {
                let w = u32::from_le_bytes(self.beacon[4 * i..4 * i + 4].try_into().expect("4"));
                data[4 * i..4 * i + 4].copy_from_slice(&w.to_be_bytes());
            }
            self.to_core
                .push_back(packet(BROADCAST, self.devid as u32, &data, 36));
        }
    }

    pub fn to_core(&mut self) -> Option<Vec<u8>> {
        self.to_core.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pia::Keys;

    fn broadcast(devid: u16, words: [u32; 6]) -> Vec<u8> {
        let mut data = Vec::new();
        for w in words {
            data.extend_from_slice(&w.to_be_bytes());
        }
        packet(BROADCAST, devid as u32, &data, 36)
    }

    #[test]
    fn a_trace_counts_adapter_packets_by_kind() {
        assert_eq!(kind_of(&packet(HOST_SEND, 0, &[], 16)), Some(5));
        assert_eq!(kind_of(&packet(99, 0, &[], 16)), Some(KINDS - 1));
        assert_eq!(kind_of(b"RFU1"), None, "too short");
        assert_eq!(kind_of(&[0; 16]), None, "not the adapter's");
    }

    #[test]
    fn the_games_broadcast_is_read_in_its_own_byte_order() {
        let mut b = Bridge::new();
        b.from_core(&broadcast(0x77, [0x0403_0201, 0, 0, 0, 0, 0]), None, 0);
        assert_eq!(&b.beacon().unwrap()[..4], &[1, 2, 3, 4]);
        assert!(b.take_beacon_changed());
        b.from_core(&broadcast(0x77, [0x0403_0201, 0, 0, 0, 0, 0]), None, 0);
        assert!(!b.take_beacon_changed(), "the same broadcast again");
    }

    #[test]
    fn a_switch_asking_to_connect_is_put_to_the_game_and_its_data_passed_on() {
        let mut host = Host::new(
            Keys::for_ssid(&[1; 16]),
            [169, 254, 1, 1],
            [1; 6],
            9,
            b"RED",
            1,
        );
        let mut b = Bridge::new();
        b.from_core(&broadcast(0x77, [0; 6]), None, 0);
        b.from_session(vec![Event::Connect { station: 0xbfd4 }], None, 0);
        b.tick(0, None);
        let req = b.to_core().unwrap();
        assert_eq!((be32(&req[4..]), be32(&req[8..])), (CONNECT_REQ, 0x77));

        b.from_core(
            &packet(CONNECT_ACK, 0x0001_1234, &[], 16),
            Some(&mut host),
            10,
        );
        assert!(b.has_client());
        b.from_session(
            vec![Event::Data {
                station: 0xbfd4,
                payload: vec![5, 6],
            }],
            None,
            10,
        );
        assert!(b.to_core().is_none(), "held for the game's next frame");
        b.tick(10 + GIVE_MS, None);
        let send = b.to_core().unwrap();
        assert_eq!(
            (send.len(), be32(&send[4..]), be32(&send[8..])),
            (104, CLIENT_SEND, 0x0201_1234)
        );
        assert_eq!(&send[12..14], &[5, 6]);

        b.tick(10 + CLIENT_ACK_MS, None);
        assert_eq!(
            be32(&b.to_core().unwrap()[4..]),
            CLIENT_ACK,
            "kept alive for gpSP"
        );
        b.station_left(0xbfd4);
        assert_eq!(be32(&b.to_core().unwrap()[4..]), DISCONNECT);
        assert!(!b.has_client());
    }

    /// The Switch is accepted under the leader's own device id, each later group's three on.
    #[test]
    fn a_group_is_accepted_under_the_leaders_device_id() {
        let mut host = Host::new(
            Keys::for_ssid(&[1; 16]),
            [169, 254, 1, 1],
            [1; 6],
            9,
            b"RED",
            1,
        );
        let mut b = Bridge::new();
        b.from_core(&broadcast(0x77, [0; 6]), None, 0);
        let mut group = |b: &mut Bridge| {
            b.from_session(vec![Event::Connect { station: 0xbfd4 }], None, 0);
            b.tick(0, None);
            b.to_core();
            b.from_core(
                &packet(CONNECT_ACK, 0x0001_1234, &[], 16),
                Some(&mut host),
                10,
            );
            let id = b.group_id;
            b.station_left(0xbfd4);
            while b.to_core().is_some() {}
            id
        };
        assert_eq!(group(&mut b), 0x77, "the leader's device id");
        assert_eq!(group(&mut b), 0x7a, "the next group's three on");
        b.from_core(&broadcast(0x90, [0; 6]), None, 0);
        assert_eq!(group(&mut b), 0x90, "a new device id starts over");
    }

    /// A run of the child's frames reaching us together goes to the game one per frame of the
    /// leader's, never more than gpSP's four at once, and none is lost.
    #[test]
    fn a_childs_frames_go_to_the_game_one_per_leader_frame() {
        let mut host = Host::new(
            Keys::for_ssid(&[1; 16]),
            [169, 254, 1, 1],
            [1; 6],
            9,
            b"RED",
            1,
        );
        let mut b = Bridge::new();
        b.from_core(&broadcast(0x77, [0; 6]), None, 0);
        b.from_session(vec![Event::Connect { station: 0xbfd4 }], None, 0);
        b.tick(0, None);
        b.to_core();
        b.from_core(
            &packet(CONNECT_ACK, 0x0001_1234, &[], 16),
            Some(&mut host),
            10,
        );
        b.from_session(
            (0..6u8)
                .map(|n| Event::Data {
                    station: 0xbfd4,
                    payload: vec![n, 0x66],
                })
                .collect(),
            None,
            10,
        );
        let mut given = Vec::new();
        for f in 0..8u64 {
            b.from_core(
                &packet(HOST_SEND, 3, &[0x46, 0, 5], 104),
                Some(&mut host),
                11 + f,
            );
            let mut this_frame = 0;
            while let Some(p) = b.to_core() {
                if be32(&p[4..]) == CLIENT_SEND {
                    this_frame += 1;
                    given.push(p[12]);
                }
            }
            assert!(this_frame <= 1, "one per leader frame");
        }
        assert_eq!(given, vec![0, 1, 2, 3, 4, 5], "all, in order");
    }

    fn client() -> PiaClient {
        let me = crate::client::Station {
            ip: [169, 254, 1, 2],
            mac: [9; 6],
            host_ip: [169, 254, 1, 1],
            host_mac: [1; 6],
            id: 0x4444,
            name: b"Proto-Zero".to_vec(),
        };
        PiaClient::new(Keys::for_ssid(&[1; 16]), me, [1, 2, 3, 4, 5, 6], 1)
    }

    /// The Switch's room reaches the game as a group's broadcast, in the game's byte order,
    /// again before gpSP forgets it.
    #[test]
    fn a_switchs_room_is_broadcast_to_the_game() {
        let mut beacon = [0u8; 24];
        beacon[0..4].copy_from_slice(&[2, 0, 0x82, 0x13]);
        let mut f = Follow::new(beacon, 0x5150, 0x2222);
        let mut c = client();
        f.tick(0, &mut c);
        let p = f.to_core().unwrap();
        assert_eq!(
            (be32(&p[4..]), be32(&p[8..]), p.len()),
            (BROADCAST, 0x5150, 36)
        );
        // read back the way the game's own broadcast is read
        let mut b = Bridge::new();
        b.from_core(&p, None, 0);
        assert_eq!(b.beacon(), Some(&beacon));
        f.tick(500, &mut c);
        assert!(f.to_core().is_none());
        f.tick(FOLLOW_BROADCAST_MS, &mut c);
        assert!(f.to_core().is_some(), "again within gpSP's 255 frames");
    }

    /// The game's connect request goes to the Switch; once the Switch's leader takes it in,
    /// the game is told so, and frames pass each way; when the Switch lets it go it hears of
    /// that too.
    #[test]
    fn the_games_connect_waits_for_the_switchs_accept() {
        let mut c = client();
        let mut f = Follow::new([0; 24], 0x5150, 0x2222);
        assert_eq!(
            f.from_core(&packet(CONNECT_REQ, 0x9999, &[], 16), &mut c),
            FollowStep::None
        );
        assert!(f.to_core().is_none(), "another group's id");
        f.from_core(&packet(CONNECT_REQ, 0x5150, &[], 16), &mut c);
        assert!(f.to_core().is_none(), "not until the Switch answers");
        f.from_client(vec![ClientEvent::Accepted { slot: 1 }]);
        let ack = f.to_core().unwrap();
        assert_eq!(
            (be32(&ack[4..]), be32(&ack[8..])),
            (CONNECT_ACK, 0x0001_2222)
        );
        assert!(f.joined());

        f.from_client(vec![ClientEvent::Data(vec![7, 8, 9])]);
        let d = f.to_core().unwrap();
        assert_eq!(
            (be32(&d[4..]), be32(&d[8..]), &d[12..15]),
            (HOST_SEND, 3, &[7, 8, 9][..])
        );
        f.from_core(&packet(CLIENT_SEND, 0x0201_2222, &[5, 6], 104), &mut c);

        f.from_client(vec![ClientEvent::Dropped]);
        assert_eq!(be32(&f.to_core().unwrap()[4..]), DISCONNECT);
        assert!(!f.joined());
    }

    /// The game broadcasting means it leads a group of its own.
    #[test]
    fn a_game_that_broadcasts_leads() {
        let mut c = client();
        let mut f = Follow::new([0; 24], 0x5150, 0x2222);
        assert_eq!(
            f.from_core(&broadcast(0x77, [0; 6]), &mut c),
            FollowStep::Leads
        );
    }
}
