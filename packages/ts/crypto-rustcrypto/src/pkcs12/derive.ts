// The keys of a PKCS#12 bundle derived from its password: RFC 7292's own derivation, which its MAC
// and its first ciphers are keyed by, and RFC 8018's PBKDF2, which is WebCrypto's.

import { type Bytes, joined, sha256, utf8 } from '@nightworksio/lunarlight-bytes';
import { type DigestHash, digestBy } from '@nightworksio/lunarlight-crypto';

import { withBytes } from '../wiping.ts';

/**
 * What RFC 7292's derivation makes bytes for, by its appendix B.3's `ID`, so that one password and
 * salt give each use bytes of its own: a key a value is encrypted under, the IV it is encrypted
 * from, and a key a MAC is taken with.
 */
const USES = { key: 1, iv: 2, mac: 3 } as const;

/** How many bytes the digest of each hash is. */
export const LENGTHS: Readonly<Record<DigestHash, number>> = {
    'SHA-1': 20,
    'SHA-256': 32,
    'SHA-384': 48,
    'SHA-512': 64,
};

/**
 * The `length` bytes RFC 7292's appendix B.2 derives for `use` from `password` and `salt` with
 * `iterations` of `hash`: the hash of a block of the identifier, the salt and the password, each
 * repeated to a whole number of blocks, hashed again `iterations` less one times; and for more bytes
 * than one hash has, the same again with each block of the salt and the password raised by the last
 * hash. The password is a `BMPString` ending in two zero bytes. Every copy it writes of the password,
 * and every hash but what is answered, is wiped once it is used.
 */
export async function derived(
    hash: DigestHash,
    use: keyof typeof USES,
    password: string,
    salt: Bytes,
    iterations: number,
    length: number,
): Promise<Bytes> {
    // SHA-256 is worked out at once, where WebCrypto answers each hash with a promise.
    const digest = (bytes: Bytes): Bytes | Promise<Bytes> =>
        hash === 'SHA-256' ? sha256(bytes) : digestBy(hash, bytes);
    const block = LENGTHS[hash] > 32 ? 128 : 64;
    const written = utf16(password);
    const unicode = joined([written, new Uint8Array(2)]);
    const repeated = filled(unicode, block);
    const held = joined([filled(salt, block), repeated]);
    const links: Bytes[] = [];
    for (let made = 0; made < length; made += LENGTHS[hash]) {
        const input = joined([new Uint8Array(block).fill(USES[use]), held]);
        let link = await digest(input);
        input.fill(0);
        for (let round = 1; round < iterations; round += 1) {
            const again = await digest(link);
            link.fill(0);
            link = again;
        }
        links.push(link);
        raise(held, block, link);
    }
    const whole = joined(links);
    const taken = whole.slice(0, length);
    for (const copy of [written, unicode, repeated, held, whole, ...links]) {
        copy.fill(0);
    }
    return taken;
}

/** `bytes` repeated to the least whole number of blocks of `block` bytes that holds them. */
function filled(bytes: Bytes, block: number): Bytes {
    const length = Math.ceil(bytes.length / block) * block;
    return Uint8Array.from({ length }, (_, at) => Number(bytes[at % bytes.length]));
}

/**
 * Adds `link`, repeated to as many bytes, and one to each big-endian number of `block` bytes that
 * `held` is made of, whose carry past its first byte is let go.
 */
function raise(held: Bytes, block: number, link: Bytes): void {
    let carry = 0;
    for (const at of Array.from(held.keys()).toReversed()) {
        const within = at % block;
        const added = within === block - 1 ? 1 : carry;
        const sum = Number(held[at]) + Number(link[within % link.length]) + added;
        held[at] = sum;
        carry = sum >> 8;
    }
}

/**
 * The `length` bytes RFC 8018's PBKDF2 derives from the UTF-8 of `password` and `salt` with
 * `iterations` of HMAC over `hash`, by WebCrypto.
 */
export async function pbkdf2(
    hash: DigestHash,
    password: string,
    salt: Bytes,
    iterations: number,
    length: number,
): Promise<Bytes> {
    return withBytes(utf8(password), async (bytes) => {
        const base = await crypto.subtle.importKey('raw', bytes, 'PBKDF2', false, ['deriveBits']);
        const asked = { name: 'PBKDF2', hash, salt, iterations };
        return new Uint8Array(await crypto.subtle.deriveBits(asked, base, 8 * length));
    });
}

/** `text` as UTF-16, big-endian: a character past the first plane in two units, as OpenSSL writes a password. */
export function utf16(text: string): Bytes {
    return Uint8Array.from({ length: text.length * 2 }, (_, at) => {
        // One unit, cut out alone, so a character past the first plane is read as its two.
        const unit = Number(text.slice(at >> 1, (at >> 1) + 1).codePointAt(0));
        return at % 2 === 0 ? unit >> 8 : unit & 0xff;
    });
}
