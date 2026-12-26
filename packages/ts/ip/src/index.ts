/**
 * IP addresses and the ranges they are listed in, each read one way and written one way, as the Rust
 * crate `lunarlight-ip` reads and writes them, for an allow list, a ban or a rate limit.
 *
 * Two spellings of one range are two bans of it, a range written with a bit past its prefix matches
 * what its writer did not mean, and a client counted by its whole IPv6 address is a new client with
 * every address it picks. The shared vectors of `vectors/ip/` hold this package and the crate to one
 * answer.
 *
 * - {@link Address}, read strictly, a zone refused by a reason of its own, and written as RFC 5952
 *   recommends; what IPv4 address it carries, which of IANA's special-purpose blocks hold it, and
 *   whether it is public, by IANA's registries alone.
 * - {@link Range}, CIDR read with no bit past its prefix, masked on purpose by `around`, matching an
 *   IPv4-mapped address as the IPv4 host it maps, and `key`, the range a client is counted by, with
 *   `notPublic`, the ranges whose addresses are not public.
 * - {@link IpError}, which holds its kind and nothing of the text.
 */

export {
    Address,
    type Carried,
    type Form,
    KEY_PREFIX_V6,
    MOST_ADDRESS_BYTES,
    MOST_RANGE_BYTES,
    Range,
    type Special,
} from './address.ts';
export { SPECIAL } from './data.ts';
export { IpError, KINDS, type Reason, says } from './error.ts';
