import { inspect } from 'node:util';
import { utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { password } from '../src/index.ts';
import { blake2b } from '../src/password/argon2.ts';
import { bcrypt } from '../src/password/bcrypt.ts';
import { counting } from '../../tools/counting.ts';
import { leftovers } from '../../tools/leftovers.ts';
import { quick } from '../../tools/quick.ts';

// Held to the answers the Rust crate's unit tests hold it to; the shared vectors hold the rest.

const { Limits, PasswordError, PasswordHash, QT_ITERATIONS, belowFloor } = password;

/**
 * An Argon2id hash of `correct horse battery staple` at 64 KiB, one pass and one lane, salted with
 * the bytes 0 to 15, as OpenSSL and libsodium make it.
 */
const ARGON2ID =
    '$argon2id$v=19$m=64,t=1,p=1$AAECAwQFBgcICQoLDA0ODw$ktxdZwGWI4aL3geSdeUi9LfoIT00FO2Fy8KsikERcog';

/** A bcrypt hash of the same password at cost 4, with the same salt, as PHP's `crypt` makes it. */
const BCRYPT = '$2b$04$..CA.uOD/eaGAOmJB.yMBuaOWmnNUFfwORoH..MfuhEhaBiFsYEfG';

/** A Qt hash of the same password at one iteration, as Python's `hashlib` makes it. */
const QT =
    '@ByteArray(AAECAwQFBgcICQoLDA0ODw==:vWY1KeYt6CESY1g4rjqVChENAk/7MRUScd382RB9VrFpm7dVlyQXjex35hAL+lqC1DvAcA4iJHRrgv0VdWmc6Q==)';

const PASSWORD = Secret.of('correct horse battery staple');

/** The kind of the `PasswordError` `refused` throws, or what it answers where it throws none. */
async function refusal(refused: () => unknown): Promise<unknown> {
    try {
        return await refused();
    } catch (error) {
        if (error instanceof PasswordError) {
            return error.kind;
        }
        throw error;
    }
}

test('BLAKE2b hashes as RFC 7693 gives it', () => {
    expect(hex(blake2b(utf8('abc'), 64))).toBe(
        'ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d1' +
            '7d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923',
    );
    expect(hex(blake2b(new Uint8Array(), 32))).toBe(
        '0e5751c026e543b2e8ab2eb06099daa1d1e5df47778f7787faab45cdf12fe3a8',
    );
    // A message of two blocks, the second whole.
    expect(hex(blake2b(new Uint8Array(256), 16))).toBe('ad08cf477ab685de2d896e8942ee1656');
});

test('each form is read with how it was made and written back as it was read', () => {
    const cases: readonly [string, password.Hashing][] = [
        [ARGON2ID, { name: 'argon2id', memory: 64, passes: 1, lanes: 1 }],
        [BCRYPT, { name: 'bcrypt', cost: 4 }],
        [QT, { name: 'qt-pbkdf2-sha512', iterations: 100_000 }],
    ];
    for (const [written, hashing] of cases) {
        const read = PasswordHash.read(written);
        expect(read.hashing()).toEqual(hashing);
        expect(read.written().expose()).toBe(written);
    }
});

test('a bcrypt hash keeps the letter of its version', async () => {
    for (const letter of ['a', 'y']) {
        const written = `$2${letter}${BCRYPT.slice(3)}`;
        expect(PasswordHash.read(written).written().expose()).toBe(written);
    }
    expect(await refusal(() => PasswordHash.read(`$2x${BCRYPT.slice(3)}`))).toBe('unsupported');
});

test('a hash shows nothing of its bytes', () => {
    const read = PasswordHash.read(BCRYPT);
    expect(String(read)).toBe('[REDACTED]');
    expect(JSON.stringify({ read })).toBe('{"read":"[REDACTED]"}');
    expect(inspect(read)).not.toContain('..CA');
    expect(String(read.written())).toBe('[REDACTED]');
});

test('what is no form or another variant is refused by name', async () => {
    const body = ARGON2ID.slice('$argon2id$v=19$m=64,t=1,p=1$'.length);
    const cases: readonly [string, password.PasswordReason][] = [
        ['', 'malformed'],
        ['x'.repeat(password.MOST_WRITTEN_BYTES + 1), 'malformed'],
        [`$argon2i$v=19$m=64,t=1,p=1$${body}`, 'unsupported'],
        [`$argon2d$v=19$m=64,t=1,p=1$${body}`, 'unsupported'],
        [`$argon2id$v=16$m=64,t=1,p=1$${body}`, 'unsupported'],
        [`$argon2id$m=64,t=1,p=1$${body}`, 'unsupported'],
        [`$argon2id$v=19$m=64,t=1,p=1,data=AA$${body}`, 'unsupported'],
        [`$argon2id$v=19$m=64,t=1,p=1,x=1$${body}`, 'malformed'],
        [`$argon2id$v=x$m=64,t=1,p=1$${body}`, 'malformed'],
        [`$argon2id$w=19$m=64,t=1,p=1$${body}`, 'malformed'],
        [`$argon2id$v=19$m=064,t=1,p=1$${body}`, 'malformed'],
        [`$argon2id$v=19$m=4294967296,t=1,p=1$${body}`, 'malformed'],
        [`$argon2id$v=19$t=1,m=64,p=1$${body}`, 'malformed'],
        [`$argon2id$v=19$m=64,t=1$${body}`, 'malformed'],
        [`$argon2id$v=19$m=64,t=1,p=1$${body}$`, 'malformed'],
        [`$argon2id$v=19$m=8,t=1,p=2$${body}`, 'invalid'],
        [`$argon2id$v=19$m=64,t=0,p=1$${body}`, 'invalid'],
        [`$argon2id$v=19$m=64,t=1,p=0$${body}`, 'invalid'],
        [`$argon2id$v=19$m=262145,t=1,p=1$${body}`, 'too_costly'],
        [`$2b$03${BCRYPT.slice(6)}`, 'invalid'],
        [`$2b$17${BCRYPT.slice(6)}`, 'too_costly'],
        [`$2c$04${BCRYPT.slice(6)}`, 'malformed'],
        // The cost is the two digits between the `$` before and after them, and nowhere else.
        [`$2bx04${BCRYPT.slice(6)}`, 'malformed'],
        [`$2b$04x${BCRYPT.slice(7)}`, 'malformed'],
        [`$2b$x4${BCRYPT.slice(6)}`, 'malformed'],
        [`$2b$0x${BCRYPT.slice(6)}`, 'malformed'],
        [`$2bx04x${BCRYPT.slice(7, -4)}$05$`, 'malformed'],
        ['$2', 'malformed'],
        [BCRYPT.slice(0, 59), 'malformed'],
        [`${BCRYPT.slice(0, 59)}-`, 'malformed'],
        [`${QT}x`, 'malformed'],
        [QT.replace(':', ''), 'malformed'],
        [QT.replace('==:', ':'), 'malformed'],
        ['@ByteArray(:)', 'invalid'],
        // As many bytes as are read, of another variant.
        [`$argon2i$${'x'.repeat(password.MOST_WRITTEN_BYTES - 9)}`, 'unsupported'],
        // The parameters where the version stands, of another variant or among five fields.
        [`$argon2x$m=64,t=1,p=1$${body}`, 'malformed'],
        [`$argon2id$m=64,t=1,p=1$${body}$x`, 'malformed'],
        [`$argon2x$v=19$m=64,t=1,p=1$${body}`, 'malformed'],
        // A key id among parameters that are not all a key id or data.
        [`$argon2id$v=19$m=64,t=1,p=1,keyid=AA,x=1$${body}`, 'malformed'],
        // The largest number a parameter is, past what is taken.
        [`$argon2id$v=19$m=4294967295,t=1,p=1$${body}`, 'too_costly'],
        // A hash of 65 bytes, one more than is made.
        [`$argon2id$v=19$m=64,t=1,p=1$AAECAwQFBgcICQoLDA0ODw$${'A'.repeat(87)}`, 'invalid'],
        // Three characters of hash too many, which would read as two more bytes.
        [`${BCRYPT}...`, 'malformed'],
        [`$2b$0x${BCRYPT.slice(6)}`, 'malformed'],
        // No closing parenthesis, where the text without its last character is a form.
        [`${QT.slice(0, -1)}x`, 'malformed'],
        ['@ByteArray()', 'malformed'],
        [`XXXXXXXXXXX${QT.slice('@ByteArray('.length)}`, 'malformed'],
    ];
    for (const [written, kind] of cases) {
        expect(await refusal(() => PasswordHash.read(written)), written).toBe(kind);
    }
});

test('a caller moves each bound and the iterations of a Qt hash', async () => {
    const lowered = new Limits().memory(63).passes(0).lanes(0).cost(3);
    expect(lowered.mostMemory()).toBe(63);
    expect(lowered.mostPasses()).toBe(0);
    expect(lowered.mostLanes()).toBe(0);
    expect(lowered.mostCost()).toBe(3);
    expect(await refusal(() => PasswordHash.read(ARGON2ID, lowered))).toBe('too_costly');
    const [passes, lanes] = [new Limits().passes(0), new Limits().lanes(0)];
    expect(await refusal(() => PasswordHash.read(ARGON2ID, passes))).toBe('too_costly');
    expect(await refusal(() => PasswordHash.read(ARGON2ID, lanes))).toBe('too_costly');
    expect(await refusal(() => PasswordHash.read(BCRYPT, lowered))).toBe('too_costly');
    expect(PasswordHash.read(QT, lowered, 1).hashing()).toEqual({
        name: 'qt-pbkdf2-sha512',
        iterations: 1,
    });
    expect(PasswordHash.read(QT).hashing()).toEqual(password.QT_PBKDF2_SHA512);
    expect(QT_ITERATIONS).toBe(password.QT_PBKDF2_SHA512.iterations);
    // A hash at each bound is taken.
    const exact = new Limits(64, 1, 1, 4);
    expect(PasswordHash.read(ARGON2ID, exact).hashing()).toEqual({
        name: 'argon2id',
        memory: 64,
        passes: 1,
        lanes: 1,
    });
    expect(PasswordHash.read(BCRYPT, exact).hashing()).toEqual({ name: 'bcrypt', cost: 4 });
    expect(await refusal(() => PasswordHash.read(QT, new Limits(), 0))).toBe('invalid');
    expect(await refusal(() => PasswordHash.read(QT, new Limits(), 1.5))).toBe('invalid');
});

test('the limits are counts, as in Rust', () => {
    const limits = new Limits();
    const most = [limits.mostMemory(), limits.mostPasses(), limits.mostLanes(), limits.mostCost()];
    expect(most).toEqual([262_144, 32, 16, 16]);
    expect(() => new Limits(-1)).toThrow(RangeError);
    expect(() => limits.memory(1.5)).toThrow(RangeError);
    expect(() => limits.passes(-1)).toThrow(RangeError);
    expect(() => limits.lanes(Number.NaN)).toThrow(RangeError);
    expect(() => limits.cost(Number.POSITIVE_INFINITY)).toThrow(RangeError);
});

test('a Qt hash Web Crypto refuses is refused as one that costs too much', async () => {
    // A host may hold PBKDF2 to fewer iterations than a hash names, as Cloudflare Workers does.
    const refused = new DOMException('iteration counts above the cap', 'NotSupportedError');
    const deriving = vi.spyOn(crypto.subtle, 'deriveBits').mockRejectedValue(refused);
    try {
        const read = PasswordHash.read(QT, new Limits(), 1);
        const hashing = password.QT_PBKDF2_SHA512;
        const made = refusal(() => PasswordHash.salted(hashing, PASSWORD, counting(16)));
        expect(await refusal(() => read.verifies(PASSWORD))).toBe('too_costly');
        expect(await made).toBe('too_costly');
        const error: unknown = await read.verifies(PASSWORD).catch((thrown: unknown) => thrown);
        expect(error).toBeInstanceOf(PasswordError);
        expect((error as Error).cause).toBe(refused);
    } finally {
        deriving.mockRestore();
    }
});

test('each refusal has its name and says what is wrong', () => {
    const kinds: readonly password.PasswordReason[] = [
        'malformed',
        'unsupported',
        'too_costly',
        'invalid',
        'below_floor',
        'too_long',
        'nul_byte',
        'unsalted',
    ];
    for (const kind of kinds) {
        const error = new PasswordError(kind);
        expect(error.kind).toBe(kind);
        expect(error.name).toBe('PasswordError');
        expect(error.message).not.toBe('');
        expect(error.said.id).toBe(`crypto.password.${kind}`);
    }
});

test('each form checks the password it was made of and no other', async () => {
    for (const written of [ARGON2ID, BCRYPT]) {
        const read = PasswordHash.read(written);
        expect(await read.verifies(PASSWORD), written).toBe(true);
        expect(await read.verifies(Secret.of('correct horse battery staple.'))).toBe(false);
    }
    expect(await PasswordHash.read(QT, new Limits(), 1).verifies(PASSWORD)).toBe(true);
    expect(await PasswordHash.read(QT).verifies(PASSWORD)).toBe(false);
});

test('a hash made with a salt is the one another program makes', async () => {
    const cases: readonly [password.Hashing, string][] = [
        [{ name: 'argon2id', memory: 64, passes: 1, lanes: 1 }, ARGON2ID],
        [{ name: 'bcrypt', cost: 4 }, BCRYPT],
        [{ name: 'qt-pbkdf2-sha512', iterations: 1 }, QT],
    ];
    for (const [hashing, written] of cases) {
        const made = await PasswordHash.salted(belowFloor(hashing), PASSWORD, counting(16));
        expect(made.written().expose()).toBe(written);
        expect(made.sameAs(PasswordHash.read(written, new Limits(), 1))).toBe(true);
        expect(made.sameAs(PasswordHash.read(BCRYPT))).toBe(written === BCRYPT);
    }
});

test('a hash is salted with what the source draws, and none without it', async () => {
    const hashing = belowFloor({ name: 'qt-pbkdf2-sha512', iterations: 1 });
    const drawn = (bytes: Uint8Array): void => {
        bytes.set(counting(bytes.length));
    };
    const made = await PasswordHash.make(hashing, PASSWORD, drawn);
    expect(made.written().expose()).toBe(QT);
    const empty = (): void => {
        throw new Error('no randomness');
    };
    expect(await refusal(() => PasswordHash.make(hashing, PASSWORD, empty))).toBe('unsalted');
    // Where every mutant runs the tests, instrumented, the standard memory takes minutes to fill,
    // past a test's time: the least is drawn into there.
    const least: password.Hashing = { name: 'argon2id', memory: 64, passes: 1, lanes: 1 };
    const making = quick<password.Hashing | password.Making>(password.ARGON2ID, belowFloor(least));
    const another = await PasswordHash.make(making, PASSWORD);
    expect(another.hashing()).toEqual(quick(password.ARGON2ID, least));
});

test('bcrypt makes no hash of a part of a password', async () => {
    const salt = new Uint8Array(password.SALT_LENGTH);
    const long = Secret.of('a'.repeat(password.MOST_BCRYPT_BYTES + 1));
    expect(await refusal(() => PasswordHash.salted(password.BCRYPT, long, salt))).toBe('too_long');
    const nul = Secret.of('pass\0word');
    expect(await refusal(() => PasswordHash.salted(password.BCRYPT, nul, salt))).toBe('nul_byte');
    const read = PasswordHash.read(BCRYPT);
    expect(await read.verifies(Secret.of('correct horse battery staple\0'))).toBe(false);
    // bcrypt reads the password and its NUL again and again to 72 bytes, so these 72 bytes are
    // what it reads of the password; a NUL stops it, and checks against no hash.
    const again = 'correct horse battery staple\0'.repeat(3).slice(0, 72);
    expect(await read.verifies(Secret.of(again))).toBe(false);
    // The other forms read every byte, a NUL among them.
    const argon2: password.Hashing = { name: 'argon2id', memory: 8, passes: 1, lanes: 1 };
    const nulled = await PasswordHash.salted(
        belowFloor(argon2),
        Secret.of('pass\0word'),
        counting(16),
    );
    expect(await nulled.verifies(Secret.of('pass\0word'))).toBe(true);
});

test('a hash is the same as another made the same way, of the same salt and the same hash', () => {
    const salt = 'AAECAwQFBgcICQoLDA0ODw';
    const hash = ARGON2ID.slice(-43);
    const at = (memory: number, salted = salt): password.PasswordHash =>
        PasswordHash.read(`$argon2id$v=19$m=${memory},t=1,p=1$${salted}$${hash}`);
    expect(at(64).sameAs(at(64))).toBe(true);
    expect(at(64).sameAs(at(128))).toBe(false);
    expect(at(64).sameAs(at(64, 'AQECAwQFBgcICQoLDA0ODw'))).toBe(false);
    const other = PasswordHash.read(`$2a${BCRYPT.slice(3)}`);
    expect(PasswordHash.read(BCRYPT).sameAs(other)).toBe(false);
});

test('the bytes a password is read into are wiped once it is hashed or checked, or refused', async () => {
    const encode = vi.spyOn(TextEncoder.prototype, 'encode');
    const salt = counting(16);
    const qt = belowFloor({ name: 'qt-pbkdf2-sha512', iterations: 1 });
    const nul = Secret.of('pass\0word');
    await PasswordHash.salted(password.BCRYPT, nul, salt).catch(() => undefined);
    await PasswordHash.salted(belowFloor({ name: 'bcrypt', cost: 4 }), PASSWORD, salt);
    await PasswordHash.salted(qt, PASSWORD, salt);
    await PasswordHash.read(BCRYPT).verifies(nul);
    await PasswordHash.read(QT, new Limits(), 1).verifies(PASSWORD);
    // What else is read into bytes, such as a hash's form to be measured, is no password.
    const passwords = [nul.expose(), PASSWORD.expose()];
    const read = encode.mock.calls.flatMap(([text], at) =>
        passwords.includes(String(text)) ? [encode.mock.results[at]?.value as Uint8Array] : [],
    );
    encode.mockRestore();
    expect(read).toHaveLength(5);
    expect(read.filter((bytes) => bytes.some((byte) => byte !== 0))).toEqual([]);
});

test('PBKDF2 is handed a copy of the password, which is wiped once it is derived', async () => {
    const importKey = vi.spyOn(crypto.subtle, 'importKey');
    const qt = belowFloor({ name: 'qt-pbkdf2-sha512', iterations: 1 });
    await PasswordHash.salted(qt, PASSWORD, counting(16));
    const handed = importKey.mock.calls.map(([, data]) => new Uint8Array(data as ArrayBuffer));
    importKey.mockRestore();
    expect(handed).toEqual([new Uint8Array(utf8(PASSWORD.expose()).length)]);
});

test('bcrypt leaves the hash it makes and nothing else of what it worked in', () => {
    const [salt, bytes] = [counting(16), utf8(PASSWORD.expose())];
    const hashes: Uint8Array[] = [];
    const left = leftovers(() => {
        hashes.push(bcrypt(4, salt, bytes));
    });
    expect(left).toEqual(hashes.map((hash) => hex(hash)));
});

test('no hash is made with parameters or a salt its form does not take', async () => {
    const cases: readonly [password.Hashing, number][] = [
        [{ name: 'argon2id', memory: 15, passes: 1, lanes: 2 }, 16],
        [{ name: 'argon2id', memory: 64, passes: 1.5, lanes: 1 }, 16],
        [{ name: 'bcrypt', cost: 3 }, 16],
        [{ name: 'bcrypt', cost: 4 }, 15],
        [{ name: 'qt-pbkdf2-sha512', iterations: 0 }, 16],
        [password.QT_PBKDF2_SHA512, 7],
        [password.ARGON2ID, password.MOST_SALT_BYTES + 1],
        [{ name: 'scrypt' } as unknown as password.Hashing, 16],
    ];
    for (const [hashing, salt] of cases) {
        const made = (): unknown => PasswordHash.salted(hashing, PASSWORD, new Uint8Array(salt));
        expect(await refusal(made), JSON.stringify(hashing)).toBe('invalid');
    }
});

test('a hash is made at the floor and refused below it, unless it is made below it by name', async () => {
    const salt = counting(16);
    const at: password.Hashing = {
        name: 'qt-pbkdf2-sha512',
        iterations: password.FLOOR_QT_ITERATIONS,
    };
    expect((await PasswordHash.salted(at, PASSWORD, salt)).hashing()).toEqual(at);
    const below: readonly password.Hashing[] = [
        { name: 'argon2id', memory: 7_167, passes: 5, lanes: 1 },
        { name: 'bcrypt', cost: password.FLOOR_BCRYPT_COST - 1 },
        { name: 'qt-pbkdf2-sha512', iterations: password.FLOOR_QT_ITERATIONS - 1 },
    ];
    const drawn = (bytes: Uint8Array): void => {
        bytes.set(counting(bytes.length));
    };
    for (const hashing of below) {
        const name = JSON.stringify(hashing);
        expect(await refusal(() => PasswordHash.salted(hashing, PASSWORD, salt)), name).toBe(
            'below_floor',
        );
        expect(await refusal(() => PasswordHash.make(hashing, PASSWORD, drawn)), name).toBe(
            'below_floor',
        );
    }
    const cheap: password.Hashing = { name: 'qt-pbkdf2-sha512', iterations: 1 };
    expect((await PasswordHash.salted(belowFloor(cheap), PASSWORD, salt)).hashing()).toEqual(cheap);
});

test('what no hash is made with is refused before the floor', async () => {
    const bcrypt4: password.Hashing = { name: 'bcrypt', cost: 4 };
    const long = Secret.of('a'.repeat(password.MOST_BCRYPT_BYTES + 1));
    const salt = new Uint8Array(password.SALT_LENGTH);
    expect(await refusal(() => PasswordHash.salted(bcrypt4, long, salt))).toBe('too_long');
    const short = new Uint8Array(15);
    expect(await refusal(() => PasswordHash.salted(bcrypt4, PASSWORD, short))).toBe('invalid');
    const cost3 = belowFloor({ name: 'bcrypt', cost: 3 });
    expect(await refusal(() => PasswordHash.salted(cost3, PASSWORD, salt))).toBe('invalid');
});

test('the floor is the work of Argon2id, the cost of bcrypt and the iterations of Qt', () => {
    const argon2id = (memory: number, passes: number): password.Hashing => ({
        name: 'argon2id',
        memory,
        passes,
        lanes: 1,
    });
    const cases: readonly [password.Hashing, boolean][] = [
        [argon2id(7_168, 5), true],
        [argon2id(7_167, 5), false],
        [argon2id(7_168, 4), false],
        [argon2id(35_840, 1), true],
        [argon2id(35_839, 1), false],
        [argon2id(19_456, 2), true],
        [password.ARGON2ID, true],
        [password.BCRYPT, true],
        [{ name: 'bcrypt', cost: 9 }, false],
        [{ name: 'bcrypt', cost: 31 }, true],
        [password.QT_PBKDF2_SHA512, true],
        [{ name: 'qt-pbkdf2-sha512', iterations: 10_000 }, true],
        [{ name: 'qt-pbkdf2-sha512', iterations: 9_999 }, false],
    ];
    for (const [hashing, meets] of cases) {
        expect(password.meetsFloor(hashing), JSON.stringify(hashing)).toBe(meets);
    }
});

test('a hashing made below the floor says so, and nothing else changes', () => {
    const below = belowFloor(password.BCRYPT);
    expect(below).toEqual({ hashing: password.BCRYPT, floored: false });
    expect(Object.isFrozen(below)).toBe(true);
    expect(new PasswordError('below_floor').message).toContain('bcrypt at cost 10');
});
