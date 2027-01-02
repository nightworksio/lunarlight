// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The scheme is what a URL begins with, such as https. */
export function kindNoBase(): said.Message {
    return new said.Message('url.kind.no_base', 'the text has no scheme and nothing to resolve it against');
}

/** The host is the name of the machine a URL leads to. */
export function kindHostMissing(): said.Message {
    return new said.Message('url.kind.host_missing', 'the URL has no host where it needs one');
}

/** The host is the name of the machine a URL leads to. */
export function kindEmptyHost(): said.Message {
    return new said.Message('url.kind.empty_host', 'the host is empty');
}

/** The host is the name of the machine a URL leads to. */
export function kindForbiddenCodePoint(): said.Message {
    return new said.Message('url.kind.forbidden_code_point', 'the host holds a character no host may hold');
}

/** The host is the name of the machine a URL leads to. An IPv4 address is four numbers, such as 192.0.2.1. */
export function kindIpv4(): said.Message {
    return new said.Message('url.kind.ipv4', 'the host ends in a number and is no IPv4 address');
}

/** The host is the name of the machine a URL leads to. An IPv6 address is written in brackets there. */
export function kindIpv6(): said.Message {
    return new said.Message('url.kind.ipv6', 'the host in brackets is no IPv6 address');
}

/** The host is the name of the machine a URL leads to. The fault is a message of its own that says what is wrong with the name. */
export function kindDomain(fault: said.Message): said.Message {
    return new said.Message('url.kind.domain', `the host is no domain: ${fault.english}`, [
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** The port is the number after the host. */
export function kindPort(): said.Message {
    return new said.Message('url.kind.port', 'the port is not a number from 0 to 65535');
}

/** A URL is the address of a page or a service. */
export function kindTooLong(): said.Message {
    return new said.Message('url.kind.too_long', 'the text is too long to be read as a URL');
}
