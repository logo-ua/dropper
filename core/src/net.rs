//! Which of the computer's addresses a phone can reach.

use netdev::Interface;
use serde::Serialize;
use std::net::{IpAddr, Ipv4Addr};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Address {
    pub ip: Ipv4Addr,
    /// "Wi-Fi", "Ethernet 2"
    pub name: String,
}

/// Names of adapters that lead into a tunnel or a virtual machine.
const ELSEWHERE: [&str; 21] = [
    "vpn", "tap-", "tunnel", "wireguard", "wintun", "openvpn", "nordlynx", "tailscale", "zerotier", "hamachi",
    "radmin", "warp", "proton", "hyper-v", "vethernet", "virtualbox", "vmware", "docker", "wsl", "npcap", "loopback",
];

fn leads_elsewhere(i: &Interface) -> bool {
    let text = [&i.friendly_name, &i.description].into_iter().flatten().map(|s| s.to_lowercase()).collect::<String>();
    i.is_tun() || ELSEWHERE.iter().any(|w| text.contains(w))
}

pub fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => is_local(ip.into()),
            None => ip.is_loopback() || ip.is_unicast_link_local() || ip.is_unique_local(),
        },
    }
}

/// Best guess first: real adapters with a way out, the one Windows prefers on top.
pub fn addresses() -> Vec<Address> {
    let mut found: Vec<(u8, Address)> = netdev::get_interfaces()
        .iter()
        .filter(|i| i.is_up() && !i.is_loopback())
        .flat_map(|i| {
            let rank = u8::from(leads_elsewhere(i)) * 8
                + u8::from(i.gateway.is_none()) * 4
                + u8::from(!i.is_physical()) * 2
                + u8::from(!i.default);
            let name = i.friendly_name.clone().unwrap_or_else(|| i.name.clone());
            i.ipv4.iter().map(move |net| (rank, Address { ip: net.addr(), name: name.clone() })).collect::<Vec<_>>()
        })
        .filter(|(_, a)| a.ip.is_private())
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.dedup_by(|a, b| a.1 == b.1);
    found.into_iter().map(|(_, a)| a).collect()
}

/// Lets the phone find the computer by name, whatever address the router gives
/// it. Without this everything still works through the QR code.
pub struct Beacon(mdns_sd::ServiceDaemon);

impl Beacon {
    pub fn light(host: &str, computer: &str, port: u16) -> Option<Self> {
        let daemon = mdns_sd::ServiceDaemon::new().ok()?;
        // the server listens on IPv4 only
        daemon.disable_interface(mdns_sd::IfKind::IPv6).ok()?;
        // new networks are looked for three times a minute, not twelve; waking up from
        // sleep is noticed at once in any case
        let _ = daemon.set_ip_check_interval(20);
        let label = host.trim_end_matches(".local");
        let mut info = mdns_sd::ServiceInfo::new(
            "_dropper._tcp.local.",
            &format!("{computer} ({label})"),
            &format!("{host}."),
            "",
            port,
            None,
        )
        .ok()?
        .enable_addr_auto();
        info.set_interfaces(vec![mdns_sd::IfKind::IPv4]);
        daemon.register(info).ok()?;
        Some(Self(daemon))
    }
}

impl Drop for Beacon {
    fn drop(&mut self) {
        if let Ok(done) = self.0.shutdown() {
            let _ = done.recv_timeout(std::time::Duration::from_millis(500));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_neighbours_are_local() {
        for ip in ["192.168.1.7", "10.0.0.2", "172.20.10.2", "127.0.0.1", "169.254.3.4", "::1", "fe80::1", "::ffff:192.168.0.3"] {
            assert!(is_local(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "2a00:1450::1", "::ffff:1.1.1.1"] {
            assert!(!is_local(ip.parse().unwrap()), "{ip}");
        }
    }
}
