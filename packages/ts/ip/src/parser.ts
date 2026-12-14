// An address read from its text as the Rust crate reads it, step for step as Rust's own reader of
// `core::net` takes it, so every text is an address in both or in neither: each step either reads
// what it asks for or leaves the place where it was. A character beyond ASCII is no digit, dot or
// colon, so it stops a text at the same place a reader of its bytes stops.

/** A reader of one text, from its start. */
class Parser {
    at = 0;
    readonly text: string;

    constructor(text: string) {
        this.text = text;
    }

    /** What `step` reads, or `undefined` with the place where it was. */
    atomically<T>(step: () => T | undefined): T | undefined {
        const at = this.at;
        const read = step();
        if (read === undefined) {
            this.at = at;
        }
        return read;
    }

    /**
     * The next character, read, or `undefined` at the end, past which the step that asked for it
     * goes back to where it was.
     */
    char(): string | undefined {
        const char = this.text[this.at];
        this.at += 1;
        return char;
    }

    /** Whether the next character is `char`, which is read where it is. */
    given(char: string): boolean {
        return this.atomically(() => (this.char() === char ? true : undefined)) === true;
    }

    /** What `inner` reads, after `separator` where `index` is not the first. */
    separated<T>(separator: string, index: number, inner: () => T | undefined): T | undefined {
        return this.atomically(() => (index > 0 && !this.given(separator) ? undefined : inner()));
    }

    /**
     * A number of at most `most` digits of `radix` no larger than `largest`, a zero before a digit
     * taken only where `zeros` is.
     */
    number(radix: number, most: number, largest: number, zeros: boolean): number | undefined {
        return this.atomically(() => {
            const leading = this.text[this.at] === '0';
            let digits = 0;
            let value = 0;
            for (;;) {
                const digit = this.atomically(() => digitOf(this.char(), radix));
                if (digit === undefined) {
                    break;
                }
                value = value * radix + digit;
                digits += 1;
                if (digits > most) {
                    return undefined;
                }
            }
            if (digits === 0 || (!zeros && leading && digits > 1)) {
                return undefined;
            }
            return value <= largest ? value : undefined;
        });
    }

    /** The four bytes of an IPv4 address in dotted decimal. */
    ipv4(): number[] | undefined {
        return this.atomically(() => {
            const bytes: number[] = [];
            for (let index = 0; index < 4; index += 1) {
                const part = this.separated('.', index, () => this.number(10, 3, 0xff, false));
                if (part === undefined) {
                    return undefined;
                }
                bytes.push(part);
            }
            return bytes;
        });
    }

    /**
     * Up to `limit` groups parted by `:`, the last two of which may be an IPv4 address, and whether
     * the IPv4 address was read.
     */
    groups(limit: number): [number[], boolean] {
        const groups: number[] = [];
        for (let index = 0; index < limit; index += 1) {
            if (index < limit - 1) {
                const ipv4 = this.separated(':', index, () => this.ipv4());
                if (ipv4 !== undefined) {
                    const [a = 0, b = 0, c = 0, d = 0] = ipv4;
                    groups.push((a << 8) | b, (c << 8) | d);
                    return [groups, true];
                }
            }
            const group = this.separated(':', index, () => this.number(16, 4, 0xffff, true));
            if (group === undefined) {
                break;
            }
            groups.push(group);
        }
        return [groups, false];
    }

    /** The eight groups of an IPv6 address as RFC 4291 writes it. */
    ipv6(): number[] | undefined {
        return this.atomically(() => {
            const [head, ipv4] = this.groups(8);
            if (head.length === 8) {
                return head;
            }
            if (ipv4 || !this.given(':') || !this.given(':')) {
                return undefined;
            }
            // The `::` stands for at least one group of zeros.
            const [tail] = this.groups(8 - (head.length + 1));
            return [...head, ...new Array<number>(8 - head.length - tail.length).fill(0), ...tail];
        });
    }
}

/** The value of a digit of `radix`, or `undefined`. */
function digitOf(char: string | undefined, radix: number): number | undefined {
    if (char === undefined || !/[0-9a-fA-F]/.test(char)) {
        return undefined;
    }
    const value = Number.parseInt(char, 16);
    return value < radix ? value : undefined;
}

/** The 16 bytes of eight groups. */
function bytesOf(groups: readonly number[]): Uint8Array {
    return Uint8Array.from(groups.flatMap((group) => [group >> 8, group & 0xff]));
}

/** The 4 or 16 bytes of the address `text` is, as a whole, or `undefined`. */
export function parseAddress(text: string): Uint8Array | undefined {
    const parser = new Parser(text);
    const ipv4 = parser.ipv4();
    const read = ipv4 === undefined ? parser.ipv6() : undefined;
    if (parser.at !== text.length) {
        return undefined;
    }
    return ipv4 !== undefined ? Uint8Array.from(ipv4) : read && bytesOf(read);
}

/** The 16 bytes of the IPv6 address `text` is, as a whole, or `undefined`. */
export function parseIpv6(text: string): Uint8Array | undefined {
    const parser = new Parser(text);
    const read = parser.ipv6();
    return parser.at === text.length && read !== undefined ? bytesOf(read) : undefined;
}
