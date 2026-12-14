// A password's hash as other programs write and read it, as the Rust crate's `crypto::password`
// makes, reads and checks it: Argon2id in the PHC string format, bcrypt in its modular crypt form,
// and PBKDF2-SHA512 in the form a Qt program's settings keep.
//
// A program that writes another program's configuration, or checks the password a user set there,
// makes and checks the hash in that program's form, to the byte: each form is read as its writers
// write it and written as its readers read it. Each hash is salted with random bytes, so two hashes
// of one password differ, and costs what its parameters say, so a guess costs an attacker as much
// as a check costs the program.
//
// - Argon2id (RFC 9106), written `$argon2id$v=19$m=<KiB>,t=<passes>,p=<lanes>$<salt>$<hash>`, the
//   salt and the hash in base64 without padding. Only the `id` variant of version 19 is read; the
//   `i` and `d` variants, version 16 and a key id or associated data are `unsupported`.
// - bcrypt, written `$2b$<cost>$<salt><hash>` in bcrypt's own base64; `$2a$` and `$2y$`, which name
//   the same function, are read too and written back as they were read, and `$2x$`, which names a
//   broken one, is not. bcrypt reads at most 72 bytes of a password and stops at a NUL, so no hash
//   is made of a password longer than that or holding a NUL, rather than of a part of it the
//   caller did not choose; a password is checked as every implementation checks it, on its first
//   72 bytes.
// - PBKDF2-HMAC-SHA512 in Qt's form, `@ByteArray(<salt>:<hash>)` in standard base64. The form names
//   no count of iterations, so it is read with the count the caller's `Reading` gives, 100,000
//   where it gives none, which is the count such a program checks with. It is worked out by Web
//   Crypto; Argon2id and bcrypt, which no platform carries, are worked out here.
//
// A hash is no password, but whoever holds it can guess against it with no one watching, so it is
// held as a secret: its string, its JSON and what Node's inspector prints are a redaction, and its
// written form leaves it only as a `Secret`. A hash that is read is held to the `Reading`'s bounds
// before anything is worked out, so a stranger's text cannot make a check cost more than the caller
// allows.

import {
    type Bytes,
    HOST_RANDOM,
    type Random,
    base64,
    byteLength,
    fromBase64,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import { HoldsSecret, Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { fromBase64url } from './base64url.ts';
import { argon2id } from './password/argon2.ts';
import { bcrypt } from './password/bcrypt.ts';

/**
 * The bytes of salt a hash is made with: what the PHC string format calls the recommended length,
 * and the length bcrypt takes and no other.
 */
export const SALT_LENGTH = 16;

/** The most bytes of a password bcrypt reads. */
export const BCRYPT_MOST_BYTES = 72;

/** The most bytes of a written hash that are read. Every form within the bounds is far shorter. */
export const MOST_WRITTEN_BYTES = 256;

/** The fewest bytes of salt an Argon2id or a Qt hash is read or made with, as Argon2 takes. */
export const FEWEST_SALT_BYTES = 8;

/** The most bytes of salt an Argon2id or a Qt hash is read or made with. */
export const MOST_SALT_BYTES = 64;

/** The fewest bytes of an Argon2id hash that are read: fewer are guessed by their collisions. */
export const FEWEST_HASH_BYTES = 16;

/** The most bytes of an Argon2id hash that are read. */
export const MOST_HASH_BYTES = 64;

/** The bytes of an Argon2id hash that is made: the length every writer of the form writes. */
const ARGON2_HASH_BYTES = 32;

/** The bytes of a bcrypt hash: the first 23 of the 24 it encrypts, as every writer writes. */
const BCRYPT_HASH_BYTES = 23;

/** The bytes of a Qt hash: one block of SHA-512. */
const QT_HASH_BYTES = 64;

/** The most lanes Argon2 splits its memory into. */
const MOST_LANES = 0xff_ffff;

/** The largest number a parameter is: the Rust crate holds each in 32 bits. */
const MOST_PARAMETER = 0xffff_ffff;

/** Argon2id, version 19. */
export interface Argon2id {
    readonly name: 'argon2id';
    /** The memory each hash takes, in KiB, at least eight for each lane. */
    readonly memory: number;
    /** The passes over that memory, at least one. */
    readonly passes: number;
    /** The lanes the memory is split into, at least one. */
    readonly lanes: number;
}

/** bcrypt. */
export interface Bcrypt {
    readonly name: 'bcrypt';
    /** The cost, 4 to 31: the function runs 2^cost rounds. */
    readonly cost: number;
}

/** PBKDF2-HMAC-SHA512 in Qt's form. */
export interface QtPbkdf2Sha512 {
    readonly name: 'qt-pbkdf2-sha512';
    /** The iterations, at least one. */
    readonly iterations: number;
}

/** How a password is hashed, and what each hash costs, by the name the Rust crate gives it. */
export type Hashing = Argon2id | Bcrypt | QtPbkdf2Sha512;

/** Argon2id at OWASP's parameters: 19 MiB of memory, two passes and one lane. */
export const ARGON2ID: Argon2id = Object.freeze({
    name: 'argon2id',
    memory: 19_456,
    passes: 2,
    lanes: 1,
});

/** bcrypt at cost 10, the cost PHP and most programs that write bcrypt make it at. */
export const BCRYPT: Bcrypt = Object.freeze({ name: 'bcrypt', cost: 10 });

/** Qt's PBKDF2-SHA512 at the 100,000 iterations a Qt program checks it with. */
export const QT_PBKDF2_SHA512: QtPbkdf2Sha512 = Object.freeze({
    name: 'qt-pbkdf2-sha512',
    iterations: 100_000,
});

/**
 * The bounds a hash is read within, and how a Qt hash is read. A hash that is read was written by
 * someone else, and checking a password against it costs what it says: these bounds keep that cost
 * the caller's.
 */
export interface Reading {
    /** The most memory of an Argon2id hash, in KiB. */
    readonly memory: number;
    /** The most passes of an Argon2id hash. */
    readonly passes: number;
    /** The most lanes of an Argon2id hash. */
    readonly lanes: number;
    /** The highest cost of a bcrypt hash. */
    readonly cost: number;
    /** The iterations a Qt hash is read with. */
    readonly qtIterations: number;
}

/**
 * The bounds by default: Argon2id of at most 256 MiB, 32 passes and 16 lanes, bcrypt of at most
 * cost 16, and a Qt hash read at 100,000 iterations.
 */
export const READING: Reading = Object.freeze({
    memory: 262_144,
    passes: 32,
    lanes: 16,
    cost: 16,
    qtIterations: 100_000,
});

/** Why a hash is not read or made, by the name a vector expects. */
export type PasswordReason =
    | 'malformed'
    | 'unsupported'
    | 'too_costly'
    | 'invalid'
    | 'too_long'
    | 'nul_byte'
    | 'unsalted';

const SAYS: Readonly<Record<PasswordReason, string>> = {
    malformed: 'the text is not a password hash in a form that is read here',
    unsupported:
        'the hash is of a variant or a version not read here: Argon2id is read at version 19',
    too_costly: 'the hash costs more to check than is allowed here',
    invalid: 'no hash is made with these parameters or this salt',
    too_long: `the password is longer than the ${BCRYPT_MOST_BYTES} bytes bcrypt reads`,
    nul_byte: 'the password holds a NUL, where bcrypt stops reading',
    unsalted: 'no random bytes could be drawn for the salt',
};

/**
 * A hash that is not read or made, and why. It names what is wrong and never the password or the
 * hash. A value that is wrong, so a `TypeError`.
 */
export class PasswordError extends TypeError {
    override readonly name = 'PasswordError';
    /** Why, by the name a vector expects. */
    readonly kind: PasswordReason;

    constructor(kind: PasswordReason) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/** The alphabets the forms write base64 in, and base64url's, which each is read through. */
const STANDARD = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const BCRYPT_ALPHABET = './ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
const URL = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';

/**
 * `text` with each character of `from` as the one at its place in `to`, or nothing where one is not
 * in `from`.
 */
function translated(text: string, from: string, to: string): string | undefined {
    let out = '';
    for (const character of text) {
        const at = from.indexOf(character);
        if (at < 0) {
            return undefined;
        }
        out += to.charAt(at);
    }
    return out;
}

/** `bytes` in base64 of `alphabet` without padding. */
function unpadded(bytes: Uint8Array, alphabet: string): string {
    return translated(base64(bytes, false), STANDARD, alphabet) ?? '';
}

/**
 * The bytes `text` writes in base64 of `alphabet` without padding, as an encoder writes them, or a
 * `malformed` refusal: no other character, no length a byte cannot end at, and no bit set past the
 * last byte.
 */
function fromUnpadded(text: string, alphabet: string): Bytes {
    const read = fromBase64url(translated(text, alphabet, URL) ?? '=');
    if (read === undefined) {
        throw new PasswordError('malformed');
    }
    return read;
}

/** Whether `value` is a whole number a parameter holds, from `least` up. */
function whole(value: number, least: number, most = MOST_PARAMETER): boolean {
    return Number.isInteger(value) && value >= least && value <= most;
}

/** Whether a hash is made with `hashing`'s parameters at all. */
function valid(hashing: Hashing): boolean {
    switch (hashing.name) {
        case 'argon2id':
            return (
                whole(hashing.memory, 0) &&
                whole(hashing.passes, 1) &&
                whole(hashing.lanes, 1, MOST_LANES) &&
                hashing.lanes * 8 <= hashing.memory
            );
        case 'bcrypt':
            return whole(hashing.cost, 4, 31);
        case 'qt-pbkdf2-sha512':
            return whole(hashing.iterations, 1);
        default:
            return false;
    }
}

/**
 * `hashing` with its own parameters alone, frozen, so that what a caller passed in is not held and
 * two of one hashing are written alike.
 */
function copied(hashing: Hashing): Hashing {
    switch (hashing.name) {
        case 'argon2id': {
            const { memory, passes, lanes } = hashing;
            return Object.freeze({ name: hashing.name, memory, passes, lanes });
        }
        case 'bcrypt':
            return Object.freeze({ name: hashing.name, cost: hashing.cost });
        case 'qt-pbkdf2-sha512':
            return Object.freeze({ name: hashing.name, iterations: hashing.iterations });
    }
}

/** Whether a hash costs no more than `reading` allows. */
function within(hashing: Hashing, reading: Reading): boolean {
    switch (hashing.name) {
        case 'argon2id':
            return (
                hashing.memory <= reading.memory &&
                hashing.passes <= reading.passes &&
                hashing.lanes <= reading.lanes
            );
        case 'bcrypt':
            return hashing.cost <= reading.cost;
        case 'qt-pbkdf2-sha512':
            return true;
    }
}

/** Whether an Argon2id or a Qt hash is made with a salt of `length` bytes. */
function saltBetween(length: number): boolean {
    return length >= FEWEST_SALT_BYTES && length <= MOST_SALT_BYTES;
}

/** Whether a salt and a hash of these lengths are of the form `hashing` writes. */
function lengthsFit(hashing: Hashing, salt: number, hash: number): boolean {
    switch (hashing.name) {
        case 'argon2id':
            return saltBetween(salt) && hash >= FEWEST_HASH_BYTES && hash <= MOST_HASH_BYTES;
        case 'bcrypt':
            return salt === SALT_LENGTH && hash === BCRYPT_HASH_BYTES;
        case 'qt-pbkdf2-sha512':
            return saltBetween(salt) && hash === QT_HASH_BYTES;
    }
}

/** The `length` bytes `hashing` derives from `password` and `salt`. */
async function derived(
    hashing: Hashing,
    password: Uint8Array,
    salt: Uint8Array,
    length: number,
): Promise<Bytes> {
    switch (hashing.name) {
        case 'argon2id':
            return argon2id(password, salt, hashing.memory, hashing.passes, hashing.lanes, length);
        case 'bcrypt':
            return bcrypt(hashing.cost, salt, password).slice(0, length);
        case 'qt-pbkdf2-sha512': {
            const raw = new Uint8Array(password);
            const key = await crypto.subtle.importKey('raw', raw, 'PBKDF2', false, ['deriveBits']);
            const parameters = {
                name: 'PBKDF2',
                hash: 'SHA-512',
                salt: new Uint8Array(salt),
                iterations: hashing.iterations,
            };
            return new Uint8Array(await crypto.subtle.deriveBits(parameters, key, 8 * length));
        }
    }
}

/** The number `text` writes in decimal, as the PHC string format writes one, or a refusal. */
function decimal(text: string): number {
    const value = /^(?:0|[1-9][0-9]*)$/.test(text) ? Number(text) : Number.NaN;
    if (!(value <= MOST_PARAMETER)) {
        throw new PasswordError('malformed');
    }
    return value;
}

/** The number `text` writes after the `name` it starts with. */
function namedDecimal(text: string, name: string): number {
    if (!text.startsWith(name)) {
        throw new PasswordError('malformed');
    }
    return decimal(text.slice(name.length));
}

/** What a written hash holds: how it was made, a bcrypt prefix's letter, the salt and the hash. */
interface Read {
    readonly hashing: Hashing;
    readonly letter: string;
    readonly salt: Bytes;
    readonly hash: Bytes;
}

/**
 * What a PHC string holds, after its `$argon2`: the variant, the version, the parameters in their
 * order, the salt and the hash.
 */
function argon2Read(rest: string): Read {
    const fields = rest.split('$');
    const [variant, version = '', parameters = '', salt = '', hash = ''] = fields;
    if (variant === 'id' && fields.length === 4 && version.startsWith('m=')) {
        // A string without a version is of version 16.
        throw new PasswordError('unsupported');
    }
    if (variant === 'i' || variant === 'd') {
        throw new PasswordError('unsupported');
    }
    if (variant !== 'id' || fields.length !== 5 || !version.startsWith('v=')) {
        throw new PasswordError('malformed');
    }
    if (decimal(version.slice(2)) !== 19) {
        throw new PasswordError('unsupported');
    }
    const named = parameters.split(',');
    const [memory = '', passes = '', lanes = ''] = named;
    if (
        named.length > 3 &&
        named.slice(3).every((one) => one.startsWith('keyid=') || one.startsWith('data='))
    ) {
        throw new PasswordError('unsupported');
    }
    if (named.length !== 3) {
        throw new PasswordError('malformed');
    }
    return {
        hashing: {
            name: 'argon2id',
            memory: namedDecimal(memory, 'm='),
            passes: namedDecimal(passes, 't='),
            lanes: namedDecimal(lanes, 'p='),
        },
        letter: 'b',
        salt: fromUnpadded(salt, STANDARD),
        hash: fromUnpadded(hash, STANDARD),
    };
}

/**
 * What a bcrypt string holds, after its `$2`: the letter of its version, its cost in two digits,
 * and 22 characters of salt and 31 of hash.
 */
function bcryptRead(rest: string): Read {
    const letter = rest.charAt(0);
    if (letter === 'x') {
        throw new PasswordError('unsupported');
    }
    const after = rest.slice(1);
    const cost = /^\$([0-9]{2})\$$/.exec(after.slice(0, 4))?.[1];
    if (!['a', 'b', 'y'].includes(letter) || after.length !== 57 || cost === undefined) {
        throw new PasswordError('malformed');
    }
    return {
        hashing: { name: 'bcrypt', cost: Number(cost) },
        letter,
        salt: fromUnpadded(after.slice(4, 26), BCRYPT_ALPHABET),
        hash: fromUnpadded(after.slice(26), BCRYPT_ALPHABET),
    };
}

/**
 * What Qt's form holds, after its `@ByteArray(`: the salt and the hash in standard base64, a colon
 * between them, and the closing parenthesis, read at `iterations`.
 */
function qtRead(rest: string, iterations: number): Read {
    const inner = rest.slice(0, -1);
    const colon = inner.indexOf(':');
    if (!rest.endsWith(')') || colon < 0) {
        throw new PasswordError('malformed');
    }
    const [salt, hash] = [fromBase64(inner.slice(0, colon)), fromBase64(inner.slice(colon + 1))];
    if (salt === undefined || hash === undefined) {
        throw new PasswordError('malformed');
    }
    return { hashing: { name: 'qt-pbkdf2-sha512', iterations }, letter: 'b', salt, hash };
}

/**
 * A password's hash, with the salt and the parameters it was made with.
 *
 * Its string, its JSON and what Node's inspector prints are a redaction; the hash leaves it only
 * through {@link PasswordHash.written}, as a `Secret`.
 */
export class PasswordHash extends HoldsSecret {
    readonly #hashing: Hashing;
    /** The letter of a bcrypt hash's prefix, kept so that it is written back as it was read. */
    readonly #letter: string;
    readonly #salt: Bytes;

    private constructor(read: Read) {
        super(SecretBytes.of(read.hash));
        this.#hashing = copied(read.hashing);
        this.#letter = read.letter;
        this.#salt = new Uint8Array(read.salt);
    }

    /**
     * The hash `text` writes, in any of the three forms, held to the bounds of {@link READING},
     * each moved where `reading` names it, with a Qt hash read at its iterations.
     *
     * @throws {PasswordError} `malformed` where the text is none of the forms or is longer than
     *   {@link MOST_WRITTEN_BYTES}, `unsupported` where it is a form of another variant or
     *   version, `invalid` where no hash is made with its parameters, salt or hash, and
     *   `too_costly` where it costs more than the bounds allow. They are asked in that order.
     */
    static read(text: string, reading: Partial<Reading> = {}): PasswordHash {
        const bounds: Reading = { ...READING, ...reading };
        if (byteLength(text) > MOST_WRITTEN_BYTES) {
            throw new PasswordError('malformed');
        }
        let read: Read;
        if (text.startsWith('$argon2')) {
            read = argon2Read(text.slice('$argon2'.length));
        } else if (text.startsWith('$2')) {
            read = bcryptRead(text.slice('$2'.length));
        } else if (text.startsWith('@ByteArray(')) {
            read = qtRead(text.slice('@ByteArray('.length), bounds.qtIterations);
        } else {
            throw new PasswordError('malformed');
        }
        if (
            !valid(read.hashing) ||
            !lengthsFit(read.hashing, read.salt.length, read.hash.length)
        ) {
            throw new PasswordError('invalid');
        }
        if (!within(read.hashing, bounds)) {
            throw new PasswordError('too_costly');
        }
        return new PasswordHash(read);
    }

    /**
     * `password` hashed as `hashing` says, salted with {@link SALT_LENGTH} bytes drawn from
     * `random`, the host's own where none is given.
     *
     * @throws {PasswordError} `unsalted` where `random` has no bytes for the salt, and otherwise as
     *   {@link PasswordHash.salted}.
     */
    static async make(
        hashing: Hashing,
        password: Secret,
        random: Random = HOST_RANDOM,
    ): Promise<PasswordHash> {
        const salt = new Uint8Array(SALT_LENGTH);
        try {
            random(salt);
        } catch {
            throw new PasswordError('unsalted');
        }
        return PasswordHash.salted(hashing, password, salt);
    }

    /**
     * `password` hashed as `hashing` says with the `salt` given: the same hash every time, for a
     * caller that keeps its own source of salt, and for a test.
     *
     * @throws {PasswordError} `invalid` where no hash is made with `hashing`'s parameters or with a
     *   salt of this length: bcrypt takes 16 bytes, and the others 8 to 64. For bcrypt, `too_long`
     *   where the password is longer than the 72 bytes it reads, and `nul_byte` where it holds a
     *   NUL.
     */
    static async salted(
        hashing: Hashing,
        password: Secret,
        salt: Uint8Array,
    ): Promise<PasswordHash> {
        const bytes = utf8(password.expose());
        let length = ARGON2_HASH_BYTES;
        let saltFits = saltBetween(salt.length);
        if (hashing.name === 'bcrypt') {
            if (bytes.length > BCRYPT_MOST_BYTES) {
                throw new PasswordError('too_long');
            }
            if (bytes.includes(0)) {
                throw new PasswordError('nul_byte');
            }
            [length, saltFits] = [BCRYPT_HASH_BYTES, salt.length === SALT_LENGTH];
        } else if (hashing.name === 'qt-pbkdf2-sha512') {
            length = QT_HASH_BYTES;
        }
        if (!valid(hashing) || !saltFits) {
            throw new PasswordError('invalid');
        }
        const hash = await derived(hashing, bytes, salt, length);
        bytes.fill(0);
        return new PasswordHash({ hashing, letter: 'b', salt: new Uint8Array(salt), hash });
    }

    /** How it was made. */
    hashing(): Hashing {
        return this.#hashing;
    }

    /** The hash in its form, as the program that reads it reads it: whoever holds it can guess. */
    written(): Secret {
        const [salt, hash] = [this.#salt, this.exposeSecret().expose()];
        const hashing = this.#hashing;
        switch (hashing.name) {
            case 'argon2id': {
                const { memory, passes, lanes } = hashing;
                const parameters = `m=${memory},t=${passes},p=${lanes}`;
                const [s, h] = [unpadded(salt, STANDARD), unpadded(hash, STANDARD)];
                return Secret.of(`$argon2id$v=19$${parameters}$${s}$${h}`);
            }
            case 'bcrypt': {
                const cost = String(hashing.cost).padStart(2, '0');
                const [s, h] = [unpadded(salt, BCRYPT_ALPHABET), unpadded(hash, BCRYPT_ALPHABET)];
                return Secret.of(`$2${this.#letter}$${cost}$${s}${h}`);
            }
            case 'qt-pbkdf2-sha512':
                return Secret.of(`@ByteArray(${base64(salt)}:${base64(hash)})`);
        }
    }

    /**
     * Whether `password` is the one this was made of, the hash compared in time that says nothing
     * of where it differs. A bcrypt hash is checked on the first 72 bytes of the password, as every
     * implementation checks it, and a password holding a NUL does not check against one, since
     * bcrypt would have stopped reading it there.
     */
    async verifies(password: Secret): Promise<boolean> {
        const bytes = utf8(password.expose());
        if (this.#hashing.name === 'bcrypt' && bytes.includes(0)) {
            return false;
        }
        const kept = this.exposeSecret();
        const hash = await derived(this.#hashing, bytes, this.#salt, kept.expose().length);
        bytes.fill(0);
        return SecretBytes.of(hash).sameAs(kept);
    }

    /**
     * Whether `other` was made the same way, with the same salt and the same hash, which is
     * compared in time that says nothing of where it differs.
     */
    sameAs(other: PasswordHash): boolean {
        return (
            JSON.stringify(this.#hashing) === JSON.stringify(other.#hashing) &&
            this.#letter === other.#letter &&
            base64(this.#salt) === base64(other.#salt) &&
            this.exposeSecret().sameAs(other.exposeSecret())
        );
    }
}
