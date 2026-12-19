//! The handheld's second interface as a station of a Switch's room: hearing the Switch's
//! advertisements through the ldnadv module, joining its hidden WPA2 network with the key LDN
//! derives (no 4-way handshake, as a Switch joins ours), the join's authentication on
//! ethertype 0x88B7, and Pia over UDP.

use std::net::UdpSocket;
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

use crate::ldn::{Network, ETH_P_LDN};
use crate::nl::{self, Nl};
use crate::pia;
use crate::radio::{
    freq, ifindex, mac_of, mac_text, packet_socket, run, set_iftype, CCMP, IFTYPE_STATION, PSK,
    RSN_IE,
};

/// Where the ldnadv module takes the driver's action table to hear through, and gives what it
/// heard.
const HEAR_PATH: &str = "/sys/module/ldnadv/parameters/hear";
const HEARD_PATH: &str = "/sys/module/ldnadv/parameters/heard";
/// Frames read at most at once: the module keeps eight.
const HEARD_READS: usize = 16;
/// The driver surveys the channel before it joins: 4.5 s seen.
const ASSOCIATE_MS: u64 = 12_000;
const CONNECT_TRIES: u32 = 3;

/// 8821cs's action table in a /proc/kallsyms text: the address of `OnAction_tbl` in the
/// module's own symbols.
pub fn action_table(kallsyms: &str) -> Option<u64> {
    kallsyms.lines().find_map(|l| {
        let mut f = l.split_whitespace();
        let (addr, _, name, module) = (f.next()?, f.next()?, f.next()?, f.next());
        (name == "OnAction_tbl" && module == Some("[8821cs]"))
            .then(|| u64::from_str_radix(addr, 16).ok())
            .flatten()
            .filter(|&a| a != 0)
    })
}

/// A frame as the module gives it: hex, a newline after. Empty when it has none.
pub fn frame_of_hex(text: &str) -> Option<Vec<u8>> {
    let t = text.trim();
    if t.is_empty() || !t.len().is_multiple_of(2) {
        return None;
    }
    (0..t.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(t.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Hearing the Switch's advertisements while held: the module's handler in the driver's
/// action table, the driver's own back when dropped.
pub struct Hearing(());

impl Hearing {
    pub fn start() -> Result<Hearing, String> {
        if !std::path::Path::new(HEAR_PATH).exists() {
            return Err("the ldnadv module loaded is one that cannot hear".into());
        }
        let syms =
            std::fs::read_to_string("/proc/kallsyms").map_err(|e| format!("kallsyms: {e}"))?;
        let table = action_table(&syms).ok_or("no OnAction_tbl in kallsyms")?;
        std::fs::write(HEAR_PATH, format!("{table:#x}"))
            .map_err(|e| format!("{HEAR_PATH}: {e}"))?;
        Ok(Hearing(()))
    }

    /// The advertisements heard since the last call, oldest first.
    pub fn take(&self) -> Vec<Vec<u8>> {
        (0..HEARD_READS)
            .map_while(|_| frame_of_hex(&std::fs::read_to_string(HEARD_PATH).ok()?))
            .collect()
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        let _ = std::fs::write(HEAR_PATH, "0");
    }
}

/// The interface as a station: up, unjoined, with its sockets.
pub struct StationRadio {
    nl: Nl,
    ifname: String,
    idx: u32,
    pub mac: [u8; 6],
    ldn: i32,
    pub udp: UdpSocket,
    host: Option<[u8; 6]>,
}

impl StationRadio {
    pub fn up(ifname: &str) -> Result<StationRadio, String> {
        let mut nl = Nl::open()?;
        let idx = ifindex(ifname);
        if idx == 0 {
            return Err(format!("no {ifname}"));
        }
        let mac = mac_of(ifname).ok_or_else(|| format!("{ifname} has no address"))?;
        run("ip", &["link", "set", ifname, "down"]);
        set_iftype(&mut nl, idx, IFTYPE_STATION)?;
        run("ip", &["link", "set", ifname, "up"]);
        let udp = UdpSocket::bind(("0.0.0.0", pia::PORT))
            .map_err(|e| format!("port {}: {e}", pia::PORT))?;
        let ldn = packet_socket(idx, ETH_P_LDN);
        let m = StationRadio {
            nl,
            ifname: ifname.to_string(),
            idx,
            mac,
            ldn,
            udp,
            host: None,
        };
        let name = std::ffi::CString::new(ifname).unwrap_or_default();
        let bound = unsafe {
            libc::setsockopt(
                m.udp.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_BINDTODEVICE,
                name.as_ptr() as *const libc::c_void,
                name.as_bytes_with_nul().len() as u32,
            )
        };
        if bound != 0 || m.ldn < 0 {
            return Err(format!(
                "{ifname}'s sockets: {}",
                std::io::Error::last_os_error()
            ));
        }
        m.udp.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(m)
    }

    /// A scan of the channels a Switch hosts on, so the radio visits them and hears the rooms'
    /// advertisements. It returns once the driver has started it.
    pub fn scan(&mut self, channels: &[u8]) -> Result<(), String> {
        let freqs: Vec<u8> = channels
            .iter()
            .enumerate()
            .flat_map(|(i, &c)| nl::attr(i as u16 + 1, &freq(c).to_ne_bytes()))
            .collect();
        let mut p = nl::attr(nl::ATTR_IFINDEX, &self.idx.to_ne_bytes());
        p.extend(nl::attr(nl::ATTR_SCAN_FREQUENCIES, &freqs));
        p.extend(nl::attr(nl::ATTR_SCAN_SSIDS, &nl::attr(1, &[])));
        self.nl.request(nl::CMD_TRIGGER_SCAN, 0, &p).map(|_| ())
    }

    /// Joins the room's hidden network on its channel and installs its key, as a Switch does:
    /// pairwise and group, the same key, with no handshake.
    pub fn associate(&mut self, net: &Network, key: &[u8; 16]) -> Result<(), String> {
        let mut p = nl::attr(nl::ATTR_IFINDEX, &self.idx.to_ne_bytes());
        p.extend(nl::attr(nl::ATTR_SSID, net.ssid_text().as_bytes()));
        p.extend(nl::attr(nl::ATTR_MAC, &net.host));
        p.extend(nl::attr(
            nl::ATTR_WIPHY_FREQ,
            &freq(net.channel).to_ne_bytes(),
        ));
        p.extend(nl::attr(nl::ATTR_AUTH_TYPE, &0u32.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_PRIVACY, &[]));
        p.extend(nl::attr(nl::ATTR_WPA_VERSIONS, &2u32.to_ne_bytes()));
        p.extend(nl::attr(
            nl::ATTR_CIPHER_SUITES_PAIRWISE,
            &CCMP.to_ne_bytes(),
        ));
        p.extend(nl::attr(nl::ATTR_CIPHER_SUITE_GROUP, &CCMP.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_AKM_SUITES, &PSK.to_ne_bytes()));
        p.extend(nl::attr(nl::ATTR_IE, &RSN_IE));
        // turned away while the driver still finishes the scan that found the room
        let mut tries = 0;
        while let Err(e) = self.nl.request(nl::CMD_CONNECT, 0, &p) {
            tries += 1;
            if tries >= CONNECT_TRIES {
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(1000));
        }
        self.host = Some(net.host);
        let at = Instant::now();
        while !self.associated() {
            if at.elapsed() > Duration::from_millis(ASSOCIATE_MS) {
                return Err(format!(
                    "no association with {} on channel {}",
                    mac_text(&net.host),
                    net.channel
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.new_key(Some(&net.host), 0, key)?;
        self.new_key(None, 1, key)?;
        // the driver may open its port on the keys alone: refusing this is no failure
        let mut flags = Vec::new();
        flags.extend_from_slice(&(1u32 << 1).to_ne_bytes());
        flags.extend_from_slice(&(1u32 << 1).to_ne_bytes());
        let mut sp = nl::attr(nl::ATTR_IFINDEX, &self.idx.to_ne_bytes());
        sp.extend(nl::attr(nl::ATTR_MAC, &net.host));
        sp.extend(nl::attr(nl::ATTR_STA_FLAGS2, &flags));
        let _ = self.nl.request(nl::CMD_SET_STATION, 0, &sp);
        Ok(())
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

    /// Whether the room's host is still our access point.
    pub fn associated(&mut self) -> bool {
        // The driver lists no station in a station's dump: the link's carrier says it instead,
        // up on association and down when the access point lets us go.
        self.host.is_some()
            && std::fs::read_to_string(format!("/sys/class/net/{}/carrier", self.ifname))
                .is_ok_and(|c| c.trim() == "1")
    }

    /// Our address in the room, and the host's, written into the neighbor table: a Switch
    /// that does not answer ARP is still reached.
    pub fn address(&self, ip: [u8; 4], host_ip: [u8; 4], host_mac: &[u8; 6]) {
        let text = |ip: [u8; 4]| format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
        run(
            "ip",
            &[
                "addr",
                "add",
                &format!("{}/24", text(ip)),
                "dev",
                &self.ifname,
            ],
        );
        run(
            "arp",
            &[
                "-i",
                &self.ifname,
                "-s",
                &text(host_ip),
                &mac_text(host_mac),
            ],
        );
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
}

impl Drop for StationRadio {
    fn drop(&mut self) {
        if self.host.is_some() {
            let mut p = nl::attr(nl::ATTR_IFINDEX, &self.idx.to_ne_bytes());
            p.extend(nl::attr(nl::ATTR_REASON_CODE, &3u16.to_ne_bytes()));
            let _ = self.nl.request(nl::CMD_DISCONNECT, 0, &p);
        }
        unsafe { libc::close(self.ldn) };
        run("ip", &["addr", "flush", "dev", &self.ifname]);
        run("ip", &["link", "set", &self.ifname, "down"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_action_table_is_the_wifi_modules_own() {
        let syms = "ffffff8000080000 T _text\n\
                    ffffff8000aa0000 d OnAction_tbl\t[other]\n\
                    ffffff8000be1a68 d OnAction_tbl\t[8821cs]\n";
        assert_eq!(action_table(syms), Some(0xffff_ff80_00be_1a68));
        assert_eq!(
            action_table("0000000000000000 d OnAction_tbl\t[8821cs]\n"),
            None
        );
        assert_eq!(action_table(""), None);
    }

    #[test]
    fn a_heard_frame_is_read_from_its_hex() {
        assert_eq!(frame_of_hex("d0007f\n"), Some(vec![0xd0, 0x00, 0x7f]));
        assert_eq!(frame_of_hex("\n"), None, "nothing heard");
        assert_eq!(frame_of_hex("d0z0\n"), None);
        assert_eq!(frame_of_hex("d00\n"), None);
    }
}
