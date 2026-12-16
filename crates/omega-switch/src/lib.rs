//! Switch Local: a Gen 3 Pokémon game on the handheld leads a wireless-adapter group that a
//! Nintendo Switch nearby, running FireRed or LeafGreen, joins over its local wireless (LDN).
//!
//! The handheld hosts the LDN room from its second Wi-Fi interface and speaks Pia to the Switch;
//! the game's adapter packets (gpSP's "RFU1" netpackets) pass through [`bridge`]. The console
//! keys LDN needs come from the player's own `prod.keys`.

pub mod bridge;
pub mod keys;
pub mod ldn;
#[cfg(target_os = "linux")]
mod nl;
pub mod pia;
#[cfg(target_os = "linux")]
mod radio;
pub mod session;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub use keys::{Keys, KeysError};

/// Where the room's notes go.
pub type Log = Box<dyn Fn(&str) + Send>;

pub struct Config {
    pub keys: Keys,
    /// The interface the room is hosted from.
    pub room_if: String,
    /// The interface home Wi-Fi uses: the room goes on its channel, the radio having one.
    pub home_if: String,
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
    const POLL_MS: u64 = 100;
    const TICK_MS: u64 = 16;
    /// The channels a Switch looks for rooms on.
    const CHANNELS: [u8; 3] = [1, 6, 11];

    struct Up {
        room: Room,
        radio: Radio,
        host: Host,
        nonce: u32,
        advert: Vec<u8>,
    }

    let started = Instant::now();
    let ms = || started.elapsed().as_millis() as u64;
    let mut bridge = Bridge::new();
    let mut up: Option<Up> = None;
    let (mut next_advert, mut next_poll, mut next_tick) = (0, 0, 0);
    let mut buf = vec![0u8; 2048];

    /// The room's name and application data, from the game's broadcast.
    fn room_record(b: &Bridge, players: usize) -> Option<(String, Vec<u8>)> {
        let beacon = b.beacon()?;
        let mut n = name_text(&beacon[16..24]);
        if n.is_empty() {
            n = "GBA".into();
        }
        let rec = record_of_beacon(beacon, 0x7c21, b.has_client());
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
    }

    while !shared.stop.load(Ordering::Acquire) {
        let now = ms();
        while let Ok(p) = from_core.try_recv() {
            bridge.from_core(&p, up.as_mut().map(|u| &mut u.host), now);
        }

        if up.is_none() {
            if let Some((n, app)) = room_record(&bridge, 1) {
                bridge.take_beacon_changed();
                let name = n;
                let mut nl = match nl::Nl::open() {
                    Ok(nl) => nl,
                    Err(e) => return log(&format!("switch: no nl80211: {e}")),
                };
                let home = radio::channel_of(&mut nl, &config.home_if);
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
                log(&format!(
                    "switch: room \"{name}\" open on channel {channel} ({})",
                    home_note(home, channel)
                ));
                shared.open.store(true, Ordering::Release);
                up = Some(Up {
                    room,
                    radio,
                    host,
                    nonce,
                    advert,
                });
            }
        }

        if let Some(u) = up.as_mut() {
            if bridge.take_beacon_changed() {
                refresh(u, &bridge, now);
            }
            if now >= next_advert {
                next_advert = now + ADVERTISE_MS;
                if let Err(e) = u.radio.advertise(&u.advert) {
                    log(&format!("switch: advertisement: {e}"));
                }
            }
            if now >= next_poll {
                next_poll = now + POLL_MS;
                let (_, went) = u.radio.stations();
                for mac in went {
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
            while let Ok((n, from)) = u.radio.udp.recv_from(&mut buf) {
                let std::net::IpAddr::V4(ip) = from.ip() else {
                    continue;
                };
                let (out, events) = u.host.receive(ip.octets(), &buf[..n], now);
                send(&u.radio, out);
                for e in &events {
                    if let Event::Note(n) = e {
                        log(&format!("switch: {n}"));
                    }
                }
                bridge.from_session(events);
            }
            if now >= next_tick {
                next_tick = now + TICK_MS;
                let out = u.host.tick(now);
                send(&u.radio, out);
            }
        }
        bridge.tick(now);
        while let Some(p) = bridge.to_core() {
            if to_core.send(p).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    fn send(radio: &Radio, out: session::Out) {
        for (ip, d) in out {
            let _ = radio
                .udp
                .send_to(&d, std::net::SocketAddr::from((ip, pia::PORT)));
        }
    }
}

/// What the room's log line says about home Wi-Fi: the handheld has one radio, so a home network
/// on another channel (any 5 GHz one) leaves it hopping between the two.
fn home_note(home: Option<u8>, channel: u8) -> String {
    match home {
        None => "home Wi-Fi not connected".into(),
        Some(c) if c == channel => format!("home Wi-Fi shares channel {c}"),
        Some(c) => format!("home Wi-Fi on channel {c}, which the room cannot share"),
    }
}

#[cfg(test)]
mod home_tests {
    use super::home_note;

    #[test]
    fn the_room_log_says_whether_home_wi_fi_shares_its_channel() {
        assert_eq!(home_note(None, 6), "home Wi-Fi not connected");
        assert_eq!(home_note(Some(6), 6), "home Wi-Fi shares channel 6");
        assert_eq!(
            home_note(Some(36), 6),
            "home Wi-Fi on channel 36, which the room cannot share"
        );
    }
}
