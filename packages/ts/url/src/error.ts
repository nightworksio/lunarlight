// Why a text is no URL, by the name each kind has in every language, and the words the Rust crate
// says it in.

import type { IdnaError } from '@nightworksio/lunarlight-idna';
import { type Message, type Said, type Says, messageOf } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why a text is no URL, or no host: the URL Standard's validation errors that make the parser
 * return failure, a few told apart. `no_base` is a text with no scheme and no base to resolve it
 * against, or a base whose path is opaque where the text is no fragment; `host_missing` a special
 * URL without a host, or a login followed by none; `empty_host` a host that is empty once its
 * escapes are read and its name mapped; `forbidden_code_point` a character no host or domain may
 * hold; `ipv4` a host that ends in a number and is no IPv4 address; `ipv6` one in brackets that is
 * no IPv6 address; `domain` a name UTS #46 refuses, for the reason its fault gives; `port` a port
 * of something other than digits, or past 65535; and `too_long` a text longer than
 * `MOST_URL_BYTES`, which is not read.
 */
export type Kind =
    | 'no_base'
    | 'host_missing'
    | 'empty_host'
    | 'forbidden_code_point'
    | 'ipv4'
    | 'ipv6'
    | 'domain'
    | 'port'
    | 'too_long';

/** The kinds that say no more than their kind. */
type Plain = Exclude<Kind, 'domain'>;

/** What each kind but `domain` says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Plain, () => Message>> = {
    no_base: messages.kindNoBase,
    host_missing: messages.kindHostMissing,
    empty_host: messages.kindEmptyHost,
    forbidden_code_point: messages.kindForbiddenCodePoint,
    ipv4: messages.kindIpv4,
    ipv6: messages.kindIpv6,
    port: messages.kindPort,
    too_long: messages.kindTooLong,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = [
    'no_base',
    'host_missing',
    'empty_host',
    'forbidden_code_point',
    'ipv4',
    'ipv6',
    'domain',
    'port',
    'too_long',
];

/**
 * Why a text is no URL: the kind of refusal, and for `domain` what UTS #46 said of the name as its
 * `cause`. It holds nothing of the text, which may hold a password, so it may be printed wherever
 * the text may not.
 */
export class UrlError extends Error implements Says {
    override readonly name = 'UrlError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The kind's name, the same in every language. */
    readonly kind: Kind;

    /** @internal */
    constructor(kind: Plain);
    /** @internal */
    constructor(kind: 'domain', fault: IdnaError);
    constructor(kind: Kind, fault?: IdnaError) {
        const message =
            fault === undefined ? SAID[kind as Plain]() : messages.kindDomain(messageOf(fault));
        super(message.english, fault === undefined ? undefined : { cause: fault });
        this.said = message.said;
        this.kind = kind;
    }
}
