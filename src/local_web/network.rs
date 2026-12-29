//! Bind to one directly connected private IPv4 subnet.

use std::io;
use std::net::{IpAddr, Ipv4Addr};

/// An address and subnet reported by a local network interface.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Lan {
    pub(crate) address: Ipv4Addr,
    mask: u32,
}

impl Lan {
    fn new(address: Ipv4Addr, mask: Ipv4Addr) -> Option<Self> {
        let mask = u32::from(mask);
        let prefix = mask.leading_ones();
        let lan = Self { address, mask };
        (address.is_private()
            && (8..=30).contains(&prefix)
            && mask == u32::MAX << (32 - prefix)
            && lan.allows(address.into()))
        .then_some(lan)
    }

    /// The directly connected subnet's prefix length.
    pub(crate) fn prefix(self) -> u32 {
        self.mask.leading_ones()
    }

    /// Check the TCP peer, never an address from HTTP headers.
    pub(crate) fn allows(self, peer: IpAddr) -> bool {
        let IpAddr::V4(peer) = peer else { return false };
        let network = u32::from(self.address) & self.mask;
        let addr = u32::from(peer);
        peer.is_private()
            && addr & self.mask == network
            && addr != network
            && addr != (network | !self.mask)
    }
}

/// List unambiguous private IPv4 bindings. Two masks for the same IP are ambiguous.
pub(crate) fn interfaces() -> io::Result<Vec<Lan>> {
    let mut result = if_addrs::get_if_addrs()?
        .into_iter()
        .filter(|interface| interface.is_oper_up() && !interface.is_p2p())
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(ip) => Lan::new(ip.ip, ip.netmask),
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect::<Vec<_>>();
    result.sort_unstable();
    result.dedup();
    let mut addresses = std::collections::HashSet::new();
    let ambiguous = result
        .iter()
        .filter_map(|lan| (!addresses.insert(lan.address)).then_some(lan.address))
        .collect::<std::collections::HashSet<_>>();
    result.retain(|lan| !ambiguous.contains(&lan.address));
    Ok(result)
}

/// Use the saved address if present; without a preference, only auto-select a sole address.
pub(crate) fn automatic_address(addresses: &[Lan], preferred: Option<Ipv4Addr>) -> Option<Lan> {
    match (preferred, addresses) {
        (Some(address), _) => addresses.iter().copied().find(|lan| lan.address == address),
        (None, [only]) => Some(*only),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_start_uses_only_the_preferred_or_unambiguous_address() {
        let mask = Ipv4Addr::new(255, 255, 255, 0);
        let wifi = Lan::new(Ipv4Addr::new(192, 168, 1, 2), mask).unwrap();
        let ethernet = Lan::new(Ipv4Addr::new(10, 0, 0, 2), mask).unwrap();
        assert!(automatic_address(&[wifi, ethernet], Some(ethernet.address)) == Some(ethernet));
        assert!(automatic_address(&[wifi], Some(ethernet.address)).is_none());
        assert!(automatic_address(&[wifi, ethernet], None).is_none());
        assert!(automatic_address(&[wifi], None) == Some(wifi));
    }

    #[test]
    fn only_private_hosts_on_the_selected_subnet_are_accepted() {
        let lan = Lan::new(
            "192.168.7.10".parse().unwrap(),
            "255.255.255.0".parse().unwrap(),
        )
        .unwrap();
        assert!(lan.allows("192.168.7.11".parse().unwrap()));
        for denied in [
            "192.168.8.11",
            "192.168.7.0",
            "192.168.7.255",
            "127.0.0.1",
            "8.8.8.8",
            "::ffff:192.168.7.11",
            "fd00::1",
        ] {
            assert!(!lan.allows(denied.parse().unwrap()), "{denied}");
        }
        for rejected in ["0.0.0.0", "255.0.255.0", "255.255.255.255"] {
            assert!(Lan::new(lan.address, rejected.parse().unwrap()).is_none());
        }
        assert!(Lan::new(Ipv4Addr::LOCALHOST, "255.0.0.0".parse().unwrap()).is_none());
    }
}
