// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The text is one that should be an IP address or a range of them. */
export function empty(): said.Message {
    return new said.Message('ip.empty', 'the text is empty');
}

/** The text is one that should be an IP address or a range of them. */
export function tooLong(): said.Message {
    return new said.Message('ip.too_long', 'the text is longer than any address or range is written in');
}

/** A zone is a name after an IPv6 address, as in `fe80::1%eth0`, for one network card of one machine. */
export function zone(): said.Message {
    return new said.Message('ip.zone', 'the address names a zone, which means nothing off this machine');
}

/** IPv4 and IPv6 are the two kinds of address a machine has on a network. */
export function address(): said.Message {
    return new said.Message('ip.address', 'the text is not an IPv4 or IPv6 address as one is written');
}

/** A range is an address and a prefix after a slash, as in 192.0.2.0/24: how many of its first bits every address of the range shares. An IPv4-mapped address is an IPv4 one written as IPv6. */
export function prefix(): said.Message {
    return new said.Message('ip.prefix', "the prefix is not a whole number from 0 to the address's bits, or from 96 for an IPv4-mapped one");
}

/** A range is an address and a prefix after a slash, as in 192.0.2.0/24, and 192.0.2.1/24 is no range. */
export function hostBits(): said.Message {
    return new said.Message('ip.host_bits', 'the range has a bit set past its prefix');
}
