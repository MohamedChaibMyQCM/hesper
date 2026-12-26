//! The ports that the engine needs. Another program can hold them without
//! showing up anywhere: WSL with mirrored networking keeps whole blocks for
//! itself. The engine then only writes a line in its log.

use hesper_telemetry::{Advice, Level};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

/// Finding this PC, pairing and starting.
const TCP: [u16; 3] = [47984, 47989, 48010];
/// Picture, control and sound. The engine holds them only during a stream.
const UDP: [u16; 3] = [47998, 47999, 48000];

pub fn answers(port: u16) -> bool {
    let here = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&here, Duration::from_millis(300)).is_ok()
}

/// Nobody answers there, and still we can't have it.
fn tcp_is_blocked(port: u16) -> bool {
    !answers(port) && TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).is_err()
}

fn udp_is_blocked(port: u16) -> bool {
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).is_err()
}

fn blocked(streaming: bool, tcp: &[u16], udp: &[u16]) -> Vec<u16> {
    let mut out: Vec<u16> = tcp.iter().copied().filter(|p| tcp_is_blocked(*p)).collect();
    if !streaming {
        out.extend(udp.iter().copied().filter(|p| udp_is_blocked(*p)));
    }
    out
}

/// Remembers the last look, because the engine itself may just be starting.
#[derive(Debug, Default)]
pub struct Ports {
    before: Vec<u16>,
    blocked: Option<u16>,
}

impl Ports {
    pub fn look(&mut self, streaming: bool) {
        self.note(blocked(streaming, &TCP, &UDP));
    }

    fn note(&mut self, now: Vec<u16>) {
        self.blocked = now.iter().copied().find(|p| self.before.contains(p));
        self.before = now;
    }

    pub fn advice(&self) -> Option<Advice> {
        let port = self.blocked?;
        Some(Advice::new(
            Level::Problem,
            format!("Another program holds port {port}, so streams can't start."),
            "Restart this PC. If you use WSL with mirrored networking and this comes back, set WSL to its normal networking.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_that_someone_answers_is_fine() {
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = server.local_addr().unwrap().port();
        assert!(answers(port));
        assert!(blocked(false, &[port], &[]).is_empty());
    }

    #[test]
    fn a_held_udp_port_only_counts_without_a_stream() {
        let held = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = held.local_addr().unwrap().port();
        assert_eq!(blocked(false, &[], &[port]), [port]);
        assert!(blocked(true, &[], &[port]).is_empty());
        drop(held);
        assert!(blocked(false, &[], &[port]).is_empty());
    }

    #[test]
    fn one_look_is_not_enough() {
        let mut ports = Ports::default();
        ports.note(vec![48010]);
        assert_eq!(ports.advice(), None);
        ports.note(vec![47984, 48010]);
        assert!(ports.advice().unwrap().what.contains("48010"));
        ports.note(vec![]);
        assert_eq!(ports.advice(), None);
    }
}
