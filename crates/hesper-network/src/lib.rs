//! How the Client is connected (specification 9).
//!
//! Tailscale is the first provider. The rest of Hesper only sees
//! [`Provider`] and [`Path`], so it can be replaced.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Path {
    /// Both devices are on the same home network.
    Home,
    /// Straight between the devices, over the internet.
    Direct,
    /// Through a relay. Still encrypted end to end, but slower.
    Relay,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Device {
    pub name: String,
    pub system: String,
    pub online: bool,
    pub addresses: Vec<IpAddr>,
    pub path: Path,
    /// Where the relay is, for example "mad" for Madrid.
    pub relay: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Ready,
    SignedOut,
    Off,
    NotInstalled,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Network {
    pub status: Status,
    /// Address of this PC inside the private network.
    pub address: Option<IpAddr>,
    pub devices: Vec<Device>,
}

impl Network {
    fn only(status: Status) -> Self {
        Self {
            status,
            address: None,
            devices: Vec::new(),
        }
    }

    /// The device that has this address.
    pub fn device_at(&self, address: IpAddr) -> Option<&Device> {
        let address = address.to_canonical();
        self.devices.iter().find(|d| d.addresses.contains(&address))
    }

    /// How a Client seen at `address` reaches this PC.
    pub fn path_to(&self, address: IpAddr) -> Path {
        let address = address.to_canonical();
        if let Some(d) = self.device_at(address) {
            return d.path;
        }
        if is_tailscale(address) {
            Path::Unknown
        } else if is_home(address) {
            Path::Home
        } else {
            Path::Direct
        }
    }
}

pub trait Provider: Send {
    fn look(&self) -> Network;
}

#[derive(Debug, Clone)]
pub struct Tailscale {
    program: Option<PathBuf>,
}

impl Tailscale {
    pub fn find() -> Self {
        let installed = std::env::var_os("ProgramFiles")
            .map(|p| PathBuf::from(p).join("Tailscale").join("tailscale.exe"))
            .filter(|p| p.is_file());
        Self { program: installed }
    }
}

impl Tailscale {
    fn command(&self, words: &[&str]) -> Option<Command> {
        let mut command = Command::new(self.program.as_ref()?);
        command.args(words);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // No console window.
        }
        Some(command)
    }

    /// Whether Tailscale connects when nobody is signed in, for example after a
    /// restart. `None` = not known.
    pub fn before_sign_in(&self) -> Option<bool> {
        let out = self.command(&["get", "unattended"])?.output().ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse().ok()
    }

    pub fn set_before_sign_in(&self, on: bool) -> Result<(), String> {
        let missing = "Tailscale is not installed.";
        let out = self
            .command(&["set", &format!("--unattended={on}")])
            .ok_or(missing)?
            .output()
            .map_err(|_| missing)?;
        if out.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&out.stderr);
        Err(format!("Tailscale did not accept that: {}", why.trim()))
    }
}

/// Wake a PC in the same home, with the usual "magic packet". It is sent from
/// each of these addresses, because Windows would only choose one.
pub fn wake(mac: &str, from: &[Ipv4Addr]) -> Result<(), String> {
    let packet = wake_packet(mac).ok_or("The address of a network card looks like AA-BB-CC-DD-EE-FF.")?;
    let sent = from
        .iter()
        .filter(|ip| send(&packet, **ip, Ipv4Addr::BROADCAST, 9).is_ok());
    if sent.count() == 0 {
        return Err("This PC is not connected to a home network.".into());
    }
    Ok(())
}

fn send(packet: &[u8], from: Ipv4Addr, to: Ipv4Addr, port: u16) -> std::io::Result<()> {
    let socket = UdpSocket::bind((from, 0))?;
    socket.set_broadcast(true)?;
    // One can get lost. A second and third do no harm.
    for _ in 0..3 {
        socket.send_to(packet, (to, port))?;
    }
    Ok(())
}

fn wake_packet(mac: &str) -> Option<Vec<u8>> {
    let parts: Vec<&str> = mac.trim().split(['-', ':']).collect();
    let plain = |p: &&str| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit());
    if parts.len() != 6 || !parts.iter().all(plain) {
        return None;
    }
    let mac: Vec<u8> = parts.iter().filter_map(|p| u8::from_str_radix(p, 16).ok()).collect();
    Some([vec![0xff; 6], mac.repeat(16)].concat())
}

impl Provider for Tailscale {
    fn look(&self) -> Network {
        let Some(mut command) = self.command(&["status", "--json"]) else {
            return Network::only(Status::NotInstalled);
        };
        match command.output() {
            Ok(out) => read_status(&out.stdout),
            Err(_) => Network::only(Status::Unreadable),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawStatus {
    backend_state: String,
    #[serde(rename = "Self")]
    this: Option<RawPeer>,
    peer: Option<std::collections::BTreeMap<String, RawPeer>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawPeer {
    #[serde(default)]
    host_name: String,
    #[serde(default, rename = "OS")]
    os: String,
    #[serde(default)]
    online: bool,
    #[serde(default)]
    active: bool,
    #[serde(rename = "TailscaleIPs")]
    ips: Option<Vec<IpAddr>>,
    #[serde(default)]
    cur_addr: String,
    #[serde(default)]
    relay: String,
}

/// Read the output of `tailscale status --json`.
pub fn read_status(json: &[u8]) -> Network {
    let Ok(raw) = serde_json::from_slice::<RawStatus>(json) else {
        return Network::only(Status::Unreadable);
    };
    let status = match raw.backend_state.as_str() {
        "Running" => Status::Ready,
        "NeedsLogin" | "NeedsMachineAuth" => Status::SignedOut,
        _ => Status::Off,
    };
    if status != Status::Ready {
        return Network::only(status);
    }
    let devices = raw
        .peer
        .unwrap_or_default()
        .into_values()
        .map(|p| Device {
            path: peer_path(&p),
            relay: (p.cur_addr.is_empty() && !p.relay.is_empty()).then_some(p.relay),
            name: p.host_name,
            system: p.os,
            online: p.online,
            addresses: p.ips.unwrap_or_default(),
        })
        .collect();
    Network {
        status,
        address: raw.this.and_then(|t| t.ips?.first().copied()),
        devices,
    }
}

fn peer_path(p: &RawPeer) -> Path {
    if let Ok(at) = p.cur_addr.parse::<std::net::SocketAddr>() {
        if is_home(at.ip()) {
            Path::Home
        } else {
            Path::Direct
        }
    } else if p.active {
        // Traffic is flowing without a direct address, so a relay carries it.
        Path::Relay
    } else {
        Path::Unknown
    }
}

/// An address inside a Tailscale network.
pub fn is_tailscale(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 100 && (64..128).contains(&b)
        }
        IpAddr::V6(v6) => v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

fn is_home(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            v6.is_loopback() || (v6.segments()[0] & 0xffc0) == 0xfe80 || (v6.segments()[0] & 0xfe00) == 0xfc00
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wake_signal_arrives_complete() {
        let here = UdpSocket::bind("127.0.0.1:0").unwrap();
        here.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let packet = wake_packet("0A:1b:2C:3d:4E:5f").unwrap();
        send(
            &packet,
            Ipv4Addr::LOCALHOST,
            Ipv4Addr::LOCALHOST,
            here.local_addr().unwrap().port(),
        )
        .unwrap();
        let mut got = [0; 200];
        let (size, _) = here.recv_from(&mut got).unwrap();
        assert_eq!(size, 102);
        assert_eq!(got[..6], [0xff; 6]);
        assert!(got[6..102].chunks(6).all(|m| m == [0x0a, 0x1b, 0x2c, 0x3d, 0x4e, 0x5f]));
    }

    #[test]
    fn only_real_card_addresses_are_accepted() {
        for bad in [
            "",
            "0A-1B-2C-3D-4E",
            "0A-1B-2C-3D-4E-5G",
            "0A-1B-2C-3D-4E-5F-60",
            "+A-1B-2C-3D-4E-5F",
            "0A1B2C3D4E5F",
        ] {
            assert_eq!(wake_packet(bad), None, "{bad}");
        }
        assert!(wake("0A-1B-2C-3D-4E-5F", &[]).unwrap_err().contains("not connected"));
    }

    fn status(cur_addr: &str, active: bool) -> Network {
        read_status(
            format!(
                r#"{{"BackendState":"Running","Self":{{"HostName":"pc","TailscaleIPs":["100.64.0.1"]}},
                "Peer":{{"key":{{"HostName":"phone","OS":"android","Online":true,"Active":{active},
                "TailscaleIPs":["100.64.0.2","fd7a:115c:a1e0::2"],"CurAddr":"{cur_addr}","Relay":"mad"}}}}}}"#
            )
            .as_bytes(),
        )
    }
    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn tells_relay_direct_and_home_apart() {
        for (addr, active, want) in [
            ("", true, Path::Relay),
            ("203.0.113.9:41641", true, Path::Direct),
            ("192.168.1.20:41641", true, Path::Home),
            ("[2001:db8::1]:41641", true, Path::Direct),
            ("", false, Path::Unknown),
        ] {
            assert_eq!(status(addr, active).path_to(ip("100.64.0.2")), want, "{addr:?}");
        }
        assert_eq!(status("", true).devices[0].relay.as_deref(), Some("mad"));
        assert_eq!(status("203.0.113.9:1", true).devices[0].relay, None);
    }

    #[test]
    fn a_client_outside_tailscale_is_judged_by_its_address() {
        let n = status("", true);
        assert_eq!(n.path_to(ip("192.168.1.5")), Path::Home);
        assert_eq!(n.path_to(ip("::ffff:192.168.1.5")), Path::Home);
        assert_eq!(n.path_to(ip("198.51.100.7")), Path::Direct);
        assert_eq!(n.path_to(ip("100.99.1.1")), Path::Unknown);
    }

    #[test]
    fn unusual_answers_are_not_a_crash() {
        assert_eq!(read_status(b"").status, Status::Unreadable);
        assert_eq!(read_status(b"{}").status, Status::Unreadable);
        assert_eq!(
            read_status(br#"{"BackendState":"NeedsLogin"}"#).status,
            Status::SignedOut
        );
        assert_eq!(
            read_status(br#"{"BackendState":"Stopped","Peer":null}"#).status,
            Status::Off
        );
        let alone = read_status(br#"{"BackendState":"Running","Peer":null}"#);
        assert_eq!((alone.status, alone.devices.len()), (Status::Ready, 0));
    }
}
