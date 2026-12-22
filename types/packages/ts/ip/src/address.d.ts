/** The most bytes of an address: `0000:0000:0000:0000:0000:ffff:255.255.255.255`. */
export declare const MOST_ADDRESS_BYTES = 45;
/** The form an IPv6 address carries an IPv4 one in, by its name in every language. */
export type Form = 'mapped' | 'compatible' | 'translated' | 'nat64' | '6to4' | 'teredo' | 'isatap';
/** The IPv4 address an IPv6 address carries, and the form it carries it in. */
export interface Carried {
    /** The form. */
    readonly form: Form;
    /** The IPv4 address a connection ends at: for Teredo, the client's. */
    readonly ipv4: Address;
    /** The Teredo server's address, for Teredo alone. */
    readonly server: Address | undefined;
}
/**
 * A block of IANA's registries of special-purpose addresses, and what the registry says of the
 * addresses in it; a flag is `undefined` where the registry says `N/A`, or nothing.
 */
export interface Special {
    /** The block, as a range is written: `192.0.2.0/24`. */
    readonly range: string;
    /** Its name in the registry, as IANA writes it. */
    readonly name: string;
    /** Whether an address of the block may be the source of a packet. */
    readonly source: boolean | undefined;
    /** Whether an address of the block may be the destination of a packet. */
    readonly destination: boolean | undefined;
    /** Whether a router may forward a packet with an address of the block. */
    readonly forwardable: boolean | undefined;
    /** Whether a packet with an address of the block may be forwarded across the internet. */
    readonly globallyReachable: boolean | undefined;
    /** Whether the block is set aside by a protocol itself. */
    readonly reservedByProtocol: boolean | undefined;
}
/**
 * An IPv4 or IPv6 address.
 *
 * IPv4 is four decimal numbers from 0 to 255 with no zero before a digit, since one reader takes
 * `010` as octal and another as decimal. IPv6 is written as RFC 4291 writes it, the last two groups
 * as an IPv4 address where the writer chose to. Nothing else is read: no older IPv4 form, no
 * brackets, and no zone, which is refused by a reason of its own, since it names one of this
 * machine's links and means nothing to another. It is written as RFC 5952 recommends, an
 * IPv4-mapped address with its IPv4 part dotted, and keeps the family it was written in.
 */
export declare class Address {
    #private;
    private constructor();
    /**
     * `text`, where it is an address as it is written.
     *
     * @throws {IpError} where it is empty, longer than {@link MOST_ADDRESS_BYTES} in UTF-8 (refused
     * before it is read), an IPv6 address with a zone, or not an address
     */
    static read(text: string): Address;
    /**
     * The address of these 4 or 16 bytes, in the order a network sends them.
     *
     * @throws {IpError} where they are neither 4 nor 16
     */
    static ofBytes(bytes: Uint8Array): Address;
    /** 4 or 6. */
    version(): 4 | 6;
    /** A copy of its 4 or 16 bytes, in the order a network sends them. */
    bytes(): Uint8Array;
    /** Whether two addresses are the same, in the same family. */
    same(other: Address): boolean;
    /** The IPv4 address an IPv4-mapped one maps, and any other address as it is. */
    unmapped(): Address;
    /**
     * The IPv4 address this IPv6 one carries, and its form, or `undefined`. The forms of a prefix
     * are asked before ISATAP, whose identifier may sit under any of them.
     */
    carried(): Carried | undefined;
    /**
     * Every block of IANA's registries of special-purpose addresses that holds the address, the
     * widest first, of its own family alone: an IPv4-mapped address is in the IPv4-mapped block.
     */
    special(): Special[];
    /**
     * Whether the address is public: no registry of IANA's says it is not out on the internet, and,
     * where it carries an IPv4 address, that address is public too, as the Rust crate's `public`
     * answers. No IPv4-compatible address is public.
     *
     * A block of the special-purpose registries that holds it and says it is not globally reachable
     * refuses it, whatever a narrower block says. IPv4's multicast is not public, nor is IPv6
     * outside `2000::/3`, the one block addresses on the internet are handed out from, nor
     * `3ff0::/12` around the retired 6bone. An IPv6 address that carries an IPv4 one is judged by
     * that address, as a connection to it ends there; Teredo, which lies in `2001::/23`, and
     * IPv4-compatible, which lies outside `2000::/3` (RFC 4291 deprecates it and nothing routes
     * it), are judged as themselves, and ISATAP by both its prefix and the IPv4 address it carries.
     */
    public(): boolean;
    /** The address as RFC 5952 recommends it be written. */
    toString(): string;
}
/** The most bytes of a range: the longest address, a slash and three digits. */
export declare const MOST_RANGE_BYTES = 49;
/**
 * The prefix an IPv6 client is counted by: a household or a phone has a whole `/64` at least (RFC
 * 6177, RFC 7934), and picks a new address in it as often as it likes.
 */
export declare const KEY_PREFIX_V6 = 64;
/**
 * A range of addresses in CIDR notation, `192.0.2.0/24`, read and matched as the Rust crate does.
 *
 * A range is always its first address and its prefix, with no bit set past the prefix, so one range
 * has one spelling. A range written with such a bit, as `10.0.0.1/8`, is refused rather than read as
 * one its writer may not have meant; {@link Range.around} masks those bits on purpose. An
 * IPv4-mapped address is matched as the IPv4 host it maps, and a client is counted by
 * {@link Range.key}.
 */
export declare class Range {
    #private;
    private constructor();
    /**
     * `text`, where it is a range: an address and a prefix after a slash, or an address alone, which
     * is the range of that one address.
     *
     * @throws {IpError} where it is empty, longer than {@link MOST_RANGE_BYTES} in UTF-8, its address
     * is none, its prefix is none of its address, or a bit past the prefix is set
     */
    static read(text: string): Range;
    /**
     * The range of `prefix` bits that holds `address`: the address with every bit past the prefix
     * cleared.
     *
     * An IPv4-mapped address is the IPv4 host it maps, which {@link Range.contains} matches only by
     * an IPv4 range or one within `::ffff:0:0/96`, so no range of fewer than 96 bits holds it:
     * `::ffff:192.0.2.77` around 64 would be `::/64`, and a ban of it would ban everyone but the
     * client. Such a prefix is refused, and a caller that wants the client's neighbours asks around
     * the IPv4 address it maps.
     *
     * @throws {IpError} where `prefix` is no whole number from 0 to the address's bits, or is
     *   shorter than 96 for an IPv4-mapped address
     */
    static around(address: Address, prefix: number): Range;
    /**
     * The range a client at `address` is counted by: an IPv4 address on its own, an IPv6 address by
     * the range of {@link KEY_PREFIX_V6} bits that holds it, and an IPv4-mapped address as the IPv4
     * host it maps. Its text is the same for every address of the client in every language.
     */
    static key(address: Address): Range;
    /** The first address of the range. */
    first(): Address;
    /**
     * The last address of the range: the first with every bit past the prefix set.
     *
     * An IPv6 range of fewer than 96 bits holds no IPv4-mapped address, as {@link Range.contains}
     * says, so one that ends with the IPv4-mapped block, from `::/80` to `::fffe:0:0/95`, ends at the
     * address before it, `::fffe:ffff:ffff`: the last it holds.
     */
    last(): Address;
    /** How many leading bits every address of the range shares. */
    prefix(): number;
    /**
     * Whether `address` is in the range. An IPv4-mapped address is matched as the IPv4 host it maps,
     * and a range within `::ffff:0:0/96` whose prefix reaches into the IPv4 part as the IPv4 range it
     * maps; every other address is in a range of its own family alone.
     */
    contains(address: Address): boolean;
    /** The first address, a slash and the prefix: `192.0.2.0/24`. */
    toString(): string;
}
