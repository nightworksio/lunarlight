//! Whether an address is one the JavaScript may connect to for a name
//! somebody else wrote: the kit's own rules, so that `sockets.js` keeps no
//! list of its own.

use std::net::IpAddr;

use lunarlight_egress::outward::internal;

/// Whether `address` is out on the internet, as `lunarlight-egress` judges
/// each address a policy's `Outward` has it look up: by IANA's registries, an
/// IPv6 address that carries an IPv4 one by that one too, and without the
/// address one cloud answers its own machines at.
///
/// What is no address is not, and neither is one with a zone, which is on a
/// link of this machine's.
#[must_use]
pub fn public(address: &str) -> bool {
    address
        .parse::<IpAddr>()
        .is_ok_and(|address| !internal(address))
}

#[cfg(test)]
mod tests;
