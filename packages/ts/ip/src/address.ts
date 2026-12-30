// An IPv4 or IPv6 address, read as the Rust crate `lunarlight-ip` reads one and written as it writes
// one, with the IPv4 address it carries, the special-purpose blocks that hold it, and whether it is
// public.

import { byUnits, cut, fromPoints, longerThan } from '@nightworksio/lunarlight-shared';

import { IpError } from './error.ts';
import { parseAddress, parseIpv6 } from './parser.ts';
import { SPECIAL } from './data.ts';

/** The most bytes of an address: `0000:0000:0000:0000:0000:ffff:255.255.255.255`. */
export const MOST_ADDRESS_BYTES = 45;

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
export class Address {
    readonly #bytes: Uint8Array;

    private constructor(bytes: Uint8Array) {
        this.#bytes = bytes;
    }

    /**
     * `text`, where it is an address as it is written.
     *
     * @throws {IpError} where it is empty, longer than {@link MOST_ADDRESS_BYTES} in UTF-8 (refused
     * before it is read), an IPv6 address with a zone, or not an address
     */
    static read(text: string): Address {
        if (text === '') {
            throw new IpError('empty');
        }
        if (longerThan(text, MOST_ADDRESS_BYTES)) {
            throw new IpError('too_long');
        }
        const zoned = cut(text, '%');
        if (zoned !== undefined) {
            throw new IpError(parseIpv6(zoned[0]) === undefined ? 'address' : 'zone');
        }
        const bytes = parseAddress(text);
        if (bytes === undefined) {
            throw new IpError('address');
        }
        return new Address(bytes);
    }

    /**
     * The address of these 4 or 16 bytes, in the order a network sends them.
     *
     * @throws {IpError} where they are neither 4 nor 16
     */
    static ofBytes(bytes: Uint8Array): Address {
        if (bytes.length !== 4 && bytes.length !== 16) {
            throw new IpError('address');
        }
        return new Address(Uint8Array.from(bytes));
    }

    /** 4 or 6. */
    version(): 4 | 6 {
        return this.#bytes.length === 4 ? 4 : 6;
    }

    /** A copy of its 4 or 16 bytes, in the order a network sends them. */
    bytes(): Uint8Array {
        return Uint8Array.from(this.#bytes);
    }

    /** Whether two addresses are the same, in the same family. */
    same(other: Address): boolean {
        const theirs = other.#bytes;
        return (
            theirs.length === this.#bytes.length &&
            this.#bytes.every((byte, at) => byte === theirs[at])
        );
    }

    /** The IPv4 address an IPv4-mapped one maps, and any other address as it is. */
    unmapped(): Address {
        return this.#mapped() ? new Address(this.#bytes.slice(12)) : this;
    }

    /**
     * The IPv4 address this IPv6 one carries, and its form, or `undefined`. The forms of a prefix
     * are asked before ISATAP, whose identifier may sit under any of them.
     */
    carried(): Carried | undefined {
        if (this.#bytes.length !== 16) {
            return undefined;
        }
        const s = this.#groups();
        const zeros = (from: number, to: number): boolean =>
            s.slice(from, to).every((group) => group === 0);
        const last = new Address(this.#bytes.slice(12));
        const plain = (form: Form, ipv4: Address = last): Carried => ({
            form,
            ipv4,
            server: undefined,
        });
        if (zeros(0, 5) && s[5] === 0xffff) {
            return plain('mapped');
        }
        if (zeros(0, 7) && Number(s[7]) <= 1) {
            return undefined;
        }
        if (zeros(0, 6)) {
            return plain('compatible');
        }
        if (zeros(0, 4) && s[4] === 0xffff && s[5] === 0) {
            return plain('translated');
        }
        if (s[0] === 0x64 && s[1] === 0xff9b && zeros(2, 6)) {
            return plain('nat64');
        }
        if (s[0] === 0x2002) {
            return plain('6to4', new Address(this.#bytes.slice(2, 6)));
        }
        if (s[0] === 0x2001 && s[1] === 0) {
            const client = new Address(this.#bytes.slice(12).map((byte) => ~byte & 0xff));
            return { form: 'teredo', ipv4: client, server: new Address(this.#bytes.slice(4, 8)) };
        }
        if (this.#isatap() !== undefined) {
            return plain('isatap');
        }
        return undefined;
    }

    /** The IPv4 address an ISATAP interface identifier carries, under whatever prefix it sits. */
    #isatap(): Address | undefined {
        if (this.#bytes.length !== 16) {
            return undefined;
        }
        const s = this.#groups();
        return (s[4] === 0 || s[4] === 0x200) && s[5] === 0x5efe
            ? new Address(this.#bytes.slice(12))
            : undefined;
    }

    /**
     * Every block of IANA's registries of special-purpose addresses that holds the address, the
     * widest first, of its own family alone: an IPv4-mapped address is in the IPv4-mapped block.
     */
    special(): Special[] {
        return BLOCKS.filter(
            ({ range }) => range.first().version() === this.version() && range.contains(this),
        ).map(({ special }) => special);
    }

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
     * it), are judged as themselves, and ISATAP by both its prefix and the IPv4 address it carries,
     * under 6to4's prefix too.
     */
    public(): boolean {
        if (this.#isatap()?.public() === false) {
            return false;
        }
        const carried = this.carried();
        if (
            carried === undefined ||
            carried.form === 'teredo' ||
            carried.form === 'compatible' ||
            carried.form === 'isatap'
        ) {
            return !REFUSED.some((range) => range.contains(this));
        }
        return carried.ipv4.public();
    }

    /** The address as RFC 5952 recommends it be written. */
    toString(): string {
        if (this.#bytes.length === 4) {
            return this.#bytes.join('.');
        }
        if (this.#mapped()) {
            return `::ffff:${this.unmapped().toString()}`;
        }
        const groups = this.#groups();
        const hex = groups.map((group) => group.toString(16));
        let [start, length, current] = [0, 0, 0];
        groups.forEach((group, at) => {
            current = group === 0 ? current + 1 : 0;
            if (current > length) {
                [start, length] = [at - current + 1, current];
            }
        });
        if (length < 2) {
            return hex.join(':');
        }
        return `${hex.slice(0, start).join(':')}::${hex.slice(start + length).join(':')}`;
    }

    /** Whether the address is IPv4-mapped: `::ffff:0:0/96`. An IPv4 address has no tenth byte. */
    #mapped(): boolean {
        return (
            this.#bytes.slice(0, 10).every((byte) => byte === 0) &&
            this.#bytes[10] === 0xff &&
            this.#bytes[11] === 0xff
        );
    }

    /** The eight groups of an IPv6 address. */
    #groups(): number[] {
        return Array.from(
            { length: 8 },
            (_, at) => (Number(this.#bytes[2 * at]) << 8) | Number(this.#bytes[2 * at + 1]),
        );
    }
}

/**
 * The blocks IANA's registries of address space hold back, beside those its registries of
 * special-purpose addresses say are not globally reachable: IPv4's multicast, whose addresses are
 * groups and not hosts; all of IPv6 but `2000::/3`, the one block addresses on the internet are
 * handed out from; and, within that one, the block around the retired 6bone, `3ffe::/16`, which the
 * registry of IPv6 global unicast assignments holds back or sets aside for documentation, and whose
 * `3ffe:831f::/32` old stacks still use for Teredo.
 */
const HELD_BACK = '224.0.0.0/4 ::/3 3ff0::/12 4000::/2 8000::/1'.split(' ');

/** The bits of an IPv6 address before the IPv4 address it maps. */
const MAPPED_BITS = 96;

/** The most bytes of a range: the longest address, a slash and three digits. */
export const MOST_RANGE_BYTES = 49;

/**
 * The prefix an IPv6 client is counted by: a household or a phone has a whole `/64` at least (RFC
 * 6177, RFC 7934), and picks a new address in it as often as it likes.
 */
export const KEY_PREFIX_V6 = 64;

/** The bytes of a mask of `length` bytes with the leading `prefix` bits set. */
function mask(length: number, prefix: number): Uint8Array {
    return Uint8Array.from({ length }, (_, at) => {
        const left = Math.max(0, Math.min(8, prefix - at * 8));
        return (0xff << (8 - left)) & 0xff;
    });
}

/**
 * A range of addresses in CIDR notation, `192.0.2.0/24`, read and matched as the Rust crate does.
 *
 * A range is always its first address and its prefix, with no bit set past the prefix, so one range
 * has one spelling. A range written with such a bit, as `10.0.0.1/8`, is refused rather than read as
 * one its writer may not have meant; {@link Range.around} masks those bits on purpose. An
 * IPv4-mapped address is matched as the IPv4 host it maps, and a client is counted by
 * {@link Range.key}.
 */
export class Range {
    readonly #first: Address;
    readonly #prefix: number;

    private constructor(first: Address, prefix: number) {
        this.#first = first;
        this.#prefix = prefix;
    }

    /**
     * `text`, where it is a range: an address and a prefix after a slash, or an address alone, which
     * is the range of that one address.
     *
     * @throws {IpError} where it is empty, longer than {@link MOST_RANGE_BYTES} in UTF-8, its address
     * is none, its prefix is none of its address, or a bit past the prefix is set
     */
    static read(text: string): Range {
        if (longerThan(text, MOST_RANGE_BYTES)) {
            throw new IpError('too_long');
        }
        const slash = text.lastIndexOf('/');
        if (slash < 0) {
            const address = Address.read(text);
            return new Range(address, bits(address));
        }
        const address = Address.read(text.slice(0, slash));
        const written = text.slice(slash + 1);
        const prefix = Number(written);
        if (!/^(?:0|[1-9]\d{0,2})$/.test(written) || prefix > bits(address)) {
            throw new IpError('prefix');
        }
        const range = new Range(masked(address, prefix), prefix);
        if (!range.#first.same(address)) {
            throw new IpError('host_bits');
        }
        return range;
    }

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
    static around(address: Address, prefix: number): Range {
        const mapped = address.unmapped().version() !== address.version();
        if (
            !Number.isInteger(prefix) ||
            prefix < 0 ||
            prefix > bits(address) ||
            (mapped && prefix < MAPPED_BITS)
        ) {
            throw new IpError('prefix');
        }
        return new Range(masked(address, prefix), prefix);
    }

    /**
     * The range a client at `address` is counted by: an IPv4 address on its own, an IPv6 address by
     * the range of {@link KEY_PREFIX_V6} bits that holds it, and an IPv4-mapped address as the IPv4
     * host it maps. Its text is the same for every address of the client in every language.
     */
    static key(address: Address): Range {
        const host = address.unmapped();
        return Range.around(host, host.version() === 4 ? 32 : KEY_PREFIX_V6);
    }

    /**
     * The ranges whose addresses are not public, in the order of their addresses, IPv4's first: every
     * block of the registries that says it is not globally reachable and every block held back
     * beside them, but those a wider one of them holds.
     *
     * It is the table {@link Address.public} judges by, for a firewall's rules or a list a caller
     * shows. An address is asked of `public` and not of this list: an IPv6 address that carries an
     * IPv4 one, IPv4-mapped, translated, through NAT64 or by 6to4, is judged by the IPv4 address it
     * carries and by no IPv6 range here, though `::/3` holds NAT64's block, and an ISATAP address by
     * that address beside its prefix.
     */
    static notPublic(): Range[] {
        const holds = (wider: Range, range: Range): boolean =>
            wider.#prefix < range.#prefix && wider.contains(range.#first);
        return REFUSED.filter((range) => !REFUSED.some((wider) => holds(wider, range)))
            .map((range) => ({ range, order: placed(range.#first) }))
            .sort((one, other) => byUnits(one.order, other.order))
            .map(({ range }) => range);
    }

    /** The first address of the range. */
    first(): Address {
        return this.#first;
    }

    /**
     * The last address of the range: the first with every bit past the prefix set.
     *
     * An IPv6 range of fewer than 96 bits holds no IPv4-mapped address, as {@link Range.contains}
     * says, so one that ends with the IPv4-mapped block, from `::/80` to `::fffe:0:0/95`, ends at the
     * address before it, `::fffe:ffff:ffff`: the last it holds.
     */
    last(): Address {
        const bytes = this.#first.bytes();
        const kept = mask(bytes.length, this.#prefix);
        const last = Address.ofBytes(bytes.map((byte, at) => byte | (~Number(kept[at]) & 0xff)));
        const mapped = last.unmapped().version() !== last.version();
        return mapped && this.#prefix < MAPPED_BITS ? Address.read('::fffe:ffff:ffff') : last;
    }

    /** How many leading bits every address of the range shares. */
    prefix(): number {
        return this.#prefix;
    }

    /**
     * Whether `address` is in the range. An IPv4-mapped address is matched as the IPv4 host it maps,
     * and a range within `::ffff:0:0/96` whose prefix reaches into the IPv4 part as the IPv4 range it
     * maps; every other address is in a range of its own family alone.
     */
    contains(address: Address): boolean {
        let [first, prefix] = [this.#first, this.#prefix];
        // A range whose first address is IPv4-mapped is of 96 bits or more, as it is built.
        if (first.unmapped().version() !== first.version()) {
            [first, prefix] = [first.unmapped(), prefix - MAPPED_BITS];
        }
        const ours = first.bytes();
        const theirs = address.unmapped().bytes();
        const kept = mask(ours.length, prefix);
        return (
            ours.length === theirs.length &&
            ours.every(
                (byte, at) => (byte & Number(kept[at])) === (Number(theirs[at]) & Number(kept[at])),
            )
        );
    }

    /** The first address, a slash and the prefix: `192.0.2.0/24`. */
    toString(): string {
        return `${this.#first.toString()}/${String(this.#prefix)}`;
    }
}

/** `address` with every bit past the first `prefix` cleared. */
function masked(address: Address, prefix: number): Address {
    const bytes = address.bytes();
    const kept = mask(bytes.length, prefix);
    return Address.ofBytes(bytes.map((byte, at) => byte & Number(kept[at])));
}

/** The bits of an address of `address`'s family. */
function bits(address: Address): number {
    return address.version() === 4 ? 32 : 128;
}

/** `address` as a text that sorts as addresses do, IPv4's first: a unit for its family and each byte. */
function placed(address: Address): string {
    return fromPoints([address.version(), ...address.bytes()]);
}

/** A block read from the registries. */
interface Block {
    readonly range: Range;
    readonly special: Special;
}

/** What a registry's flag says: `t` true, `f` false, and anything else that it says nothing. */
const FLAGS: ReadonlyMap<string, boolean> = new Map([
    ['t', true],
    ['f', false],
]);

/** Every block of the registries, read as the module is loaded. */
const BLOCKS: readonly Block[] = SPECIAL.split('\n').flatMap((line) => {
    const fields = line.split(' ');
    // Each registry's name and date, and the end of the text after its last line, are no block.
    if (fields.length < 3) {
        return [];
    }
    const [written, flags] = fields as [string, string];
    const flag = (at: number): boolean | undefined => FLAGS.get(flags.charAt(at));
    return [
        {
            range: Range.read(written),
            special: {
                range: written,
                name: fields.slice(2).join(' '),
                source: flag(0),
                destination: flag(1),
                forwardable: flag(2),
                globallyReachable: flag(3),
                reservedByProtocol: flag(4),
            },
        },
    ];
});

/**
 * Every range an address that is not public is in, those within another included. The block of
 * IPv4-mapped addresses is left out: an address in it is the IPv4 host it maps wherever a range is
 * matched, so the block would hold every IPv4 address there is, and each is judged as itself.
 */
const REFUSED: readonly Range[] = [
    ...HELD_BACK.map((range) => Range.read(range)),
    ...BLOCKS.filter(
        ({ range, special }) =>
            special.globallyReachable === false &&
            range.first().unmapped().version() === range.first().version(),
    ).map(({ range }) => range),
];
