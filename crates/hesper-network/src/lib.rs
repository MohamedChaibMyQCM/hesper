//! How the Client is connected (specification 9).
//!
//! Tailscale is the first provider. The rest of Hesper only sees
//! [`Provider`] and [`Path`], so it can be replaced.

use serde::{Deserialize, Serialize};
use std::net::IpAddr;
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

impl Provider for Tailscale {
    fn look(&self) -> Network {
        let Some(program) = &self.program else {
            return Network::only(Status::NotInstalled);
        };
        let mut command = Command::new(program);
        command.args(["status", "--json"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // No console window.
        }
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
