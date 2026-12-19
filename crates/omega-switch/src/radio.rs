//! The handheld's second interface as an LDN room's access point: hidden, WPA2/CCMP with keys
//! installed straight from LDN's derivation (no 4-way handshake), advertised by vendor action
//! frames, joined by authentication frames on ethertype 0x88B7, and Pia over UDP.

use std::net::UdpSocket;
use std::os::fd::AsRawFd;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::ldn::{Room, ETH_P_LDN};
use crate::nl::{self, Nl};
use crate::pia;

pub(crate) const CCMP: u32 = 0x000f_ac04;
pub(crate) const PSK: u32 = 0x000f_ac02;
pub(crate) const RSN_IE: [u8; 22] = [
    0x30, 0x14, 0x01, 0x00, 0x00, 0x0f, 0xac, 0x04, 0x01, 0x00, 0x00, 0x0f, 0xac, 0x04, 0x01, 0x00,
    0x00, 0x0f, 0xac, 0x02, 0x0c, 0x00,
];
pub(crate) const IFTYPE_STATION: u32 = 2;
const IFTYPE_AP: u32 = 3;
const CMD_GET_INTERFACE: u8 = 5;

pub(crate) fn run(program: &str, args: &[&str]) {
    let _ = Command::new(program).args(args).output();
}

pub fn ifindex(ifname: &str) -> u32 {
    let name = std::ffi::CString::new(ifname).unwrap_or_default();
    unsafe { libc::if_nametoindex(name.as_ptr()) }
}

pub fn mac_of(ifname: &str) -> Option<[u8; 6]> {
    let text = std::fs::read_to_string(format!("/sys/class/net/{ifname}/address")).ok()?;
    let mut mac = [0u8; 6];
    let mut parts = text.trim().split(':');
    for b in &mut mac {
        *b = u8::from_str_radix(parts.next()?, 16).ok()?;
    }
    Some(mac)
}

/// An advertisement: a vendor action frame from the room's radio to everyone. The kernel (4.9)
/// lets an access point send one only under its own address as the BSSID; a Switch sends its
/// own under a broadcast BSSID.
fn advertisement_frame(mac: [u8; 6], body: &[u8]) -> Vec<u8> {
    let mut frame = vec![0xd0, 0x00, 0x00, 0x00];
    frame.extend_from_slice(&[0xff; 6]); // to everyone
    frame.extend_from_slice(&mac); // from the room's radio
    frame.extend_from_slice(&mac); // the BSSID
    frame.extend_from_slice(&[0, 0]);
    frame.extend_from_slice(body);
    frame
}

/// Where the ldnadv kernel module (kmod/) takes advertisements, when it is loaded.
const MODULE_PATH: &str = "/sys/module/ldnadv/parameters/frame";

/// Where the card keeps the module, under its root.
pub const MODULE_FILE: &str = "System/ldnadv.ko";

/// Loads the ldnadv module from `ko`, unless `sys` (its parameter) shows it is already in.
/// Without it a Switch does not see the room: its advertisements go out under the radio's own
/// BSSID, which a Switch ignores.
pub fn load_module(
    sys: &std::path::Path,
    ko: &std::path::Path,
    insmod: &str,
) -> Result<(), String> {
    if sys.exists() {
        return Ok(());
    }
    if !ko.is_file() {
        return Err(format!("{} is missing", ko.display()));
    }
    let out = std::process::Command::new(insmod)
        .arg(ko)
        .output()
        .map_err(|e| format!("{insmod}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{insmod} {}: {}",
            ko.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Loads the card's ldnadv module, as [`load_module`] does, into the running kernel.
pub fn load_advertiser(root: &std::path::Path) -> Result<(), String> {
    load_module(
        std::path::Path::new(MODULE_PATH),
        &root.join(MODULE_FILE),
        "insmod",
    )
}

/// The module's input, in hex: the channel's frequency (little-endian), then the frame, under a
/// broadcast BSSID as a Switch sends it.
fn module_write(mac: [u8; 6], channel: u8, body: &[u8]) -> String {
    let mut frame = advertisement_frame(mac, body);
    frame[16..22].copy_from_slice(&[0xff; 6]);
    let mut bytes = freq(channel).to_le_bytes().to_vec();
    bytes.extend(frame);
    bytes.iter().fold(String::new(), |mut hex, b| {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// One advertisement, on the room's channel: through the ldnadv module when it is loaded, else
/// through nl80211 under the radio's own BSSID. The driver holds each send for some 70 ms.
fn advertise(nl: &mut Nl, idx: u32, mac: [u8; 6], channel: u8, body: &[u8]) -> Result<(), String> {
    if std::path::Path::new(MODULE_PATH).exists() {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(MODULE_PATH)
            .map_err(|e| format!("{MODULE_PATH}: {e}"))?;
        return f
            .write_all(module_write(mac, channel, body).as_bytes())
            .map_err(|e| format!("{MODULE_PATH}: {e}"));
    }
    let mut p = nl::attr(nl::ATTR_IFINDEX, &idx.to_ne_bytes());
    p.extend(nl::attr(nl::ATTR_WIPHY_FREQ, &freq(channel).to_ne_bytes()));
    p.extend(nl::attr(nl::ATTR_DONT_WAIT_FOR_ACK, &[]));
    p.extend(nl::attr(nl::ATTR_FRAME, &advertisement_frame(mac, body)));
    nl.request(nl::CMD_FRAME, 0, &p).map(|_| ())
}

#[derive(Default)]
struct Advertising {
    body: Mutex<Vec<u8>>,
    stop: AtomicBool,
    slowest_ms: AtomicU64,
    failed: Mutex<Option<String>>,
}

/// The advertisement's thread: stopped, and waited for, when dropped.
pub struct Advertiser {
    shared: Arc<Advertising>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Advertiser {
    /// What goes out from the next advertisement on.
    pub fn set(&self, body: Vec<u8>) {
        if let Ok(mut b) = self.shared.body.lock() {
            *b = body;
        }
    }

    /// The longest an advertisement took since this was last asked, in milliseconds.
    pub fn take_slowest_ms(&self) -> u64 {
        self.shared.slowest_ms.swap(0, Ordering::Relaxed)
    }

    /// The last advertisement that failed, since this was last asked.
    pub fn take_error(&self) -> Option<String> {
        self.shared.failed.lock().ok()?.take()
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub(crate) fn freq(channel: u8) -> u32 {
    2407 + 5 * channel as u32
}

/// The channel a frequency in MHz is, on 2.4 GHz or 5 GHz.
pub fn channel_for(freq: u32) -> Option<u8> {
    match freq {
        2412..=2472 => Some(((freq - 2407) / 5) as u8),
        2484 => Some(14),
        5000..=5895 => Some(((freq - 5000) / 5) as u8),
        _ => None,
    }
}

/// The channel an interface is on, 2.4 GHz or 5 GHz, if it is on one at all.
pub fn channel_of(nl: &mut Nl, ifname: &str) -> Option<u8> {
    let replies = nl
        .request(
            CMD_GET_INTERFACE,
            0,
            &nl::attr(nl::ATTR_IFINDEX, &ifindex(ifname).to_ne_bytes()),
        )
        .ok()?;
    replies
        .iter()
        .flat_map(|r| nl::attrs(r))
        .find_map(|(k, v)| {
            let f = u32::from_ne_bytes(v.get(..4)?.try_into().ok()?);
            (k == nl::ATTR_WIPHY_FREQ).then(|| channel_for(f)).flatten()
        })
}

pub(crate) fn set_iftype(nl: &mut Nl, idx: u32, t: u32) -> Result<(), String> {
    let mut p = nl::attr(nl::ATTR_IFINDEX, &idx.to_ne_bytes());
    p.extend(nl::attr(nl::ATTR_IFTYPE, &t.to_ne_bytes()));
    nl.request(nl::CMD_SET_INTERFACE, 0, &p).map(|_| ())
}

pub(crate) fn mac_text(mac: &[u8; 6]) -> String {
    mac.iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":")
}

pub struct Radio {
    nl: Nl,
    ifname: String,
    idx: u32,
    pub mac: [u8; 6],
    channel: u8,
    radio_key: [u8; 16],
    ldn: i32,
    pub udp: UdpSocket,
    stations: Vec<[u8; 6]>,
}

impl Radio {
    /// The interface as the room's access point, addressed and keyed.
    pub fn up(ifname: &str, room: &Room) -> Result<Radio, String> {
        let udp = UdpSocket::bind(("0.0.0.0", pia::PORT))
            .map_err(|e| format!("port {}: {e}", pia::PORT))?;
        let mut nl = Nl::open()?;
        let idx = ifindex(ifname);
        let mac = mac_of(ifname).ok_or_else(|| format!("{ifname} has no address"))?;
        if idx == 0 {
            return Err(format!("no {ifname}"));
        }
        let ip = &room.members[0].ip;
        let ip_text = format!("{}.{}.{}.{}/24", ip[0], ip[1], ip[2], ip[3]);
        run("ip", &["link", "set", ifname, "down"]);
        set_iftype(&mut nl, idx, IFTYPE_AP)?;
        run("ip", &["link", "set", ifname, "up"]);

        let channel = room.channel;
        let mut head = vec![0x80, 0x00, 0x00, 0x00];
        head.extend_from_slice(&[0xff; 6]);
        head.extend_from_slice(&mac);
        head.extend_from_slice(&mac);
        head.extend_from_slice(&[0; 10]);
        head.extend_from_slice(&100u16.to_le_bytes());
        head.extend_from_slice(&0x0011u16.to_le_bytes()); // an access point, with privacy
        head.extend_from_slice(&[0, 0]); // the SSID hidden
        head.extend_from_slice(&[1, 8, 0x82, 0x84, 0x8b, 0x96, 0x0c, 0x12, 0x18, 0x24]);
        head.extend_from_slice(&[3, 1, channel]);
        let mut tail = RSN_IE.to_vec();
        tail.extend_from_slice(&[0x32, 4, 0x30, 0x48, 0x60, 0x6c]);
        let mut p = nl::attr(nl::ATTR_IFINDEX, &idx.to_ne_bytes());
        p.extend(nl::attr(nl::ATTR_BEACON_HEAD, &head));
        p.extend(nl::attr(nl::ATTR_BEACON_TAIL, &tail));
        p.extend(nl::attr(nl::ATTR_BEACON_INTERVAL, &100u32.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_DTIM_PERIOD, &1u32.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_SSID, room.ssid_text().as_bytes()));
        p.extend(nl::attr(nl::ATTR_HIDDEN_SSID, &1u32.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_AUTH_TYPE, &0u32.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_PRIVACY, &[]));
        p.extend(nl::attr(nl::ATTR_WPA_VERSIONS, &2u32.to_ne_bytes()));
        p.extend(nl::attr(
            nl::ATTR_CIPHER_SUITES_PAIRWISE,
            &CCMP.to_ne_bytes(),
        ));
        p.extend(nl::attr(nl::ATTR_CIPHER_SUITE_GROUP, &CCMP.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_AKM_SUITES, &PSK.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_WIPHY_FREQ, &freq(channel).to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_WIPHY_CHANNEL_TYPE, &0u32.to_ne_bytes()));
        if let Err(e) = nl.request(nl::CMD_START_AP, 0, &p) {
            let _ = set_iftype(&mut nl, idx, IFTYPE_STATION);
            run("ip", &["link", "set", ifname, "down"]);
            return Err(format!(
                "the access point would not start on channel {channel}: {e}"
            ));
        }
        run("ip", &["addr", "add", &ip_text, "dev", ifname]);

        let ldn = packet_socket(idx, ETH_P_LDN);
        // From here a failure drops the radio, which takes the access point down again.
        let mut radio = Radio {
            nl,
            ifname: ifname.to_string(),
            idx,
            mac,
            channel,
            radio_key: room.radio_key(),
            ldn,
            udp,
            stations: Vec::new(),
        };
        let name = std::ffi::CString::new(ifname).unwrap_or_default();
        let bound = unsafe {
            libc::setsockopt(
                radio.udp.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_BINDTODEVICE,
                name.as_ptr() as *const libc::c_void,
                name.as_bytes_with_nul().len() as u32,
            )
        };
        if bound != 0 || radio.ldn < 0 {
            return Err(format!(
                "{ifname}'s sockets: {}",
                std::io::Error::last_os_error()
            ));
        }
        radio.udp.set_nonblocking(true).map_err(|e| e.to_string())?;
        let key = radio.radio_key;
        radio.new_key(None, 1, &key)?;
        let mut sk = nl::attr(nl::ATTR_IFINDEX, &idx.to_ne_bytes());
        sk.extend(nl::attr(nl::ATTR_KEY_IDX, &[1]));
        sk.extend(nl::attr(nl::ATTR_KEY_DEFAULT, &[]));
        radio.nl.request(nl::CMD_SET_KEY, 0, &sk)?;
        Ok(radio)
    }

    fn new_key(&mut self, mac: Option<&[u8; 6]>, index: u8, key: &[u8; 16]) -> Result<(), String> {
        let mut p = nl::attr(nl::ATTR_IFINDEX, &self.idx.to_ne_bytes());
        p.extend(nl::attr(nl::ATTR_KEY_DATA, key));
        p.extend(nl::attr(nl::ATTR_KEY_IDX, &[index]));
        p.extend(nl::attr(nl::ATTR_KEY_CIPHER, &CCMP.to_ne_bytes()));
        if let Some(m) = mac {
            p.extend(nl::attr(nl::ATTR_MAC, m));
            p.extend(nl::attr(nl::ATTR_KEY_TYPE, &1u32.to_ne_bytes()));
        } else {
            p.extend(nl::attr(nl::ATTR_KEY_TYPE, &0u32.to_ne_bytes()));
        }
        self.nl.request(nl::CMD_NEW_KEY, 0, &p).map(|_| ())
    }

    /// One advertisement, broadcast.
    /// The room's advertisement, sent every `every_ms` from a thread of its own with its own
    /// nl80211 socket: on the RG35XX's driver an action frame's request blocks for 70 ms or
    /// more, which on the room's own thread held up the stream to its Switches.
    pub fn advertiser(&self, body: Vec<u8>, every_ms: u64) -> Result<Advertiser, String> {
        let mut nl = Nl::open()?;
        let (idx, mac, channel) = (self.idx, self.mac, self.channel);
        let shared = Arc::new(Advertising {
            body: Mutex::new(body),
            ..Advertising::default()
        });
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("switch-advert".into())
            .spawn(move || {
                while !s.stop.load(Ordering::Acquire) {
                    let at = std::time::Instant::now();
                    let body = s.body.lock().map(|b| b.clone()).unwrap_or_default();
                    let sent = advertise(&mut nl, idx, mac, channel, &body);
                    s.slowest_ms
                        .fetch_max(at.elapsed().as_millis() as u64, Ordering::Relaxed);
                    if let (Err(e), Ok(mut f)) = (sent, s.failed.lock()) {
                        *f = Some(e);
                    }
                    // One every `every_ms`, as a Switch sends them: the send's own time counts.
                    let period = std::time::Duration::from_millis(every_ms);
                    std::thread::sleep(period.saturating_sub(at.elapsed()));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Advertiser {
            shared,
            thread: Some(thread),
        })
    }

    /// The radios associated now: those new since the last call (keyed as they come) and
    /// those gone.
    pub fn stations(&mut self) -> (Vec<[u8; 6]>, Vec<[u8; 6]>) {
        let mut now = Vec::new();
        let dump = nl::attr(nl::ATTR_IFINDEX, &self.idx.to_ne_bytes());
        if let Ok(replies) = self.nl.request(nl::CMD_GET_STATION, nl::NLM_F_DUMP, &dump) {
            for r in &replies {
                for (k, v) in nl::attrs(r) {
                    if let (nl::ATTR_MAC, Ok(m)) = (k, <[u8; 6]>::try_from(v)) {
                        now.push(m);
                    }
                }
            }
        } else {
            return (Vec::new(), Vec::new());
        }
        let came: Vec<[u8; 6]> = now
            .iter()
            .filter(|m| !self.stations.contains(m))
            .copied()
            .collect();
        let went: Vec<[u8; 6]> = self
            .stations
            .iter()
            .filter(|m| !now.contains(m))
            .copied()
            .collect();
        let key = self.radio_key;
        for m in &came {
            let _ = self.new_key(Some(m), 0, &key);
        }
        self.stations = now;
        (came, went)
    }

    /// A frame on ethertype 0x88B7: the sender and its payload.
    pub fn recv_ldn(&mut self, buf: &mut [u8]) -> Option<([u8; 6], usize)> {
        let n = unsafe {
            libc::recv(
                self.ldn,
                buf.as_mut_ptr() as *mut libc::c_void,
                buf.len(),
                0,
            )
        };
        if n <= 14 {
            return None;
        }
        let src: [u8; 6] = buf[6..12].try_into().ok()?;
        buf.copy_within(14..n as usize, 0);
        Some((src, n as usize - 14))
    }

    pub fn send_ldn(&mut self, to: [u8; 6], payload: &[u8]) {
        let mut out = to.to_vec();
        out.extend_from_slice(&self.mac);
        out.extend_from_slice(&ETH_P_LDN.to_be_bytes());
        out.extend_from_slice(payload);
        unsafe { libc::send(self.ldn, out.as_ptr() as *const libc::c_void, out.len(), 0) };
    }

    /// Asks a station for its address, which teaches it ours: a Switch asks for the room's
    /// address at a group address the access point does not pass on, so it learns it only
    /// from the room's own request.
    pub fn arp_probe(&mut self, ours: [u8; 4], theirs: [u8; 4], mac: [u8; 6]) {
        let out = arp_request(self.mac, ours, mac, theirs);
        unsafe { libc::send(self.ldn, out.as_ptr() as *const libc::c_void, out.len(), 0) };
    }

    /// A station's address, written into the neighbor table so the first datagram to it need
    /// not wait for an ARP answer.
    pub fn neighbor(&self, ip: [u8; 4], mac: &[u8; 6]) {
        let ip = format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
        run("arp", &["-i", &self.ifname, "-s", &ip, &mac_text(mac)]);
    }
}

impl Drop for Radio {
    fn drop(&mut self) {
        let _ = self.nl.request(
            nl::CMD_STOP_AP,
            0,
            &nl::attr(nl::ATTR_IFINDEX, &self.idx.to_ne_bytes()),
        );
        unsafe { libc::close(self.ldn) };
        run("ip", &["addr", "flush", "dev", &self.ifname]);
        run("ip", &["link", "set", &self.ifname, "down"]);
        let _ = set_iftype(&mut self.nl, self.idx, IFTYPE_STATION);
    }
}

/// An ARP request, sent straight to the station it asks about.
pub(crate) fn arp_request(from: [u8; 6], ours: [u8; 4], to: [u8; 6], theirs: [u8; 4]) -> Vec<u8> {
    let mut f = to.to_vec();
    f.extend_from_slice(&from);
    f.extend_from_slice(&[0x08, 0x06]); // ARP
    f.extend_from_slice(&[0, 1, 0x08, 0, 6, 4, 0, 1]); // Ethernet, IPv4, a request
    f.extend_from_slice(&from);
    f.extend_from_slice(&ours);
    f.extend_from_slice(&[0; 6]);
    f.extend_from_slice(&theirs);
    f
}

pub(crate) fn packet_socket(ifindex: u32, proto: u16) -> i32 {
    let fd = unsafe {
        libc::socket(
            libc::AF_PACKET,
            libc::SOCK_RAW | libc::SOCK_NONBLOCK,
            proto.to_be() as i32,
        )
    };
    if fd < 0 {
        return fd;
    }
    let mut sll: libc::sockaddr_ll = unsafe { std::mem::zeroed() };
    sll.sll_family = libc::AF_PACKET as u16;
    sll.sll_protocol = proto.to_be();
    sll.sll_ifindex = ifindex as i32;
    let bound = unsafe {
        libc::bind(
            fd,
            &sll as *const _ as *const libc::sockaddr,
            std::mem::size_of::<libc::sockaddr_ll>() as u32,
        )
    };
    if bound != 0 {
        unsafe { libc::close(fd) };
        return -1;
    }
    fd
}

#[cfg(test)]
mod module_tests {
    use super::load_module;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ldnadv-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_loaded_module_is_left_alone() {
        let dir = scratch("loaded");
        std::fs::write(dir.join("frame"), "").unwrap();
        // no insmod by that name: running it would fail
        let r = load_module(
            &dir.join("frame"),
            &dir.join("missing.ko"),
            "no-such-insmod",
        );
        assert_eq!(r, Ok(()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_module_file_is_reported() {
        let dir = scratch("missing");
        let r = load_module(&dir.join("frame"), &dir.join("ldnadv.ko"), "true");
        assert!(r.unwrap_err().contains("missing"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_module_is_loaded_and_a_refusal_reported() {
        let dir = scratch("load");
        std::fs::write(dir.join("ldnadv.ko"), "").unwrap();
        assert_eq!(
            load_module(&dir.join("frame"), &dir.join("ldnadv.ko"), "true"),
            Ok(())
        );
        let r = load_module(&dir.join("frame"), &dir.join("ldnadv.ko"), "false");
        assert!(r.unwrap_err().starts_with("false "));
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    /// The advertisement goes to everyone, from the room's radio.
    #[test]
    fn an_advertisement_is_an_action_frame_to_everyone() {
        let f = super::advertisement_frame([1, 2, 3, 4, 5, 6], &[0x7f, 9]);
        assert_eq!(&f[..4], &[0xd0, 0, 0, 0], "an action frame");
        assert_eq!(&f[4..10], &[0xff; 6]);
        assert_eq!(&f[10..16], &[1, 2, 3, 4, 5, 6]);
        assert_eq!(
            &f[16..22],
            &[1, 2, 3, 4, 5, 6],
            "its own address as the BSSID"
        );
        assert_eq!(&f[24..], &[0x7f, 9]);
    }

    #[test]
    fn an_arp_probe_asks_the_station_for_its_address_from_ours() {
        let f = super::arp_request([1; 6], [169, 254, 9, 1], [2; 6], [169, 254, 9, 2]);
        assert_eq!(f.len(), 42);
        assert_eq!(&f[..6], &[2; 6], "straight to the station");
        assert_eq!(&f[12..14], &[0x08, 0x06]);
        assert_eq!(&f[20..22], &[0, 1], "a request");
        assert_eq!(&f[22..32], &[1, 1, 1, 1, 1, 1, 169, 254, 9, 1], "from us");
        assert_eq!(&f[38..42], &[169, 254, 9, 2], "asking for the station");
    }

    #[test]
    fn the_module_takes_the_frequency_then_the_frame_under_a_broadcast_bssid() {
        let w = super::module_write([1, 2, 3, 4, 5, 6], 6, &[0x7f, 0, 0x22, 0xaa]);
        assert_eq!(&w[..8], "85090000", "2437 MHz, little-endian");
        assert_eq!(&w[8..10], "d0", "an action frame");
        assert_eq!(&w[28..40], "010203040506", "from the room's radio");
        assert_eq!(
            &w[40..52],
            "ffffffffffff",
            "a broadcast BSSID, as a Switch sends it"
        );
        assert_eq!(&w[56..], "7f0022aa");
    }

    use super::channel_for;

    #[test]
    fn a_frequency_names_its_channel_on_either_band() {
        assert_eq!(channel_for(2412), Some(1));
        assert_eq!(channel_for(2437), Some(6));
        assert_eq!(channel_for(2462), Some(11));
        assert_eq!(channel_for(2484), Some(14));
        // home Wi-Fi on 5 GHz is a channel the room cannot share, not no channel at all
        assert_eq!(channel_for(5180), Some(36));
        assert_eq!(channel_for(5745), Some(149));
        assert_eq!(channel_for(0), None);
        assert_eq!(channel_for(60480), None);
    }
}
