//! Switch Local: a Gen 3 Pokémon game on the handheld leads a wireless-adapter group that a
//! Nintendo Switch nearby, running FireRed or LeafGreen, joins over its local wireless (LDN).
//!
//! The handheld hosts the LDN room from its second Wi-Fi interface and speaks Pia to the Switch;
//! the game's adapter packets (gpSP's "RFU1" netpackets) pass through [`bridge`]. While the game
//! leads no group, the handheld looks for a Switch's room instead and, finding one, joins it as
//! a station ([`client`]), its game shown the room as a group to join ([`bridge::Follow`]). The console
//! keys LDN needs come from the player's own `prod.keys`.

pub mod bridge;
pub mod client;
pub mod keys;
pub mod ldn;
#[cfg(target_os = "linux")]
mod nl;
pub mod pia;
#[cfg(target_os = "linux")]
mod radio;
pub mod session;
pub mod shim;
#[cfg(target_os = "linux")]
mod station;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub use keys::{Keys, KeysError};
pub use radio::load_advertiser;

/// Where the room's notes go.
pub type Log = Box<dyn Fn(&str) + Send>;

/// Pauses home Wi-Fi (`true`) or brings it back (`false`).
pub type HomeWifi = Box<dyn Fn(bool) + Send>;

/// The frequency home Wi-Fi is joined on, in MHz, as the system's own Wi-Fi tools say.
pub type HomeFreq = Box<dyn Fn() -> Option<u32> + Send>;

pub struct Config {
    pub keys: Keys,
    /// The interface the room is hosted from.
    pub room_if: String,
    /// The interface home Wi-Fi uses: the room goes on its channel, the radio having one.
    pub home_if: String,
    /// Pauses home Wi-Fi while a room is open, when it is on a channel the room cannot share.
    pub home_wifi: Option<HomeWifi>,
    /// Home Wi-Fi's frequency when nl80211 does not say it: the RG35XX's Realtek driver leaves
    /// it out of the interface's details.
    pub home_freq: Option<HomeFreq>,
    /// Once a second, log what passed each way and each station's stream.
    pub trace: bool,
}

#[cfg(target_os = "linux")]
/// Home Wi-Fi's channel: nl80211's, else the one its frequency from the system's Wi-Fi tools
/// names.
pub fn home_channel(nl80211: Option<u8>, freq: Option<u32>) -> Option<u8> {
    nl80211.or_else(|| freq.and_then(radio::channel_for))
}

/// The channels a Switch looks for rooms on.
pub const CHANNELS: [u8; 3] = [1, 6, 11];

/// Whether home Wi-Fi, on channel `home`, must pause while a room is open: the handheld has one
/// radio, and a Switch looks for rooms only on 1, 6 and 11, so home Wi-Fi on any other channel
/// (any 5 GHz one) would pull the radio off the room's and its joins would time out.
pub fn pauses_home(home: Option<u8>) -> bool {
    matches!(home, Some(c) if !CHANNELS.contains(&c))
}

/// Home Wi-Fi paused for a room: brought back when the room closes.
struct HomePaused<'a>(&'a HomeWifi);

impl Drop for HomePaused<'_> {
    fn drop(&mut self) {
        (self.0)(false);
    }
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    closed: AtomicBool,
    open: AtomicBool,
    peer: Mutex<Option<String>>,
}

/// The link to the core: its packets in, the Switch's out.
pub struct SwitchLink {
    to_room: Sender<Vec<u8>>,
    from_room: Receiver<Vec<u8>>,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SwitchLink {
    /// The room's thread, waiting for the game's first broadcast to open the room.
    pub fn start(config: Config, log: Log) -> SwitchLink {
        let (to_room, rx) = channel();
        let (tx, from_room) = channel();
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("switch-local".into())
            .spawn(move || {
                serve(config, rx, tx, &s, &log);
                s.closed.store(true, Ordering::Release);
            })
            .ok();
        if thread.is_none() {
            shared.closed.store(true, Ordering::Release);
        }
        SwitchLink {
            to_room,
            from_room,
            shared,
            thread,
        }
    }

    pub fn send(&mut self, packet: &[u8]) {
        let _ = self.to_room.send(packet.to_vec());
    }

    pub fn try_recv(&mut self) -> Option<Vec<u8>> {
        self.from_room.try_recv().ok()
    }

    /// The room could not open, or has closed.
    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
    }

    /// The room is up and advertised.
    pub fn is_open(&self) -> bool {
        self.shared.open.load(Ordering::Acquire)
    }

    /// The name of the last Switch player to join.
    pub fn peer(&self) -> Option<String> {
        self.shared.peer.lock().ok()?.clone()
    }
}

impl Drop for SwitchLink {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn serve(_: Config, _: Receiver<Vec<u8>>, _: Sender<Vec<u8>>, _: &Shared, log: &Log) {
    log("switch: a room needs the handheld's radio");
}

#[cfg(target_os = "linux")]
fn random<const N: usize>() -> [u8; N] {
    use std::io::Read;
    let mut b = [0u8; N];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_err()
    {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let mut x = t.as_nanos() as u64 | 1;
        for v in &mut b {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *v = x as u8;
        }
    }
    b
}

/// A joined Switch is sent the room's address from this long after its join, once a second
/// for a while in case a request is lost: until it has the address it sends nothing.
const PROBE_AFTER_MS: u64 = 200;
const PROBE_EVERY_MS: u64 = 1000;
const PROBE_FOR_MS: u64 = 12_000;
/// After that, once a minute for as long as it stays: a Switch forgets the address 20 minutes
/// after it learned it, and its own request for it never reaches the room, so without this it
/// goes quiet 20 minutes into the link.
const PROBE_KEEP_MS: u64 = 60_000;

/// While the game leads no group, a Switch's room is looked for this often.
const SCAN_EVERY_MS: u64 = 4000;
/// How long a scan listens for advertisements.
const SCAN_LISTEN_MS: u64 = 2500;
/// How long the host has to answer our join, each try, and the tries: sealed, then plain.
const AUTH_WAIT_MS: u64 = 700;
const AUTH_TRIES: u32 = 6;
/// How long the room has to list us, after the join, so we learn our address.
const ADDRESS_WAIT_MS: u64 = 3000;
/// A room whose host has not been heard from this long is gone; before its session is up,
/// this long after joining.
const HOST_QUIET_MS: u64 = 10_000;
const SESSION_WAIT_MS: u64 = 15_000;
/// The name the handheld joins a Switch's room under.
const JOIN_NAME: &str = "Proto-Zero";

/// When each joined Switch is next sent the room's address.
#[derive(Default)]
struct Probes(Vec<(ldn::Member, u64, u64)>);

impl Probes {
    fn add(&mut self, m: ldn::Member, now: u64) {
        self.remove(m.mac);
        self.0.push((m, now + PROBE_FOR_MS, now + PROBE_AFTER_MS));
    }

    fn remove(&mut self, mac: [u8; 6]) {
        self.0.retain(|(m, _, _)| m.mac != mac);
    }

    /// The Switches to send the address to now.
    fn due(&mut self, now: u64) -> Vec<ldn::Member> {
        let mut due = Vec::new();
        for (m, fast_until, next) in &mut self.0 {
            if now >= *next {
                due.push(m.clone());
                *next = now
                    + if now < *fast_until {
                        PROBE_EVERY_MS
                    } else {
                        PROBE_KEEP_MS
                    };
            }
        }
        due
    }
}

#[cfg(target_os = "linux")]
fn serve(
    config: Config,
    from_core: Receiver<Vec<u8>>,
    to_core: Sender<Vec<u8>>,
    shared: &Shared,
    log: &Log,
) {
    use std::time::{Duration, Instant};

    use bridge::Bridge;
    use ldn::{app_data, name_text, record_of_beacon, Room, Seed};
    use radio::Radio;
    use session::{Event, Host};

    const ADVERTISE_MS: u64 = 100;
    /// Who is associated: often enough to see a Switch leave.
    const POLL_MS: u64 = 500;
    // Fields drop in order: the access point goes down before home Wi-Fi comes back.
    struct Up<'a> {
        // first to go: no advertisement once the access point is down
        advertiser: radio::Advertiser,
        room: Room,
        radio: Radio,
        host: Host,
        nonce: u32,
        advert: Vec<u8>,
        /// When each Switch is next sent the room's address.
        probes: Probes,
        _home: Option<HomePaused<'a>>,
        log: &'a Log,
    }

    impl Drop for Up<'_> {
        fn drop(&mut self) {
            (self.log)("switch: room closed");
        }
    }

    // A Switch's room, joined: fields drop in order, the radio leaving before home Wi-Fi
    // comes back.
    struct Joined<'a> {
        follow: bridge::Follow,
        client: client::Client,
        radio: station::StationRadio,
        since: u64,
        _home: Option<HomePaused<'a>>,
        log: &'a Log,
    }

    impl Drop for Joined<'_> {
        fn drop(&mut self) {
            (self.log)("switch: left the Switch's room");
        }
    }

    let tracing = config.trace;
    let mut trace = Trace::default();
    let mut next_trace = 0;
    let started = Instant::now();
    let ms = || started.elapsed().as_millis() as u64;
    let mut bridge = Bridge::new();
    let mut up: Option<Up> = None;
    let mut joined: Option<Joined> = None;
    let mut next_scan = 0;
    let mut scan_note = String::new();
    let (mut next_advert, mut next_poll) = (0, 0);
    let mut ticks = Ticks::default();
    let mut buf = vec![0u8; 2048];

    /// The room's name and application data, from the game's broadcast.
    fn room_record(b: &Bridge, players: usize) -> Option<(String, Vec<u8>)> {
        let beacon = b.beacon()?;
        let mut n = name_text(&beacon[16..24]);
        if n.is_empty() {
            n = "GBA".into();
        }
        // the leader's device id, under which a Switch's accept comes
        let rec = record_of_beacon(beacon, b.leader_id()?, b.has_client());
        let app = app_data(&n, &rec, players as u8);
        Some((n, app))
    }

    /// The room's data again, after the broadcast or the members changed, and advertised anew.
    fn refresh(u: &mut Up, b: &Bridge, now: u64) {
        if let Some((_, app)) = room_record(b, u.room.members.len()) {
            u.host.set_app_data(app.clone(), now);
            u.room.app = app;
        }
        u.nonce = u.nonce.wrapping_add(1);
        u.advert = u.room.advertisement(u.nonce.to_be_bytes());
        u.advertiser.set(u.advert.clone());
    }

    while !shared.stop.load(Ordering::Acquire) {
        let now = ms();
        while let Ok(p) = from_core.try_recv() {
            trace.core_in(&p);
            if let Some(j) = joined.as_mut() {
                if j.follow.from_core(&p, &mut j.client) == bridge::FollowStep::None {
                    continue;
                }
                // the game leads a group of its own: the Switch's room is left for it
                joined = None;
            }
            bridge.from_core(&p, up.as_mut().map(|u| &mut u.host), now);
        }

        if up.is_none() && joined.is_none() && bridge.beacon().is_none() && now >= next_scan {
            next_scan = now + SCAN_EVERY_MS;
            let found = find_room(&config);
            let note = match &found {
                Ok(Some((_, _, net))) => format!(
                    "switch: a Switch's room on channel {} ({})",
                    net.channel,
                    net.host_member()
                        .map(|m| String::from_utf8_lossy(&m.name).into_owned())
                        .unwrap_or_default()
                ),
                Ok(None) => "switch: looking for a Switch's room".into(),
                Err(e) => format!("switch: cannot look for a Switch's room: {e}"),
            };
            if note != scan_note {
                log(&note);
                scan_note = note;
            }
            if let Ok(Some((radio, hearing, net))) = found {
                match join_room(&config, radio, hearing, net, log) {
                    Ok((radio, client, follow, paused, host_name)) => {
                        if let Ok(mut p) = shared.peer.lock() {
                            *p = Some(host_name);
                        }
                        joined = Some(Joined {
                            follow,
                            client,
                            radio,
                            since: ms(),
                            _home: paused,
                            log,
                        });
                    }
                    Err(e) => {
                        log(&format!("switch: joining the Switch's room: {e}"));
                        scan_note.clear();
                    }
                }
            }
        }

        let mut gone = false;
        if let Some(j) = joined.as_mut() {
            let now = ms();
            while let Ok((n, from)) = j.radio.udp.recv_from(&mut buf) {
                let std::net::IpAddr::V4(ip) = from.ip() else {
                    continue;
                };
                trace.datagrams_in += 1;
                let (out, events) = j.client.receive(ip.octets(), &buf[..n], now);
                trace.datagrams_out += out.len();
                send_to(&j.radio.udp, out);
                for e in &events {
                    if let client::ClientEvent::Note(n) = e {
                        log(&format!("switch: {n}"));
                    }
                }
                j.follow.from_client(events);
            }
            for _ in 0..ticks.due(started.elapsed()) {
                trace.ticks += 1;
                let out = j.client.tick(now);
                trace.datagrams_out += out.len();
                send_to(&j.radio.udp, out);
            }
            j.follow.tick(now, &mut j.client);
            for n in j.follow.take_notes() {
                log(&format!("switch: {n}"));
            }
            if now >= next_poll {
                next_poll = now + POLL_MS;
                let quiet = match j.client.heard_ms() {
                    Some(t) => now.saturating_sub(t) >= HOST_QUIET_MS,
                    None => now.saturating_sub(j.since) >= SESSION_WAIT_MS,
                };
                if quiet || !j.radio.associated() {
                    log(if quiet {
                        "switch: the Switch's room went quiet"
                    } else {
                        "switch: the Switch's room closed"
                    });
                    j.follow.leave();
                    gone = true;
                }
            }
            while let Some(p) = j.follow.to_core() {
                trace.core_out(&p);
                if to_core.send(p).is_err() {
                    return;
                }
            }
            if tracing && now >= next_trace {
                next_trace = now + 1000;
                log(&format!(
                    "switch: trace {} | {}",
                    trace.take(),
                    j.client.trace()
                ));
            }
        }
        if gone {
            joined = None;
            next_scan = ms() + SCAN_EVERY_MS / 2;
        }

        if up.is_none() && joined.is_none() {
            if let Some((n, app)) = room_record(&bridge, 1) {
                bridge.take_beacon_changed();
                let name = n;
                let mut nl = match nl::Nl::open() {
                    Ok(nl) => nl,
                    Err(e) => return log(&format!("switch: no nl80211: {e}")),
                };
                let home = home_channel(
                    radio::channel_of(&mut nl, &config.home_if),
                    config.home_freq.as_ref().and_then(|f| f()),
                );
                drop(nl);
                let channel = home.filter(|c| CHANNELS.contains(c)).unwrap_or(6);
                let mac = radio::mac_of(&config.room_if).unwrap_or_default();
                let seed = Seed {
                    ssid: random(),
                    random: random(),
                    challenge: u64::from_le_bytes(random()),
                    device: random(),
                    subnet: 1 + random::<1>()[0] % 254,
                };
                let room = Room::new(
                    config.keys.clone(),
                    &seed,
                    channel,
                    mac,
                    name.as_bytes(),
                    app.clone(),
                );
                // home Wi-Fi off the room's channel pauses first, or the radio hops between them
                let paused = config
                    .home_wifi
                    .as_ref()
                    .filter(|_| pauses_home(home))
                    .map(|h| {
                        h(true);
                        HomePaused(h)
                    });
                let radio = match Radio::up(&config.room_if, &room) {
                    Ok(r) => r,
                    Err(e) => return log(&format!("switch: {e}")),
                };
                let pia_keys = pia::Keys::for_ssid(&room.ssid());
                let id = 2 + u16::from_le_bytes(random()) % 0xfff0;
                let mut host = Host::new(
                    pia_keys,
                    room.members[0].ip,
                    radio.mac,
                    id,
                    name.as_bytes(),
                    u64::from_le_bytes(random()),
                );
                host.set_app_data(app, now);
                let nonce = u32::from_le_bytes(random());
                let advert = room.advertisement(nonce.to_be_bytes());
                let advertiser = match radio.advertiser(advert.clone(), ADVERTISE_MS) {
                    Ok(a) => a,
                    Err(e) => return log(&format!("switch: advertisement: {e}")),
                };
                log(&format!(
                    "switch: room \"{name}\" open on channel {channel} ({})",
                    home_note(home, channel, paused.is_some())
                ));
                shared.open.store(true, Ordering::Release);
                up = Some(Up {
                    advertiser,
                    room,
                    radio,
                    host,
                    nonce,
                    advert,
                    probes: Probes::default(),
                    _home: paused,
                    log,
                });
            }
        }

        if let Some(u) = up.as_mut() {
            if bridge.take_beacon_changed() {
                refresh(u, &bridge, now);
            }
            if now >= next_advert {
                next_advert = now + 1000;
                trace.advertise_ms = trace
                    .advertise_ms
                    .max(u.advertiser.take_slowest_ms() as u128);
                if let Some(e) = u.advertiser.take_error() {
                    log(&format!("switch: advertisement: {e}"));
                }
            }
            if now >= next_poll {
                next_poll = now + POLL_MS;
                let at = Instant::now();
                let (_, went) = u.radio.stations();
                trace.slowest(&mut |t| &mut t.stations_ms, at);
                for mac in went {
                    u.probes.remove(mac);
                    if let Some(m) = u.room.remove(mac) {
                        if let Some(station) = u.host.station_id(m.ip) {
                            bridge.station_left(station);
                        }
                        u.host.remove_station(m.ip, now);
                        log(&format!(
                            "switch: {} left",
                            String::from_utf8_lossy(&m.name)
                        ));
                        refresh(u, &bridge, now);
                    }
                }
            }
            while let Some((src, n)) = u.radio.recv_ldn(&mut buf) {
                match u.room.answer(&buf[..n]) {
                    Ok((reply, joiner)) => {
                        u.radio.send_ldn(src, &reply);
                        if let Some(m) = u.room.add(src, &joiner.name) {
                            u.radio.neighbor(m.ip, &m.mac);
                            u.probes.add(m.clone(), now);
                            u.host.add_station(m.ip, m.mac, now, random());
                            log(&format!("switch: {} joined the room", joiner.name));
                            if let Ok(mut p) = shared.peer.lock() {
                                *p = Some(joiner.name);
                            }
                            refresh(u, &bridge, now);
                        }
                    }
                    Err(e) => log(&format!("switch: a join refused: {e}")),
                }
            }
            for m in u.probes.due(now) {
                u.radio.arp_probe(u.room.host_ip(), m.ip, m.mac);
            }
            while let Ok((n, from)) = u.radio.udp.recv_from(&mut buf) {
                let std::net::IpAddr::V4(ip) = from.ip() else {
                    continue;
                };
                trace.datagrams_in += 1;
                let (out, events) = u.host.receive(ip.octets(), &buf[..n], now);
                trace.datagrams_out += out.len();
                send(&u.radio, out);
                for e in &events {
                    if let Event::Note(n) = e {
                        log(&format!("switch: {n}"));
                    }
                }
                bridge.from_session(events, Some(&mut u.host), now);
            }
            for _ in 0..ticks.due(started.elapsed()) {
                trace.ticks += 1;
                let out = u.host.tick(now);
                trace.datagrams_out += out.len();
                send(&u.radio, out);
            }
        }
        bridge.tick(now, up.as_mut().map(|u| &mut u.host));
        for n in bridge.take_notes() {
            log(&format!("switch: {n}"));
        }
        if tracing && joined.is_none() && now >= next_trace {
            next_trace = now + 1000;
            let stations = up.as_ref().map(|u| u.host.trace()).unwrap_or_default();
            log(&format!("switch: trace {} | {stations}", trace.take()));
        }
        while let Some(p) = bridge.to_core() {
            trace.core_out(&p);
            if to_core.send(p).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    fn send(radio: &Radio, out: session::Out) {
        send_to(&radio.udp, out);
    }

    fn send_to(udp: &std::net::UdpSocket, out: session::Out) {
        for (ip, d) in out {
            let _ = udp.send_to(&d, std::net::SocketAddr::from((ip, pia::PORT)));
        }
    }
}

/// A Switch's room to join: the radio up as a station, a scan of the channels a Switch hosts
/// on, and the first FireRed or LeafGreen room heard that takes anyone. The radio and the
/// hearing stay with the room found, for the join.
#[cfg(target_os = "linux")]
fn find_room(
    config: &Config,
) -> Result<Option<(station::StationRadio, station::Hearing, ldn::Network)>, String> {
    use std::time::{Duration, Instant};
    let hearing = station::Hearing::start()?;
    let mut radio = station::StationRadio::up(&config.room_if)?;
    radio.scan(&CHANNELS)?;
    let at = Instant::now();
    while at.elapsed() < Duration::from_millis(SCAN_LISTEN_MS) {
        std::thread::sleep(Duration::from_millis(100));
        for f in hearing.take() {
            if let Ok(net) = ldn::Network::open(&config.keys, &f) {
                if net.joinable() && net.record().is_some() {
                    return Ok(Some((radio, hearing, net)));
                }
            }
        }
    }
    Ok(None)
}

/// What a joined room runs on: the radio, the Pia client, the game's side of the group, home
/// Wi-Fi paused for it, and the host's name.
#[cfg(target_os = "linux")]
type JoinedParts<'a> = (
    station::StationRadio,
    client::Client,
    bridge::Follow,
    Option<HomePaused<'a>>,
    String,
);

/// Joins a Switch's room: home Wi-Fi paused when it is on another channel, the network joined
/// and keyed, the join's authentication, and our address from the room's next advertisement.
#[cfg(target_os = "linux")]
fn join_room<'a>(
    config: &'a Config,
    mut radio: station::StationRadio,
    hearing: station::Hearing,
    mut net: ldn::Network,
    log: &Log,
) -> Result<JoinedParts<'a>, String> {
    use std::time::{Duration, Instant};
    let home = {
        let mut nl = nl::Nl::open()?;
        home_channel(
            radio::channel_of(&mut nl, &config.home_if),
            config.home_freq.as_ref().and_then(|f| f()),
        )
    };
    let paused = config
        .home_wifi
        .as_ref()
        .filter(|_| home.is_some_and(|c| c != net.channel))
        .map(|h| {
            h(true);
            HomePaused(h)
        });
    let key = net.radio_key(&config.keys);
    radio.associate(&net, &key)?;
    log("switch: associated with the Switch's room; asking to join");

    let mut buf = vec![0u8; 2048];
    let mut answered = Err("no answer".to_string());
    'tries: for attempt in 0..AUTH_TRIES {
        let seed = ldn::JoinSeed {
            random: random(),
            nonce: u64::from_le_bytes(random()),
            device: random(),
            sealed: attempt < AUTH_TRIES / 2,
        };
        radio.send_ldn(net.host, &net.request(&config.keys, &seed, JOIN_NAME));
        let at = Instant::now();
        while at.elapsed() < Duration::from_millis(AUTH_WAIT_MS) {
            while let Some((src, n)) = radio.recv_ldn(&mut buf) {
                if src != net.host {
                    continue;
                }
                answered = net.accepted(&config.keys, &seed, &buf[..n]);
                if answered.is_ok() {
                    break 'tries;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    answered.map_err(|e| format!("the join: {e}"))?;
    log("switch: the Switch's room took our join");

    let at = Instant::now();
    let guess = net.next_address().zip(net.host_member().map(|m| m.ip));
    let (ip, host_ip) = loop {
        if at.elapsed() > Duration::from_millis(ADDRESS_WAIT_MS) {
            // no advertisement heard while joined: the address the host gives out next
            let (ip, host_ip) = guess.ok_or("the room never listed us")?;
            log(&format!(
                "switch: no advertisement listed us; taking {}.{}.{}.{}",
                ip[0], ip[1], ip[2], ip[3]
            ));
            break (ip, host_ip);
        }
        std::thread::sleep(Duration::from_millis(50));
        let listed = hearing.take().into_iter().find_map(|f| {
            let n = ldn::Network::open(&config.keys, &f).ok()?;
            let ip = n.member(&radio.mac)?.ip;
            let host_ip = n.host_member()?.ip;
            (n.host == net.host).then_some((n, ip, host_ip))
        });
        if let Some((n, ip, host_ip)) = listed {
            net = n;
            break (ip, host_ip);
        }
    };
    drop(hearing);
    radio.address(ip, host_ip, &net.host);
    let beacon = ldn::beacon_of_record(&net.record().ok_or("no room record")?);
    let me = client::Station {
        ip,
        mac: radio.mac,
        host_ip,
        host_mac: net.host,
        id: 2 + u16::from_le_bytes(random()) % 0xfff0,
        name: JOIN_NAME.as_bytes().to_vec(),
    };
    let client = client::Client::new(
        pia::Keys::for_ssid(&net.ssid()),
        me,
        random(),
        u64::from_le_bytes(random()),
    );
    let follow = bridge::Follow::new(
        beacon,
        u16::from_le_bytes(random()) | 1,
        u16::from_le_bytes(random()) | 1,
    );
    let host_name = net
        .host_member()
        .map(|m| String::from_utf8_lossy(&m.name).into_owned())
        .unwrap_or_default();
    log(&format!(
        "switch: joined {host_name}'s room on channel {} as {}.{}.{}.{}",
        net.channel, ip[0], ip[1], ip[2], ip[3]
    ));
    Ok((radio, client, follow, paused, host_name))
}

/// What passed through the room in the last second, for [`Config::trace`].
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Trace {
    core_in: [usize; bridge::KINDS],
    core_out: [usize; bridge::KINDS],
    datagrams_in: usize,
    datagrams_out: usize,
    ticks: usize,
    advertise_ms: u128,
    stations_ms: u128,
    /// Frames from the game the same as the frame before: a child's adapter passes a repeat
    /// over, so a run of them is a run of silence to the child.
    host_repeats: usize,
    /// The game's latest frame, kept across seconds so a repeat is counted at a boundary too.
    last_host: Vec<u8>,
    /// The latest frame of a station's given to the game, kept across seconds.
    last_client: Vec<u8>,
    /// The second's distinct frames that carry something, each way, a few at most: a command
    /// sent once a second, such as a round of standby, shows here though it is never the latest.
    host_busy: Vec<String>,
    client_busy: Vec<String>,
}

/// Distinct busy frames kept a second, each way.
const BUSY_KEPT: usize = 6;

/// `p`'s frame as hex, past the packet's 12-byte head, up to 16 bytes.
fn frame_hex(p: &[u8]) -> String {
    let mut h = String::new();
    for b in p.iter().skip(12).take(16) {
        let _ = std::fmt::Write::write_fmt(&mut h, format_args!("{b:02x}"));
    }
    h
}

/// Keeps `p`'s frame in `kept` if anything past its `head` bytes is set and it is new.
fn keep_busy(kept: &mut Vec<String>, p: &[u8], head: usize) {
    if p.iter().skip(12 + head).all(|&b| b == 0) || kept.len() >= BUSY_KEPT {
        return;
    }
    let h = frame_hex(p);
    if !kept.contains(&h) {
        kept.push(h);
    }
}

/// The room's clock: a tick every GBA frame (59.73 Hz), counted from the room's start, so a
/// slow pass of its loop (a radio call that blocks) is made up rather than slowing the stream.
#[derive(Default)]
pub struct Ticks {
    done: u64,
}

impl Ticks {
    /// A GBA frame, in microseconds.
    pub const FRAME_US: u64 = 16_742;
    /// At most this many ticks at once after a stall; past it the clock skips ahead.
    pub const CATCH_UP: u64 = 4;

    /// How many ticks are due at `elapsed`.
    pub fn due(&mut self, elapsed: std::time::Duration) -> u64 {
        let target = elapsed.as_micros() as u64 / Self::FRAME_US;
        let due = target.saturating_sub(self.done);
        if due > Self::CATCH_UP {
            self.done = target;
            return Self::CATCH_UP;
        }
        self.done += due;
        due
    }
}

#[cfg(target_os = "linux")]
impl Trace {
    /// Keeps the longest a radio call has taken this second.
    fn slowest(
        &mut self,
        field: &mut dyn FnMut(&mut Trace) -> &mut u128,
        since: std::time::Instant,
    ) {
        let ms = since.elapsed().as_millis();
        let f = field(self);
        *f = (*f).max(ms);
    }

    fn core_in(&mut self, p: &[u8]) {
        if let Some(k) = bridge::kind_of(p) {
            self.core_in[k] += 1;
            if k == bridge::HOST_SEND as usize {
                if p == self.last_host {
                    self.host_repeats += 1;
                }
                self.last_host = p.to_vec();
                keep_busy(&mut self.host_busy, p, 4);
            }
        }
    }

    fn core_out(&mut self, p: &[u8]) {
        if let Some(k) = bridge::kind_of(p) {
            self.core_out[k] += 1;
            if k == bridge::CLIENT_SEND as usize {
                self.last_client = p.to_vec();
                keep_busy(&mut self.client_busy, p, 2);
            }
        }
    }

    /// The counts as one line, cleared: adapter packets by kind (broadcast, connect, ack, nack,
    /// disconnect, host data, client data, keep-alive, other) from and to the game, then
    /// datagrams from and to the stations.
    fn take(&mut self) -> String {
        let mut t = std::mem::take(self);
        self.last_host = std::mem::take(&mut t.last_host);
        self.last_client = std::mem::take(&mut t.last_client);
        let latest = frame_hex(&self.last_host);
        let client = frame_hex(&self.last_client);
        format!(
            "game sent {:?} ({} repeats, latest {latest}, busy {:?}) got {:?} (latest {client}, busy {:?}) datagrams in {} out {} ticks {} slowest advert {} ms stations {} ms",
            t.core_in,
            t.host_repeats,
            t.host_busy,
            t.core_out,
            t.client_busy,
            t.datagrams_in,
            t.datagrams_out,
            t.ticks,
            t.advertise_ms,
            t.stations_ms
        )
    }
}

/// What the room's log line says about home Wi-Fi: the handheld has one radio, so a home network
/// on another channel (any 5 GHz one) is paused while the room is open, or, with no way to pause
/// it, leaves the radio hopping between the two.
fn home_note(home: Option<u8>, channel: u8, paused: bool) -> String {
    match home {
        None => "home Wi-Fi not connected".into(),
        Some(c) if c == channel => format!("home Wi-Fi shares channel {c}"),
        Some(c) if paused => format!("home Wi-Fi on channel {c}, paused while the room is open"),
        Some(c) => format!("home Wi-Fi on channel {c}, which the room cannot share"),
    }
}

#[cfg(test)]
mod probe_tests {
    use super::{Probes, PROBE_KEEP_MS};

    fn member(last: u8) -> crate::ldn::Member {
        crate::ldn::Member {
            mac: [2, 0, 0, 0, 0, last],
            ip: [169, 254, 1, last],
            index: last,
            name: b"Koto".to_vec(),
        }
    }

    /// The times a Switch that joined at 0 is sent the room's address, up to `until`.
    fn sent(p: &mut Probes, until: u64) -> Vec<u64> {
        (0..=until).filter(|&t| !p.due(t).is_empty()).collect()
    }

    #[test]
    fn a_switch_is_sent_the_address_quickly_after_it_joins() {
        let mut p = Probes::default();
        p.add(member(2), 0);
        let first: Vec<u64> = sent(&mut p, 12_000);
        assert_eq!(first[0], 200, "a moment after the join");
        assert_eq!(first.len(), 12, "once a second for the first 12 s");
    }

    #[test]
    fn a_switch_keeps_being_sent_the_address_while_it_stays() {
        let mut p = Probes::default();
        p.add(member(2), 0);
        let times = sent(&mut p, 25 * 60_000);
        let later: Vec<&u64> = times.iter().filter(|&&t| t > 12_000).collect();
        assert!(later.windows(2).all(|w| w[1] - w[0] == PROBE_KEEP_MS));
        assert!(
            later.len() >= 24,
            "well past the 20 minutes a Switch keeps it"
        );
    }

    #[test]
    fn a_switch_that_left_is_sent_nothing() {
        let mut p = Probes::default();
        p.add(member(2), 0);
        p.add(member(3), 0);
        p.remove(member(2).mac);
        let due = p.due(200);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].mac, member(3).mac);
    }

    #[test]
    fn a_switch_joining_again_starts_over() {
        let mut p = Probes::default();
        p.add(member(2), 0);
        p.add(member(2), 30_000);
        assert_eq!(p.0.len(), 1);
        assert!(p.due(30_000).is_empty());
        assert_eq!(p.due(30_200).len(), 1);
    }
}

#[cfg(test)]
mod tick_tests {
    use super::Ticks;
    use std::time::Duration;

    fn at_ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// A tick each GBA frame; a pass of the loop that came late makes up what it missed, a
    /// few at a time, and a long stall skips ahead rather than flooding the Switch.
    #[test]
    fn ticks_keep_to_the_gba_frame_and_make_up_a_short_stall() {
        let mut t = Ticks::default();
        assert_eq!(t.due(at_ms(10)), 0);
        assert_eq!(t.due(at_ms(17)), 1);
        assert_eq!(t.due(at_ms(18)), 0);
        assert_eq!(t.due(at_ms(17 + 50)), 3, "three frames in 50 ms");
        assert_eq!(t.due(at_ms(1000)), Ticks::CATCH_UP, "a long stall");
        assert_eq!(t.due(at_ms(1000)), 0, "and then the clock is caught up");
        let mut total = 0;
        let mut t = Ticks::default();
        for ms in (0..=1000).step_by(2) {
            total += t.due(at_ms(ms));
        }
        assert_eq!(total, 59, "59.73 frames a second");
    }
}

#[cfg(test)]
mod home_tests {
    use super::{home_note, pauses_home, HomePaused, HomeWifi};

    /// On the RG35XX nl80211 names no frequency for home Wi-Fi, so wpa_supplicant's is used:
    /// without it a 5 GHz network read as not connected and was never paused.
    #[cfg(target_os = "linux")]
    #[test]
    fn home_wi_fi_channel_falls_back_to_the_frequency_the_system_reports() {
        use super::home_channel;
        assert_eq!(home_channel(Some(6), Some(5180)), Some(6));
        assert_eq!(home_channel(None, Some(5180)), Some(36));
        assert_eq!(home_channel(None, Some(2437)), Some(6));
        assert_eq!(home_channel(None, None), None);
    }
    use std::sync::{Arc, Mutex};

    /// Whatever ends the room, a closed link or a radio that would not start, brings paused home
    /// Wi-Fi back, once.
    #[test]
    fn a_room_closing_brings_paused_home_wi_fi_back() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = calls.clone();
        let hook: HomeWifi = Box::new(move |pause| seen.lock().unwrap().push(pause));
        hook(true);
        let paused = HomePaused(&hook);
        assert_eq!(*calls.lock().unwrap(), [true]);
        drop(paused);
        assert_eq!(*calls.lock().unwrap(), [true, false]);
    }

    #[test]
    fn the_room_log_says_whether_home_wi_fi_shares_its_channel() {
        assert_eq!(home_note(None, 6, false), "home Wi-Fi not connected");
        assert_eq!(home_note(Some(6), 6, false), "home Wi-Fi shares channel 6");
        assert_eq!(
            home_note(Some(36), 6, true),
            "home Wi-Fi on channel 36, paused while the room is open"
        );
        assert_eq!(
            home_note(Some(36), 6, false),
            "home Wi-Fi on channel 36, which the room cannot share"
        );
    }

    /// The room goes on home Wi-Fi's channel when a Switch looks there (1, 6, 11); any other,
    /// 5 GHz ones above all, cannot share the one radio with it, so home Wi-Fi pauses.
    #[test]
    fn home_wi_fi_pauses_only_off_the_channels_a_switch_looks_on() {
        for c in [1, 6, 11] {
            assert!(!pauses_home(Some(c)), "{c}");
        }
        for c in [2, 3, 13, 36, 149] {
            assert!(pauses_home(Some(c)), "{c}");
        }
        assert!(!pauses_home(None), "nothing to pause with home Wi-Fi off");
    }
}

#[cfg(all(test, target_os = "linux"))]
mod trace_tests {
    use super::*;

    /// A frame from the game the same as the one before it counts as a repeat, across the
    /// second's boundary too, and the latest frames each way are shown.
    #[test]
    fn a_trace_counts_the_games_repeated_frames() {
        let frame = |b: u8| {
            let mut p = bridge::MAGIC.to_vec();
            p.extend_from_slice(&bridge::HOST_SEND.to_be_bytes());
            p.extend_from_slice(&[0, 0, 0, 3, b, 0, 0]);
            p
        };
        let mut t = Trace::default();
        t.core_in(&frame(1));
        t.core_in(&frame(1));
        t.core_in(&frame(2));
        assert!(t.take().contains("(1 repeats, latest 020000, busy [])"));
        t.core_in(&frame(2));
        assert!(t.take().contains("(1 repeats, latest 020000, busy [])"));
        let mut client = bridge::MAGIC.to_vec();
        client.extend_from_slice(&bridge::CLIENT_SEND.to_be_bytes());
        client.extend_from_slice(&[0, 0, 0, 3, 0x21, 0x2f, 0x00]);
        t.core_out(&client);
        assert!(
            t.take().contains("(latest 212f00, busy [])"),
            "the child's frame to the game"
        );
    }

    /// Frames with nothing past their head are idle and left out of the busy ones; the rest
    /// show once each, a few a second at most.
    #[test]
    fn a_trace_lists_the_seconds_busy_frames() {
        let host = |b: &[u8]| {
            let mut p = bridge::MAGIC.to_vec();
            p.extend_from_slice(&bridge::HOST_SEND.to_be_bytes());
            p.extend_from_slice(&[0, 0, 0, b.len() as u8]);
            p.extend_from_slice(b);
            p
        };
        let mut t = Trace::default();
        t.core_in(&host(&[0x46, 0, 5, 0, 0, 0]));
        t.core_in(&host(&[0x46, 0, 5, 0, 0, 0x66]));
        t.core_in(&host(&[0x46, 0, 5, 0, 0, 0x66]));
        let line = t.take();
        assert!(line.contains("busy [\"460005000066\"]"), "{line}");
        for n in 0..10u8 {
            t.core_in(&host(&[0x46, 0, 5, 0, n + 1, 0]));
        }
        let line = t.take();
        assert_eq!(line.matches("4600050").count(), BUSY_KEPT + 1, "{line}");
    }
}
