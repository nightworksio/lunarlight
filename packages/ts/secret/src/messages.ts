// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * The fault is a whole sentence in English about the name of a host, such as 'the host name is empty'.
 *
 * `secret.host.name`
 */
export function hostName(fault: string): said.Message {
    return new said.Message('secret.host.name', fault, [
        said.publicly('fault', said.text(fault)),
    ]);
}

/**
 * The host was written as an IP address, and wrong.
 *
 * `secret.host.address`
 */
export function hostAddress(): said.Message {
    return new said.Message('secret.host.address', 'the host is not written as an address is');
}

/**
 * An A-label is a part of a domain name that begins with `xn--` and stands for one in another script.
 *
 * `secret.host.unreached`
 */
export function hostUnreached(): said.Message {
    return new said.Message('secret.host.unreached', 'the host has an A-label no client reaches');
}

/**
 * A list of hosts was given for a secret. The number is the place of the wrong one in the list, and the byte where in it the fault is.
 *
 * `secret.bound.not_a_host`
 */
export function boundNotAHost(place: number | bigint, fault: said.Message, at: number | bigint): said.Message {
    return new said.Message('secret.bound.not_a_host', `host number ${place} a secret is bound to is not a name or an address on its own: ${fault.english}, at byte ${at}`, [
        said.publicly('place', said.whole(place)),
        said.publicly('fault', said.nested(fault.said)),
        said.publicly('at', said.whole(at)),
    ]);
}

/**
 * A secret can be bound to hosts, the only ones it may be sent to.
 *
 * `secret.misdirected.hostless`
 */
export function misdirectedHostless(): said.Message {
    return new said.Message('secret.misdirected.hostless', 'a secret bound to hosts goes to no URL without a host that is a name or an address every reader finds');
}

/**
 * The host is where the request was to go.
 *
 * `secret.misdirected.unlisted`
 */
export function misdirectedUnlisted(host: string): said.Message {
    return new said.Message('secret.misdirected.unlisted', `a secret bound to hosts goes to no other, and ${host} is not one of them`, [
        said.publicly('host', said.text(host)),
    ]);
}

/**
 * The host is where the request was to go, unencrypted.
 *
 * `secret.misdirected.plain`
 */
export function misdirectedPlain(host: string): said.Message {
    return new said.Message('secret.misdirected.plain', `a secret bound to hosts goes over https alone, and the request to ${host} is plain http`, [
        said.publicly('host', said.text(host)),
    ]);
}

/**
 * The refusal is one of the messages above, for a secret that has a name.
 *
 * `secret.misdirected.named`
 */
export function misdirectedNamed(refusal: said.Message, name: string): said.Message {
    return new said.Message('secret.misdirected.named', `${refusal.english}, in the secret ${name}`, [
        said.publicly('refusal', said.nested(refusal.said)),
        said.publicly('name', said.text(name)),
    ]);
}
