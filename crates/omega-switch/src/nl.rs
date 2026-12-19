//! A minimal nl80211 client over generic netlink: enough to make an interface an access point,
//! install its keys, list its stations and send action frames.

use std::io::Error;

const NETLINK_GENERIC: i32 = 16;
const GENL_ID_CTRL: u16 = 0x10;
const CTRL_CMD_GETFAMILY: u8 = 3;
const CTRL_ATTR_FAMILY_ID: u16 = 1;
const CTRL_ATTR_FAMILY_NAME: u16 = 2;
const NLM_F_REQUEST: u16 = 1;
const NLM_F_ACK: u16 = 4;
const NLMSG_ERROR: u16 = 2;
const NLMSG_DONE: u16 = 3;

pub const CMD_SET_INTERFACE: u8 = 6;
pub const CMD_FRAME: u8 = 59;
pub const ATTR_FRAME: u16 = 51;
pub const ATTR_DONT_WAIT_FOR_ACK: u16 = 142;
pub const CMD_START_AP: u8 = 15;
pub const CMD_STOP_AP: u8 = 16;
pub const ATTR_BEACON_INTERVAL: u16 = 12;
pub const ATTR_DTIM_PERIOD: u16 = 13;
pub const ATTR_BEACON_HEAD: u16 = 14;
pub const ATTR_BEACON_TAIL: u16 = 15;
pub const ATTR_SSID: u16 = 52;
pub const ATTR_AUTH_TYPE: u16 = 53;
pub const ATTR_HIDDEN_SSID: u16 = 126;
pub const ATTR_MAC: u16 = 6;
pub const ATTR_KEY_DATA: u16 = 7;
pub const ATTR_KEY_IDX: u16 = 8;
pub const ATTR_KEY_CIPHER: u16 = 9;
pub const ATTR_KEY_DEFAULT: u16 = 11;
pub const ATTR_KEY_TYPE: u16 = 55;
pub const ATTR_PRIVACY: u16 = 70;
pub const ATTR_CIPHER_SUITES_PAIRWISE: u16 = 73;
pub const ATTR_CIPHER_SUITE_GROUP: u16 = 74;
pub const ATTR_WPA_VERSIONS: u16 = 75;
pub const ATTR_AKM_SUITES: u16 = 76;
pub const CMD_SET_KEY: u8 = 10;
pub const CMD_NEW_KEY: u8 = 11;
pub const CMD_GET_STATION: u8 = 17;
pub const NLM_F_DUMP: u16 = 0x300;
pub const ATTR_IFINDEX: u16 = 3;
pub const ATTR_IFTYPE: u16 = 5;
pub const ATTR_WIPHY_FREQ: u16 = 38;
pub const ATTR_WIPHY_CHANNEL_TYPE: u16 = 39;
pub const CMD_SET_STATION: u8 = 18;
pub const CMD_TRIGGER_SCAN: u8 = 33;
pub const CMD_CONNECT: u8 = 46;
pub const CMD_DISCONNECT: u8 = 48;
pub const ATTR_IE: u16 = 42;
pub const ATTR_SCAN_FREQUENCIES: u16 = 44;
pub const ATTR_SCAN_SSIDS: u16 = 45;
pub const ATTR_REASON_CODE: u16 = 54;
pub const ATTR_STA_FLAGS2: u16 = 67;

pub struct Nl {
    fd: i32,
    family: u16,
    seq: u32,
}

pub fn attr(kind: u16, data: &[u8]) -> Vec<u8> {
    let mut a = Vec::new();
    a.extend_from_slice(&((4 + data.len()) as u16).to_ne_bytes());
    a.extend_from_slice(&kind.to_ne_bytes());
    a.extend_from_slice(data);
    while a.len() % 4 != 0 {
        a.push(0);
    }
    a
}

pub fn attrs(mut b: &[u8]) -> Vec<(u16, &[u8])> {
    let mut out = Vec::new();
    while b.len() >= 4 {
        let len = u16::from_ne_bytes([b[0], b[1]]) as usize;
        let kind = u16::from_ne_bytes([b[2], b[3]]) & 0x3fff;
        if len < 4 || len > b.len() {
            break;
        }
        out.push((kind, &b[4..len]));
        let next = (len + 3) & !3;
        b = &b[next.min(b.len())..];
    }
    out
}

impl Drop for Nl {
    fn drop(&mut self) {
        unsafe { libc::close(self.fd) };
    }
}

impl Nl {
    pub fn open() -> Result<Nl, String> {
        let fd = unsafe { libc::socket(libc::AF_NETLINK, libc::SOCK_RAW, NETLINK_GENERIC) };
        if fd < 0 {
            return Err(Error::last_os_error().to_string());
        }
        let mut nl = Nl {
            fd,
            family: GENL_ID_CTRL,
            seq: 1,
        };
        let mut name = b"nl80211".to_vec();
        name.push(0);
        let replies = nl.request(CTRL_CMD_GETFAMILY, 0, &attr(CTRL_ATTR_FAMILY_NAME, &name))?;
        for r in replies {
            for (k, v) in attrs(&r) {
                if k == CTRL_ATTR_FAMILY_ID {
                    nl.family = u16::from_ne_bytes([v[0], v[1]]);
                    return Ok(nl);
                }
            }
        }
        Err("no nl80211 family".into())
    }

    /// Sends a command and returns the payload (attributes) of each reply, or the error.
    pub fn request(&mut self, cmd: u8, flags: u16, payload: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        let seq = self.seq;
        self.seq += 1;
        let mut msg = Vec::new();
        let len = 16 + 4 + payload.len();
        msg.extend_from_slice(&(len as u32).to_ne_bytes());
        msg.extend_from_slice(&self.family.to_ne_bytes());
        msg.extend_from_slice(&(NLM_F_REQUEST | NLM_F_ACK | flags).to_ne_bytes());
        msg.extend_from_slice(&seq.to_ne_bytes());
        msg.extend_from_slice(&0u32.to_ne_bytes());
        msg.extend_from_slice(&[cmd, 1, 0, 0]);
        msg.extend_from_slice(payload);
        let n = unsafe { libc::send(self.fd, msg.as_ptr() as *const libc::c_void, msg.len(), 0) };
        if n < 0 {
            return Err(Error::last_os_error().to_string());
        }
        let mut out = Vec::new();
        let mut buf = vec![0u8; 65536];
        loop {
            let n =
                unsafe { libc::recv(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len(), 0) };
            if n < 0 {
                return Err(Error::last_os_error().to_string());
            }
            let mut b = &buf[..n as usize];
            while b.len() >= 16 {
                let mlen = u32::from_ne_bytes(b[0..4].try_into().unwrap()) as usize;
                let mtype = u16::from_ne_bytes([b[4], b[5]]);
                if mlen < 16 || mlen > b.len() {
                    return Err("bad netlink length".into());
                }
                let body = &b[16..mlen];
                match mtype {
                    NLMSG_ERROR => {
                        let code = i32::from_ne_bytes(body[0..4].try_into().unwrap());
                        if code == 0 {
                            return Ok(out);
                        }
                        return Err(Error::from_raw_os_error(-code).to_string());
                    }
                    NLMSG_DONE => return Ok(out),
                    _ => out.push(body[4..].to_vec()),
                }
                b = &b[((mlen + 3) & !3).min(b.len())..];
            }
        }
    }
}
