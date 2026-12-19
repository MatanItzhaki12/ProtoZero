//! What a trade needs between a handheld's game leading the group (the parent) and the
//! Switch release of the same game joining it (the child).
//!
//! After a trade both games run numbered READY_EXIT_STANDBY rounds around their saves: the
//! child sends its round's number and the parent answers with every player's ready under the
//! same number. The Switch release runs one round more than a cartridge, so its numbers run
//! ahead of the leader's from then on, and the leader never answers its last round: unhelped,
//! the Switch waits at "Communication standby" for good. Here:
//!
//! - The Switch's extra round is answered for the leader, and its later round numbers are
//!   mapped back to the leader's.
//! - A round the leader already left but the Switch retries (the answer went astray) is
//!   answered again.
//! - The leader's party request after the trade, and the block before it, are held until the
//!   Switch's extra round is answered: arriving sooner, the Switch clears the block, and what
//!   the leader then gets back is a party of Bad EGGs.
//! - A party request the Switch's link layer refused while busy is repeated: the leader asks
//!   only once.
//!
//! Frames: the child's is a 2-byte header (its kind in bits 10..13) and one 14-byte command
//! slot; the parent's a 3-byte header (kind in bits 14..17, data size in its low 7 bits) and
//! five 14-byte slots, the parent's own first and its echo of the child's in the next. A slot
//! is a command word and a value word, little-endian, then data.
//!
//! Group activities, where a Switch is one of several children, are left alone.

/// A parent's or child's frame of commands (as opposed to one of the link's own).
const UNI: u32 = 4;
const READY_CLOSE_LINK: u16 = 0x5f00;
const READY_EXIT_STANDBY: u16 = 0x6600;
const SEND_BLOCK_INIT: u16 = 0x8800;
const SEND_BLOCK: u16 = 0x8900;
const SEND_BLOCK_REQ: u16 = 0xa100;
/// The block that confirms a finished trade (two fragments, this its first word).
const CONFIRM_FINISH_TRADE: u16 = 0xdcba;
/// Post-trade rounds a cartridge runs.
const CARTRIDGE_ROUNDS: u32 = 5;
/// How many fragments the answer to each block request type has.
const REQUEST_FRAGMENTS: [u8; 5] = [17, 17, 9, 19, 4];
/// From the extra round's answer to letting the held request go.
const RELEASE_MS: u64 = 150;
/// The hold given up when no extra round comes.
const HOLD_TIMEOUT_MS: u64 = 5000;
/// A request unanswered this long is repeated, at most this many times, while the child is
/// sending commands no more often than the second figure.
const REREQUEST_MS: u64 = 1500;
const MAX_REREQUESTS: u32 = 3;
const CHILD_BUSY_MS: u64 = 700;
/// A frame the parent sends: its header and five slots.
const PARENT_FRAME: usize = 73;
/// Extra rounds remembered; older ones fold into an offset (rounds only increase).
const MAX_EXTRA: usize = 16;

fn rd16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

fn wr16(b: &mut [u8], v: u16) {
    b[..2].copy_from_slice(&v.to_le_bytes());
}

/// An activity a group of more than two plays (the beacon's activity byte).
pub fn group_activity(activity: u8) -> bool {
    matches!(activity & 0x7f, 3 | 9 | 10 | 11)
}

/// A parent frame from a single child's group: slot 0 the parent's command, slot 1 the
/// child's echo.
fn parent_frame(cmd0: u16, v0: u16, cmd1: u16, v1: u16) -> Vec<u8> {
    let mut f = vec![0u8; PARENT_FRAME];
    f[..3].copy_from_slice(&[0x46, 0x00, 0x05]);
    wr16(&mut f[3..], cmd0);
    wr16(&mut f[5..], v0);
    wr16(&mut f[17..], cmd1);
    wr16(&mut f[19..], v1);
    f
}

#[derive(Default)]
struct Block {
    active: bool,
    count: u8,
    have: u32,
    data: Vec<[u8; 12]>,
}

impl Block {
    fn whole(&self) -> bool {
        self.active && self.count > 0 && self.have == mask(self.count)
    }
}

fn mask(n: u8) -> u32 {
    if n >= 32 {
        u32::MAX
    } else {
        (1 << n) - 1
    }
}

/// The leader's side of one Switch's trades.
pub struct Lead {
    /// Extra rounds answered here, in the Switch's numbering, and older ones folded away.
    extra: Vec<u16>,
    base: i32,
    /// From a trade's confirmation to the extra round being answered.
    post_trade: bool,
    answered: bool,
    /// The leader closes the link after this trade: no more rounds from it.
    closing: bool,
    /// The leader's newest round, and rounds since the confirmation.
    last_round: i32,
    rounds: u32,
    /// The fragment count of the leader's last block, and that block as it went.
    host_block_count: u16,
    block: Block,
    /// The leader's newest block request: its type, and how its answer goes.
    request: Option<u16>,
    served: bool,
    answering: bool,
    fragments: u32,
    request_ms: u64,
    rerequests: u32,
    /// The leader's block and request held back, and when to let them go.
    hold: bool,
    hold_since: u64,
    release_at: Option<u64>,
    /// Frames to put to the Switch for the leader: its block, then the request.
    replay: Vec<Vec<u8>>,
    last_command_ms: u64,
    notes: Vec<String>,
}

impl Default for Lead {
    fn default() -> Lead {
        Lead {
            extra: Vec::new(),
            base: 0,
            post_trade: false,
            answered: false,
            closing: false,
            last_round: -1,
            rounds: 0,
            host_block_count: 0,
            block: Block::default(),
            request: None,
            served: false,
            answering: false,
            fragments: 0,
            request_ms: 0,
            rerequests: 0,
            hold: false,
            hold_since: 0,
            release_at: None,
            replay: Vec::new(),
            last_command_ms: 0,
            notes: Vec::new(),
        }
    }
}

impl Lead {
    pub fn new() -> Lead {
        Lead::default()
    }

    /// What it did, for the log.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// The leader's round number as the Switch numbers it.
    fn ahead(&self, round: i32) -> i32 {
        let mut a = round + self.base;
        for &x in &self.extra {
            if x as i32 <= a {
                a += 1;
            }
        }
        a
    }

    /// The Switch's round number as the leader numbers it.
    fn behind(&self, round: i32) -> i32 {
        let mut b = round - self.base;
        for &x in &self.extra {
            if (x as i32) < round {
                b -= 1;
            }
        }
        b
    }

    fn add_extra(&mut self, round: u16) {
        if self.extra.len() == MAX_EXTRA {
            self.extra.remove(0);
            self.base += 1;
        }
        self.extra.push(round);
    }

    /// A frame from the Switch on its way to the leader, changed in place. Returns a frame to
    /// answer the Switch with for the leader, if one is due. The frame itself always goes on:
    /// the leader wants the child's sequence tags without a gap, so a round it must not see
    /// goes as round 0xffff.
    pub fn child(&mut self, f: &mut [u8], now: u64) -> Option<Vec<u8>> {
        if f.len() < 16 || (rd16(f) as u32 >> 10) & 15 != UNI || f[3] == 0 {
            return None;
        }
        self.last_command_ms = now;
        let slot = &mut f[2..16];
        let index = slot[0] & 0x1f;
        let command = (slot[1] as u16) << 8 | index as u16;
        let fragment = command & 0xff00 == SEND_BLOCK;
        if let (Some(kind), false) = (self.request, self.served) {
            if command == SEND_BLOCK_INIT || fragment {
                self.answering = true;
            }
            match REQUEST_FRAGMENTS.get(kind as usize) {
                None => self.served = true,
                Some(&n) if command == SEND_BLOCK_INIT => {
                    self.served = rd16(&slot[2..]) == n as u16;
                }
                Some(&n) if fragment && index < 32 => {
                    self.fragments |= 1 << index;
                    self.served = self.fragments & mask(n) == mask(n);
                }
                _ => {}
            }
        }
        if command != READY_EXIT_STANDBY {
            return None;
        }
        let round = rd16(&slot[2..]);
        if self.extra.contains(&round) {
            // The extra round again: our answer has not reached it yet.
            wr16(&mut slot[2..], 0xffff);
            return Some(parent_frame(
                READY_EXIT_STANDBY,
                round,
                READY_EXIT_STANDBY,
                round,
            ));
        }
        let theirs = self.behind(round as i32);
        wr16(&mut slot[2..], theirs as u16);
        if theirs <= self.last_round {
            // A round the leader left: its answer went astray, so it is answered again.
            self.notes.push(format!(
                "the Switch retried standby round {round}, which the leader already answered: answering it again"
            ));
            return Some(parent_frame(
                READY_EXIT_STANDBY,
                round,
                READY_EXIT_STANDBY,
                round,
            ));
        }
        // Past the leader's newest round. Once the cartridge's rounds after a trade are done
        // (or the leader is closing the link) this is the Switch's extra one.
        if !self.post_trade || self.answered || (self.rounds < CARTRIDGE_ROUNDS && !self.closing) {
            return None;
        }
        self.add_extra(round);
        self.answered = true;
        self.post_trade = false;
        if self.hold {
            self.release_at = Some(now + RELEASE_MS);
        }
        wr16(&mut slot[2..], 0xffff);
        self.notes.push(format!(
            "answered the Switch's extra standby round {round} for the leader after its {} rounds",
            self.rounds
        ));
        Some(parent_frame(
            READY_EXIT_STANDBY,
            round,
            READY_EXIT_STANDBY,
            round,
        ))
    }

    /// A frame from the leader on its way to the Switch, changed in place: its round numbers
    /// mapped to the Switch's, and its post-trade block and request held back until the
    /// Switch is ready for them.
    pub fn parent(&mut self, f: &mut [u8], now: u64) {
        if f.len() < 3 {
            return;
        }
        let header = f[0] as u32 | (f[1] as u32) << 8 | (f[2] as u32) << 16;
        let size = (header & 0x7f) as usize;
        if (header >> 14) & 15 != UNI || size < 28 || 3 + size > f.len() {
            return;
        }
        for i in 0..2 {
            let at = 3 + 14 * i;
            let (command, value) = (rd16(&f[at..]), rd16(&f[at + 2..]));
            if command == 0 {
                continue;
            }
            if i == 0 {
                if command & 0xff00 == SEND_BLOCK && self.block.active {
                    let index = (command & 0x1f) as usize;
                    if index < self.block.count as usize {
                        self.block.data[index].copy_from_slice(&f[at + 2..at + 14]);
                        self.block.have |= 1 << index;
                    }
                }
                if command == SEND_BLOCK_INIT {
                    self.host_block_count = value;
                    self.block.active = (1..=32).contains(&value);
                    self.block.count = value.min(32) as u8;
                    self.block.have = 0;
                    self.block.data = vec![[0; 12]; self.block.count as usize];
                }
                let block_command = command == SEND_BLOCK_REQ
                    || command == SEND_BLOCK_INIT
                    || command & 0xff00 == SEND_BLOCK;
                if self.hold && block_command {
                    // The leader is past its last round and the Switch still in its extra one.
                    if command == SEND_BLOCK_REQ {
                        self.new_request(value, now);
                    }
                    f[at..at + 14].fill(0);
                    continue;
                }
                if command == SEND_BLOCK
                    && self.host_block_count == 2
                    && value == CONFIRM_FINISH_TRADE
                {
                    self.post_trade = true;
                    self.answered = false;
                    self.closing = false;
                    self.rounds = 0;
                    self.hold = false;
                    self.release_at = None;
                    self.notes
                        .push("trade confirmed: watching the rounds after it".into());
                } else if command == SEND_BLOCK_REQ {
                    self.new_request(value, now);
                } else if command == READY_CLOSE_LINK && self.post_trade {
                    self.closing = true;
                }
            }
            if command != READY_EXIT_STANDBY {
                continue;
            }
            if i == 0 && value as i32 > self.last_round {
                self.last_round = value as i32;
                if self.post_trade {
                    self.rounds += 1;
                    if self.rounds == CARTRIDGE_ROUNDS && !self.hold {
                        self.hold = true;
                        self.hold_since = now;
                        self.release_at = None;
                    }
                }
            }
            let theirs = self.ahead(value as i32) as u16;
            wr16(&mut f[at + 2..], theirs);
        }
    }

    fn new_request(&mut self, kind: u16, now: u64) {
        self.request = Some(kind);
        self.served = false;
        self.answering = false;
        self.fragments = 0;
        self.request_ms = now;
        self.rerequests = 0;
    }

    /// The leader's block and request, to put to the Switch.
    fn replay_block(&mut self, kind: u16, with_block: bool) {
        self.replay.clear();
        if with_block {
            self.replay.push(parent_frame(
                SEND_BLOCK_INIT,
                self.block.count as u16,
                0x80,
                0,
            ));
            for (index, data) in self.block.data.iter().enumerate() {
                let mut f = parent_frame(SEND_BLOCK | index as u16, 0, 0, 0);
                f[5..17].copy_from_slice(data);
                self.replay.push(f);
            }
        }
        self.replay.push(parent_frame(SEND_BLOCK_REQ, kind, 0, 0));
        self.replay.reverse();
    }

    /// A frame to put to the Switch for the leader, asked while the Switch's queue is nearly
    /// empty so it is not crowded out.
    pub fn inject(&mut self, now: u64) -> Option<Vec<u8>> {
        if let Some(f) = self.replay.pop() {
            if self.replay.is_empty() && self.hold {
                self.hold = false;
                self.request_ms = now;
            }
            return Some(f);
        }
        if self.hold {
            let timeout = now.saturating_sub(self.hold_since) > HOLD_TIMEOUT_MS;
            let Some(kind) = self.request else {
                if timeout {
                    self.hold = false;
                }
                return None;
            };
            let due = self.release_at.is_some_and(|t| now >= t) || timeout;
            if !due {
                return None;
            }
            let whole = self.block.whole();
            if !whole && !timeout && self.release_at.is_some_and(|t| now < t + 500) {
                return None;
            }
            self.release_at = None;
            self.replay_block(kind, whole);
            self.notes.push(format!(
                "letting the leader's {}party request {kind} go to the Switch",
                if whole { "block and " } else { "" }
            ));
            return self.inject(now);
        }
        let kind = self.request?;
        if self.served
            || self.answering
            || self.rerequests >= MAX_REREQUESTS
            || now.saturating_sub(self.request_ms) < REREQUEST_MS
            || now.saturating_sub(self.last_command_ms) < CHILD_BUSY_MS
        {
            return None;
        }
        // Refused while the Switch's link layer was busy; the leader asks only once. The
        // request alone: its block reached the Switch, and a second copy would cut into the
        // answer.
        self.rerequests += 1;
        self.request_ms = now;
        self.notes.push(format!(
            "the Switch has not answered the leader's party request {kind}: asking again ({})",
            self.rerequests
        ));
        Some(parent_frame(SEND_BLOCK_REQ, kind, 0, 0))
    }
}

/// Post-trade rounds answered, then this long with nothing said, before the Switch's extra
/// round is sent for the handheld's game; or this long after the first answered round.
const SETTLE_MS: u64 = 750;
const FALLBACK_MS: u64 = 8000;
/// The extra round sent again when the Switch has not answered it, at most this many times.
const EXTRA_AGAIN_MS: u64 = 2000;
const EXTRA_TRIES: u32 = 4;

/// The other way round: the Switch leads and the handheld's game is its child. The Switch
/// then runs its extra round as the parent, and waits for the child to ask it, which a
/// cartridge never does: both wait at "Communication standby". Here:
///
/// - Every command frame of the game's goes to the Switch with the next tag in bits 5..7 of
///   its slot. The Switch takes a command only with the tag after the last one's, so a round
///   sent for the game has to take its place in that count.
/// - Once the trade is confirmed and the game's five rounds are answered, the extra round is
///   sent for the game; the Switch's answer to it is kept from the game, and the Switch's
///   later round numbers are mapped back to the game's, the game's forward to the Switch's.
#[derive(Default)]
pub struct Follow {
    tag: Option<u8>,
    host_block_count: u16,
    post_trade: bool,
    closing: bool,
    answered: u32,
    /// The newest round the Switch answered, and the newest the game asked, in the Switch's
    /// numbers.
    last_round: i32,
    last_child_round: i32,
    extra: Vec<u16>,
    base: i32,
    sent: Option<u16>,
    sent_acked: bool,
    sent_ms: u64,
    tries: u32,
    quiet_since: u64,
    notes: Vec<String>,
}

impl Follow {
    pub fn new() -> Follow {
        Follow::default()
    }

    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    fn ahead(&self, round: i32) -> i32 {
        let mut a = round + self.base;
        for &x in &self.extra {
            if x as i32 <= a {
                a += 1;
            }
        }
        a
    }

    fn behind(&self, round: i32) -> i32 {
        let mut b = round - self.base;
        for &x in &self.extra {
            if (x as i32) < round {
                b -= 1;
            }
        }
        b
    }

    fn stamp(&mut self, f: &mut [u8]) {
        let tag = self.tag.unwrap_or(f[2] >> 5);
        f[2] = tag << 5 | (f[2] & 0x1f);
        self.tag = Some((tag + 1) & 7);
    }

    /// A frame of the game's on its way to the Switch.
    pub fn to_switch(&mut self, f: &mut [u8], now: u64) {
        if f.len() < 16 || (rd16(f) >> 10) & 15 != UNI as u16 || f[3] == 0 {
            return;
        }
        self.quiet_since = now;
        let command = u16::from(f[3]) << 8;
        if command == READY_CLOSE_LINK && self.post_trade {
            self.closing = true;
        }
        if command == READY_EXIT_STANDBY {
            let round = self.ahead(i32::from(rd16(&f[4..])));
            wr16(&mut f[4..], round as u16);
            self.last_child_round = self.last_child_round.max(round);
        }
        self.stamp(f);
    }

    /// A frame of the Switch's on its way to the game: slot 0 the Switch's own command, slot
    /// `echo` its echo of the game's.
    pub fn to_game(&mut self, f: &mut [u8], echo: usize, now: u64) {
        if f.len() < 3 {
            return;
        }
        let header = u32::from(f[0]) | u32::from(f[1]) << 8 | u32::from(f[2]) << 16;
        let size = (header & 0x7f) as usize;
        if (header >> 14) & 15 != UNI || size < 28 || 3 + size > f.len() {
            return;
        }
        for i in [0, echo] {
            if 14 * (i + 1) > size {
                break;
            }
            let at = 3 + 14 * i;
            let (command, value) = (rd16(&f[at..]), rd16(&f[at + 2..]));
            if command == 0 {
                continue;
            }
            self.quiet_since = now;
            if i == 0 {
                if command == SEND_BLOCK_INIT {
                    self.host_block_count = value;
                } else if command == SEND_BLOCK
                    && self.host_block_count == 2
                    && value == CONFIRM_FINISH_TRADE
                {
                    self.post_trade = true;
                    self.closing = false;
                    self.answered = 0;
                    self.sent = None;
                    self.sent_acked = false;
                    self.tries = 0;
                } else if command == SEND_BLOCK_REQ && self.post_trade {
                    // the Switch went on: asking for the party again
                    self.post_trade = false;
                    self.sent_acked = true;
                }
            }
            if command != READY_EXIT_STANDBY {
                continue;
            }
            if self.extra.contains(&value) {
                // the Switch's half of the round sent for the game: the game never asked it
                if i == 0 && self.sent == Some(value) && !self.sent_acked {
                    self.sent_acked = true;
                    self.notes
                        .push(format!("the Switch answered its extra round {value}"));
                }
                f[at..at + 4].fill(0);
                continue;
            }
            if i == 0 && i32::from(value) > self.last_round {
                self.last_round = i32::from(value);
                if self.post_trade {
                    self.answered += 1;
                }
            }
            let behind = self.behind(i32::from(value));
            wr16(&mut f[at + 2..], behind as u16);
        }
    }

    /// The Switch's extra round, sent for the game when it is due: a child frame with one
    /// command, stamped with the next tag.
    pub fn extra_round(&mut self, now: u64) -> Option<Vec<u8>> {
        if !self.post_trade || self.tag.is_none() {
            return None;
        }
        let quiet = now.saturating_sub(self.quiet_since);
        let round = match self.sent {
            None => {
                let due = self.closing
                    || (self.answered >= CARTRIDGE_ROUNDS && quiet >= SETTLE_MS)
                    || (self.answered >= 1 && quiet >= FALLBACK_MS);
                if !due {
                    return None;
                }
                let round = (self.last_round.max(self.last_child_round) + 1) as u16;
                if self.extra.len() == MAX_EXTRA {
                    self.extra.remove(0);
                    self.base += 1;
                }
                self.extra.push(round);
                self.sent = Some(round);
                self.sent_acked = false;
                self.tries = 1;
                self.quiet_since = now;
                self.notes.push(format!(
                    "sent the Switch its extra round {round} after {} answered",
                    self.answered
                ));
                round
            }
            Some(round) => {
                if self.sent_acked
                    || now.saturating_sub(self.sent_ms) < EXTRA_AGAIN_MS
                    || self.tries >= EXTRA_TRIES
                {
                    return None;
                }
                self.tries += 1;
                round
            }
        };
        self.sent_ms = now;
        let mut f = vec![0u8; 16];
        wr16(&mut f, (UNI << 10) as u16 | 14);
        f[3] = (READY_EXIT_STANDBY >> 8) as u8;
        wr16(&mut f[4..], round);
        self.stamp(&mut f);
        Some(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A leader's frame with its own command and its echo of the child's.
    fn leader(cmd: u16, value: u16, echo: u16, echo_value: u16) -> Vec<u8> {
        let mut f = parent_frame(cmd, value, echo, echo_value);
        // a UNI frame of five slots: 70 bytes of data
        let header: u32 = UNI << 14 | 70;
        f[..3].copy_from_slice(&header.to_le_bytes()[..3]);
        f
    }

    /// A Switch's frame with one command.
    fn switch(cmd: u16, value: u16) -> Vec<u8> {
        let mut f = vec![0u8; 16];
        wr16(&mut f, (UNI << 10) as u16 | 14);
        f[2] = (cmd & 0x1f) as u8;
        f[3] = (cmd >> 8) as u8;
        wr16(&mut f[4..], value);
        f
    }

    fn round_of(f: &[u8], slot: usize) -> u16 {
        rd16(&f[5 + 14 * slot..])
    }

    /// A trade confirmed and the cartridge's five rounds after it.
    fn traded(lead: &mut Lead, now: u64) {
        let mut f = leader(SEND_BLOCK_INIT, 2, 0, 0);
        lead.parent(&mut f, now);
        let mut f = leader(SEND_BLOCK, CONFIRM_FINISH_TRADE, 0, 0);
        lead.parent(&mut f, now);
        for r in 1..=5 {
            assert!(lead
                .child(&mut switch(READY_EXIT_STANDBY, r), now)
                .is_none());
            let mut f = leader(READY_EXIT_STANDBY, r, READY_EXIT_STANDBY, r);
            lead.parent(&mut f, now);
            assert_eq!(
                round_of(&f, 0),
                r,
                "before the extra round the numbers agree"
            );
        }
    }

    /// The Switch's round past the cartridge's five is answered for the leader, which sees it
    /// as round 0xffff and so goes on with its own.
    #[test]
    fn the_switchs_extra_round_is_answered_for_the_leader() {
        let mut lead = Lead::new();
        traded(&mut lead, 0);
        let mut f = switch(READY_EXIT_STANDBY, 6);
        let answer = lead.child(&mut f, 10).expect("answered");
        assert_eq!(rd16(&f[4..]), 0xffff, "hidden from the leader");
        assert_eq!(rd16(&answer[3..]), READY_EXIT_STANDBY);
        assert_eq!((round_of(&answer, 0), round_of(&answer, 1)), (6, 6));
        // again before the answer got there: answered again
        let mut f = switch(READY_EXIT_STANDBY, 6);
        assert!(lead.child(&mut f, 20).is_some());
        assert_eq!(rd16(&f[4..]), 0xffff);
        // the leader's next round is the Switch's seventh, and the Switch's seventh its sixth
        let mut f = leader(READY_EXIT_STANDBY, 6, READY_EXIT_STANDBY, 6);
        lead.parent(&mut f, 30);
        assert_eq!((round_of(&f, 0), round_of(&f, 1)), (7, 7));
        let mut f = switch(READY_EXIT_STANDBY, 7);
        lead.child(&mut f, 40);
        assert_eq!(rd16(&f[4..]), 6);
    }

    /// The leader's party request after a trade waits for the Switch's extra round, then goes
    /// with the block before it, the block first.
    #[test]
    fn the_leaders_party_request_waits_for_the_switch() {
        let mut lead = Lead::new();
        traded(&mut lead, 0);
        let mut init = leader(SEND_BLOCK_INIT, 2, 0, 0);
        lead.parent(&mut init, 100);
        assert_eq!(rd16(&init[3..]), 0, "held");
        for i in 0..2u16 {
            let mut f = leader(SEND_BLOCK | i, 0x1111 * (i + 1), 0, 0);
            lead.parent(&mut f, 100);
            assert_eq!(rd16(&f[3..]), 0, "held");
        }
        let mut req = leader(SEND_BLOCK_REQ, 1, 0, 0);
        lead.parent(&mut req, 100);
        assert_eq!(rd16(&req[3..]), 0, "held");
        assert!(lead.inject(200).is_none(), "not before the extra round");
        lead.child(&mut switch(READY_EXIT_STANDBY, 6), 300);
        assert!(lead.inject(300 + RELEASE_MS - 1).is_none());
        let sent: Vec<_> = std::iter::from_fn(|| lead.inject(300 + RELEASE_MS)).collect();
        let commands: Vec<u16> = sent.iter().map(|f| rd16(&f[3..])).collect();
        assert_eq!(
            commands,
            vec![SEND_BLOCK_INIT, SEND_BLOCK, SEND_BLOCK | 1, SEND_BLOCK_REQ]
        );
        assert_eq!(
            rd16(&sent[1][5..]),
            0x1111,
            "the fragments as the leader sent them"
        );
        assert_eq!(rd16(&sent[3][5..]), 1);
        // and frames pass again
        let mut f = leader(SEND_BLOCK_REQ, 2, 0, 0);
        lead.parent(&mut f, 1000);
        assert_eq!(rd16(&f[3..]), SEND_BLOCK_REQ);
    }

    /// A request the Switch does not start answering is asked again, a few times at most.
    #[test]
    fn an_unanswered_request_is_asked_again() {
        let mut lead = Lead::new();
        let mut f = leader(SEND_BLOCK_REQ, 3, 0, 0);
        lead.parent(&mut f, 0);
        assert!(lead.inject(REREQUEST_MS - 1).is_none());
        let again = lead.inject(REREQUEST_MS).expect("asked again");
        assert_eq!((rd16(&again[3..]), rd16(&again[5..])), (SEND_BLOCK_REQ, 3));
        let asked = (2..10)
            .filter_map(|k| lead.inject(k * REREQUEST_MS))
            .count();
        assert_eq!(asked as u32, MAX_REREQUESTS - 1);
        // answered: no more
        let mut lead = Lead::new();
        lead.parent(&mut leader(SEND_BLOCK_REQ, 3, 0, 0), 0);
        lead.child(&mut switch(SEND_BLOCK_INIT, 19), 10);
        assert!(lead.inject(10 + 2 * REREQUEST_MS).is_none());
    }

    /// A round the leader already left, retried by the Switch, is answered again.
    #[test]
    fn a_retried_round_is_answered_again() {
        let mut lead = Lead::new();
        lead.parent(&mut leader(READY_EXIT_STANDBY, 3, READY_EXIT_STANDBY, 3), 0);
        let mut f = switch(READY_EXIT_STANDBY, 3);
        let answer = lead.child(&mut f, 10).expect("answered");
        assert_eq!(round_of(&answer, 0), 3);
        assert_eq!(rd16(&f[4..]), 3, "passed on as it was");
        assert!(lead.child(&mut switch(READY_EXIT_STANDBY, 4), 20).is_none());
    }

    #[test]
    fn group_activities_are_told_apart() {
        assert!(group_activity(0x83));
        assert!(!group_activity(4));
    }

    /// The Switch's frame to its child: its own command, and its echo of the child's in slot 1.
    fn switch_leads(cmd: u16, value: u16, echo: u16, echo_value: u16) -> Vec<u8> {
        leader(cmd, value, echo, echo_value)
    }

    /// The game's frame as a child.
    fn game(cmd: u16, value: u16, tag: u8) -> Vec<u8> {
        let mut f = switch(cmd, value);
        f[2] |= tag << 5;
        f
    }

    /// A trade the Switch led, then the game's five rounds answered: the extra round goes to
    /// the Switch once things settle, with the next tag, and its answer never reaches the game.
    #[test]
    fn the_switchs_extra_round_is_asked_for_the_child() {
        let mut follow = Follow::new();
        let mut tag = 3;
        let mut f = game(SEND_BLOCK_INIT, 2, tag);
        follow.to_switch(&mut f, 0);
        assert_eq!(f[2] >> 5, 3, "the count starts from the game's own");
        follow.to_game(&mut switch_leads(SEND_BLOCK_INIT, 2, 0, 0), 1, 0);
        follow.to_game(
            &mut switch_leads(SEND_BLOCK, CONFIRM_FINISH_TRADE, 0, 0),
            1,
            0,
        );
        for r in 1..=5u16 {
            tag = (tag + 1) & 7;
            let mut f = game(READY_EXIT_STANDBY, r, tag);
            follow.to_switch(&mut f, 100 * u64::from(r));
            assert_eq!((rd16(&f[4..]), f[2] >> 5), (r, tag));
            let mut f = switch_leads(READY_EXIT_STANDBY, r, READY_EXIT_STANDBY, r);
            follow.to_game(&mut f, 1, 100 * u64::from(r));
            assert_eq!(round_of(&f, 0), r);
        }
        assert!(
            follow.extra_round(600).is_none(),
            "not before things settle"
        );
        let extra = follow
            .extra_round(500 + SETTLE_MS)
            .expect("the extra round");
        assert_eq!(
            (extra[3], rd16(&extra[4..]), extra[2] >> 5),
            (0x66, 6, (tag + 1) & 7)
        );
        assert!(
            follow.extra_round(600 + SETTLE_MS).is_none(),
            "once, until it goes unanswered"
        );
        // the Switch answers it; the game never sees round 6
        let mut f = switch_leads(READY_EXIT_STANDBY, 6, READY_EXIT_STANDBY, 6);
        follow.to_game(&mut f, 1, 2000);
        assert_eq!((rd16(&f[3..]), rd16(&f[17..])), (0, 0));
        assert!(follow.extra_round(9000).is_none(), "answered: not again");
        // from here the numbers are one apart each way
        let mut f = game(READY_EXIT_STANDBY, 6, 0);
        follow.to_switch(&mut f, 9100);
        assert_eq!(rd16(&f[4..]), 7);
        let mut f = switch_leads(READY_EXIT_STANDBY, 7, READY_EXIT_STANDBY, 7);
        follow.to_game(&mut f, 1, 9200);
        assert_eq!((round_of(&f, 0), round_of(&f, 1)), (6, 6));
    }

    /// An extra round the Switch does not answer is sent again, a few times only.
    #[test]
    fn an_unanswered_extra_round_is_sent_again() {
        let mut follow = Follow::new();
        follow.to_switch(&mut game(SEND_BLOCK_INIT, 2, 0), 0);
        follow.to_game(&mut switch_leads(SEND_BLOCK_INIT, 2, 0, 0), 1, 0);
        follow.to_game(
            &mut switch_leads(SEND_BLOCK, CONFIRM_FINISH_TRADE, 0, 0),
            1,
            0,
        );
        follow.to_game(&mut switch_leads(READY_EXIT_STANDBY, 1, 0, 0), 1, 0);
        assert!(follow.extra_round(FALLBACK_MS - 1).is_none());
        let first = follow.extra_round(FALLBACK_MS).unwrap();
        let mut sent = 1;
        for t in 1..20 {
            if let Some(again) = follow.extra_round(FALLBACK_MS + t * EXTRA_AGAIN_MS) {
                assert_eq!(rd16(&again[4..]), rd16(&first[4..]));
                sent += 1;
            }
        }
        assert_eq!(sent, EXTRA_TRIES);
    }

    /// Before any trade, frames pass with their numbers as they are, only their tags counted.
    #[test]
    fn a_child_outside_a_trade_is_only_counted() {
        let mut follow = Follow::new();
        let mut f = game(READY_EXIT_STANDBY, 9, 5);
        follow.to_switch(&mut f, 0);
        assert_eq!((rd16(&f[4..]), f[2] >> 5), (9, 5));
        let mut f = game(READY_EXIT_STANDBY, 10, 2);
        follow.to_switch(&mut f, 0);
        assert_eq!(f[2] >> 5, 6, "the tag after the last one sent");
        let mut idle = vec![0u8; 16];
        wr16(&mut idle, (UNI << 10) as u16 | 14);
        follow.to_switch(&mut idle, 0);
        assert_eq!(idle[2], 0, "an idle frame carries no tag");
        assert!(follow.extra_round(100_000).is_none());
    }
}
