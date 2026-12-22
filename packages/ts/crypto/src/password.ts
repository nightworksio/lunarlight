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
//   no count of iterations, so it is read with the count the caller gives, `QT_ITERATIONS` where
//   it gives none, which is the count such a program checks with. It is worked out by Web Crypto,
//   which a host may hold to fewer iterations than a hash names (Cloudflare Workers does), and
//   such a refusal is a `too_costly` one; Argon2id and bcrypt, which no platform carries, are
//   worked out here.
//
// A hash that is made is held to a floor of cost, below which a guess is cheap enough to try every
// common password: Argon2id of `FLOOR_ARGON2_WORK` KiB-passes, OWASP's lowest setting of 7 MiB and
// five passes, bcrypt at `FLOOR_BCRYPT_COST`, and Qt's form at `FLOOR_QT_ITERATIONS`. A hash below
// it is made only where the caller says so by name, with `belowFloor`, for a test or to match a
// system whose hashes are cheaper. A hash that is read is not held to the floor: a password set
// long ago still checks, and `meetsFloor` tells the caller to make it again.
//
// A hash is no password, but whoever holds it can guess against it with no one watching, so it is
// held as a secret: its string, its JSON and what Node's inspector prints are a redaction, and its
// written form leaves it only as a `Secret`. A hash that is read is held to its `Limits` before
// anything is worked out, so a stranger's text cannot make a check cost more than the caller
// allows.

import {
    type Bytes,
    HOST_RANDOM,
    type Random,
    byteLength,
    counts,
    utf8,
    wholeWithin,
} from '@nightworksio/lunarlight-bytes';
import {
    base64,
    BASE64_ALPHABET,
    BASE64URL_ALPHABET,
    fromBase64,
    fromBase64url,
} from '@nightworksio/lunarlight-encoding';
import { HoldsSecret, Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

import { argon2id } from './password/argon2.ts';
import { bcrypt } from './password/bcrypt.ts';

/**
 * The bytes of salt a hash is made with: what the PHC string format calls the recommended length,
 * and the length bcrypt takes and no other.
 */
export const SALT_LENGTH = 16;

/** The most bytes of a password bcrypt reads. */
export const MOST_BCRYPT_BYTES = 72;

/**
 * The fewest characters of a password a person chooses, for a program that sets no other: the
 * eight NIST's SP 800-63B asks of one. No hash is held to it; it is the bound whoever takes a new
 * password holds it to before one is made.
 */
export const FEWEST_PASSWORD_CHARS = 8;

/**
 * The most bytes of a password that is chosen or checked, for a program that sets no other: far
 * past any passphrase, and short enough that hashing one is no work a stranger can make large.
 */
export const MOST_PASSWORD_BYTES = 1024;

/**
 * The iterations a Qt hash is made and read at where the caller names no other count: the count a
 * Qt program checks with.
 */
export const QT_ITERATIONS = 100_000;

/** The most bytes of a written hash that are read. Every form within the limits is far shorter. */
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
const MOST_LANES = 0xff_ff_ff;

/** The largest number a parameter is: the Rust crate holds each in 32 bits. */
const MOST_PARAMETER = 0xff_ff_ff_ff;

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
    iterations: QT_ITERATIONS,
});

/**
 * The least work of an Argon2id hash that is made, its memory in KiB times its passes: OWASP's
 * lowest setting, 7 MiB (7,168 KiB) and five passes, and each of the others it lists, more memory
 * for fewer passes.
 */
export const FLOOR_ARGON2_WORK = 35_840;

/** The least cost of a bcrypt hash that is made, the one OWASP gives and most programs make it at. */
export const FLOOR_BCRYPT_COST = 10;

/** The fewest iterations of a Qt hash that is made, a tenth of the `QT_ITERATIONS` it checks with. */
export const FLOOR_QT_ITERATIONS = 10_000;

/**
 * How a hash is made: a {@link Hashing}, held to the floor of cost unless {@link belowFloor} says
 * otherwise. A `Hashing` given where a `Making` is taken is held to the floor.
 */
export interface Making {
    /** How the hash is made. */
    readonly hashing: Hashing;
    /** Whether it is refused where it costs less than the floor. */
    readonly floored: boolean;
}

/**
 * `hashing`, made even where it costs less than the floor ({@link FLOOR_ARGON2_WORK},
 * {@link FLOOR_BCRYPT_COST} and {@link FLOOR_QT_ITERATIONS}). It is for a test, which makes hashes
 * by the hundred, and for a program that writes hashes another system checks at a lower cost it
 * cannot change. A hash made so is as cheap to guess against as its cost says.
 */
export function belowFloor(hashing: Hashing): Making {
    return Object.freeze({ hashing, floored: false });
}

/**
 * Whether a hash made as `hashing` says costs at least the floor. A hash that is read is not held
 * to the floor, so that a password set long ago still checks; a caller that asks this of
 * {@link PasswordHash.hashing} after the password checks knows to make the hash again.
 */
export function meetsFloor(hashing: Hashing): boolean {
    switch (hashing.name) {
        case 'argon2id':
            return hashing.memory * hashing.passes >= FLOOR_ARGON2_WORK;
        case 'bcrypt':
            return hashing.cost >= FLOOR_BCRYPT_COST;
        case 'qt-pbkdf2-sha512':
            return hashing.iterations >= FLOOR_QT_ITERATIONS;
    }
}

/**
 * The bounds a hash is read within, as in Rust: Argon2id of at most 256 MiB, 32 passes and 16
 * lanes, and bcrypt of at most cost 16. A hash that is read was written by someone else, and
 * checking a password against it costs what it says: these bounds keep that cost the caller's.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #memory: number;
    readonly #passes: number;
    readonly #lanes: number;
    readonly #cost: number;

    /**
     * Argon2id of at most `memory` KiB, `passes` passes and `lanes` lanes, and bcrypt of at most
     * `cost`.
     *
     * @throws {RangeError} where one is not a whole number, or is negative
     */
    constructor(memory = 262_144, passes = 32, lanes = 16, cost = 16) {
        [this.#memory, this.#passes, this.#lanes, this.#cost] = counts(memory, passes, lanes, cost);
    }

    /**
     * The same limits, with Argon2id's memory at most `memory` KiB.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    memory(memory: number): Limits {
        return new Limits(memory, this.#passes, this.#lanes, this.#cost);
    }

    /**
     * The same limits, with Argon2id's passes at most `passes`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    passes(passes: number): Limits {
        return new Limits(this.#memory, passes, this.#lanes, this.#cost);
    }

    /**
     * The same limits, with Argon2id's lanes at most `lanes`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    lanes(lanes: number): Limits {
        return new Limits(this.#memory, this.#passes, lanes, this.#cost);
    }

    /**
     * The same limits, with bcrypt's cost at most `cost`.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    cost(cost: number): Limits {
        return new Limits(this.#memory, this.#passes, this.#lanes, cost);
    }

    /** The most memory of an Argon2id hash that is read, in KiB. */
    mostMemory(): number {
        return this.#memory;
    }

    /** The most passes of an Argon2id hash that is read. */
    mostPasses(): number {
        return this.#passes;
    }

    /** The most lanes of an Argon2id hash that is read. */
    mostLanes(): number {
        return this.#lanes;
    }

    /** The highest cost of a bcrypt hash that is read. */
    mostCost(): number {
        return this.#cost;
    }
}

/** Why a hash is not read or made, by the name a vector expects. */
export type PasswordReason =
    | 'malformed'
    | 'unsupported'
    | 'too_costly'
    | 'invalid'
    | 'below_floor'
    | 'too_long'
    | 'nul_byte'
    | 'unsalted';

const SAYS: Readonly<Record<PasswordReason, string>> = {
    malformed: 'the text is not a password hash in a form that is read here',
    unsupported:
        'the hash is of a variant or a version not read here: Argon2id is read at version 19',
    too_costly: 'the hash costs more to check than is allowed here',
    invalid: 'no hash is made with these parameters or this salt',
    below_floor: `the hash would cost less than the floor: Argon2id of ${FLOOR_ARGON2_WORK} KiB times its passes, such as 7 MiB and five passes, bcrypt at cost ${FLOOR_BCRYPT_COST}, or Qt's form at ${FLOOR_QT_ITERATIONS} iterations`,
    too_long: `the password is longer than the ${MOST_BCRYPT_BYTES} bytes bcrypt reads`,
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

    /** Refused for `kind`, where `cause` is what the host threw, if it threw. */
    constructor(kind: PasswordReason, options?: ErrorOptions) {
        super(SAYS[kind], options);
        this.kind = kind;
    }
}

/**
 * bcrypt's alphabet, which its form writes base64 in beside the standard one, and which is read
 * through base64url's.
 */
const BCRYPT_ALPHABET = './ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';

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

/**
 * `bytes` in base64 of `alphabet` without padding: each character of standard Base64 as the one at
 * its place in `alphabet`.
 */
function unpadded(bytes: Uint8Array, alphabet: string): string {
    // The padding is no character of the alphabet, and is written as none.
    const standard = base64(bytes);
    return Array.from(standard, (character) =>
        alphabet.charAt(BASE64_ALPHABET.indexOf(character)),
    ).join('');
}

/**
 * The bytes `text` writes in base64 of `alphabet` without padding, as an encoder writes them, or a
 * `malformed` refusal: no other character, no length a byte cannot end at, and no bit set past the
 * last byte.
 */
function fromUnpadded(text: string, alphabet: string): Bytes {
    const read = fromBase64url(translated(text, alphabet, BASE64URL_ALPHABET) ?? '=');
    if (read === undefined) {
        throw new PasswordError('malformed');
    }
    return read;
}

/** Whether `value` is a whole number a parameter holds, from `least` up. */
function whole(value: number, least: number): boolean {
    return wholeWithin(value, least, MOST_PARAMETER);
}

/** Whether a hash is made with `hashing`'s parameters at all. */
function valid(hashing: Hashing): boolean {
    switch (hashing.name) {
        case 'argon2id':
            return (
                whole(hashing.memory, 0) &&
                whole(hashing.passes, 1) &&
                wholeWithin(hashing.lanes, 1, MOST_LANES) &&
                hashing.lanes * 8 <= hashing.memory
            );
        case 'bcrypt':
            return wholeWithin(hashing.cost, 4, 31);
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

/** Whether a hash costs no more than `limits` allow. */
function within(hashing: Hashing, limits: Limits): boolean {
    switch (hashing.name) {
        case 'argon2id':
            return (
                hashing.memory <= limits.mostMemory() &&
                hashing.passes <= limits.mostPasses() &&
                hashing.lanes <= limits.mostLanes()
            );
        case 'bcrypt':
            return hashing.cost <= limits.mostCost();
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
            // Its form is read as 22 characters of salt and 31 of hash, which are 16 bytes and 23.
            return true;
        case 'qt-pbkdf2-sha512':
            return saltBetween(salt) && hash === QT_HASH_BYTES;
    }
}

/**
 * The `length` bytes `hashing` derives from `password` and `salt`.
 *
 * @throws {PasswordError} `too_costly` where Web Crypto refuses a Qt hash's PBKDF2: a host may
 *   hold it to fewer iterations than the hash names, as Cloudflare Workers does, and what it
 *   threw is the cause.
 */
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
            const parameters = {
                name: 'PBKDF2',
                hash: 'SHA-512',
                salt: new Uint8Array(salt),
                iterations: hashing.iterations,
            };
            try {
                const key = await crypto.subtle.importKey('raw', raw, 'PBKDF2', false, [
                    'deriveBits',
                ]);
                return new Uint8Array(await crypto.subtle.deriveBits(parameters, key, 8 * length));
            } catch (cause) {
                throw new PasswordError('too_costly', { cause });
            } finally {
                raw.fill(0);
            }
        }
    }
}

/** The number `text` writes in decimal, as the PHC string format writes one, or a refusal. */
function decimal(text: string): number {
    const value = /^(?:0|[1-9]\d*)$/.test(text) ? Number(text) : Number.NaN;
    if (Number.isNaN(value) || value > MOST_PARAMETER) {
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
    const [variant, ...fields] = rest.split('$');
    // A string without a version is of version 16: its parameters stand where the version would.
    if (variant === 'id' && fields.length === 3 && fields[0]?.startsWith('m=')) {
        throw new PasswordError('unsupported');
    }
    if (variant === 'i' || variant === 'd') {
        throw new PasswordError('unsupported');
    }
    if (variant !== 'id' || fields.length !== 4) {
        throw new PasswordError('malformed');
    }
    const [version, parameters, salt, hash] = fields as [string, string, string, string];
    if (!version.startsWith('v=')) {
        throw new PasswordError('malformed');
    }
    if (decimal(version.slice(2)) !== 19) {
        throw new PasswordError('unsupported');
    }
    const named = parameters.split(',');
    if (
        named.length > 3 &&
        named.slice(3).every((one) => one.startsWith('keyid=') || one.startsWith('data='))
    ) {
        throw new PasswordError('unsupported');
    }
    if (named.length !== 3) {
        throw new PasswordError('malformed');
    }
    const [memory, passes, lanes] = named as [string, string, string];
    return {
        hashing: {
            name: 'argon2id',
            memory: namedDecimal(memory, 'm='),
            passes: namedDecimal(passes, 't='),
            lanes: namedDecimal(lanes, 'p='),
        },
        letter: 'b',
        salt: fromUnpadded(salt, BASE64_ALPHABET),
        hash: fromUnpadded(hash, BASE64_ALPHABET),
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
    // The cost is two digits between two `$`. A `$` past the first four characters is in the salt
    // or the hash, which refuse it, so the first such digits are the cost where any are.
    const cost = /\$(\d{2})\$/.exec(after)?.[1];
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
     * The hash `text` writes, in any of the three forms, held to `limits`, with a Qt hash read at
     * `qtIterations`, for a program that checks it with another count than {@link QT_ITERATIONS}:
     * the form names none.
     *
     * @throws {PasswordError} `malformed` where the text is none of the forms or is longer than
     *   {@link MOST_WRITTEN_BYTES}, `unsupported` where it is a form of another variant or
     *   version, `invalid` where no hash is made with its parameters, salt or hash, and
     *   `too_costly` where it costs more than the limits allow. They are asked in that order.
     */
    static read(
        text: string,
        limits: Limits = new Limits(),
        qtIterations: number = QT_ITERATIONS,
    ): PasswordHash {
        if (byteLength(text) > MOST_WRITTEN_BYTES) {
            throw new PasswordError('malformed');
        }
        let read: Read;
        if (text.startsWith('$argon2')) {
            read = argon2Read(text.slice('$argon2'.length));
        } else if (text.startsWith('$2')) {
            read = bcryptRead(text.slice('$2'.length));
        } else if (text.startsWith('@ByteArray(')) {
            read = qtRead(text.slice('@ByteArray('.length), qtIterations);
        } else {
            throw new PasswordError('malformed');
        }
        if (!valid(read.hashing) || !lengthsFit(read.hashing, read.salt.length, read.hash.length)) {
            throw new PasswordError('invalid');
        }
        if (!within(read.hashing, limits)) {
            throw new PasswordError('too_costly');
        }
        return new PasswordHash(read);
    }

    /**
     * `password` hashed as `making` says, salted with {@link SALT_LENGTH} bytes drawn from
     * `random`, the host's own where none is given: a {@link Hashing}, held to the floor of cost,
     * or one made with {@link belowFloor}.
     *
     * @throws {PasswordError} `unsalted` where `random` has no bytes for the salt, and otherwise as
     *   {@link PasswordHash.salted}.
     */
    static async make(
        making: Hashing | Making,
        password: Secret,
        random: Random = HOST_RANDOM,
    ): Promise<PasswordHash> {
        const salt = new Uint8Array(SALT_LENGTH);
        try {
            random(salt);
        } catch {
            throw new PasswordError('unsalted');
        }
        return PasswordHash.salted(making, password, salt);
    }

    /**
     * `password` hashed as `making` says with the `salt` given: the same hash every time, for a
     * caller that keeps its own source of salt, and for a test.
     *
     * @throws {PasswordError} For bcrypt, `too_long` where the password is longer than the 72 bytes
     *   it reads, and `nul_byte` where it holds a NUL. `invalid` where no hash is made with the
     *   parameters or with a salt of this length: bcrypt takes 16 bytes, and the others 8 to 64.
     *   `below_floor` where the hash would cost less than the floor and `making` holds it there.
     *   They are asked in that order. For a Qt hash, `too_costly` where the host's Web Crypto
     *   refuses its iterations.
     */
    static async salted(
        making: Hashing | Making,
        password: Secret,
        salt: Uint8Array,
    ): Promise<PasswordHash> {
        const { hashing, floored } =
            'floored' in making ? making : { hashing: making, floored: true };
        const bytes = utf8(password.expose());
        try {
            let length = ARGON2_HASH_BYTES;
            let saltFits = saltBetween(salt.length);
            if (hashing.name === 'bcrypt') {
                if (bytes.length > MOST_BCRYPT_BYTES) {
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
            if (floored && !meetsFloor(hashing)) {
                throw new PasswordError('below_floor');
            }
            const hash = await derived(hashing, bytes, salt, length);
            return new PasswordHash({ hashing, letter: 'b', salt: new Uint8Array(salt), hash });
        } finally {
            bytes.fill(0);
        }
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
                const [s, h] = [unpadded(salt, BASE64_ALPHABET), unpadded(hash, BASE64_ALPHABET)];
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
     *
     * @throws {PasswordError} `too_costly` where the host's Web Crypto refuses a Qt hash's
     *   iterations, as Cloudflare Workers does above a cap of its own.
     */
    async verifies(password: Secret): Promise<boolean> {
        const bytes = utf8(password.expose());
        try {
            if (this.#hashing.name === 'bcrypt' && bytes.includes(0)) {
                return false;
            }
            const kept = this.exposeSecret();
            const hash = await derived(this.#hashing, bytes, this.#salt, kept.expose().length);
            return SecretBytes.of(hash).sameAs(kept);
        } finally {
            bytes.fill(0);
        }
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
