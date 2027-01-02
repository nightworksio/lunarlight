// `ipv4` and `ipv6`, and the IPv6 address of a mailbox's literal, as `ip` reads an address, as the
// Rust crate reads each.

import { Address } from '@nightworksio/lunarlight-ip';

/** Whether `text` is an IPv6 address, as `ip` reads one. */
export function ipv6(text: string): boolean {
    return version(text) === 6;
}

/** Whether `text` is an IPv4 address, as `ip` reads one. */
export function ipv4(text: string): boolean {
    return version(text) === 4;
}

/** The version of the address `text` is, or nothing where it is none. */
function version(text: string): 4 | 6 | undefined {
    try {
        return Address.read(text).version();
    } catch {
        return undefined;
    }
}
