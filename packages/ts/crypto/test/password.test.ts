import { inspect } from 'node:util';
import { hex, utf8 } from '@nightworksio/lunarlight-bytes';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { password } from '../src/index.ts';
import { blake2b } from '../src/password/argon2.ts';
import { quick } from '../../tools/quick.ts';

// Held to the answers the Rust crate's unit tests hold it to; the shared vectors hold the rest.

const { Limits, PasswordError, PasswordHash, QT_ITERATIONS } = password;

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

/** The bytes 0 to `length` − 1. */
function counting(length: number): Uint8Array {
    return Uint8Array.from({ length }, (_, at) => at);
}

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
        ['$2', 'malformed'],
        [BCRYPT.slice(0, 59), 'malformed'],
        [`${BCRYPT.slice(0, 59)}-`, 'malformed'],
        [`${QT}x`, 'malformed'],
        [QT.replace(':', ''), 'malformed'],
        [QT.replace('==:', ':'), 'malformed'],
        ['@ByteArray(:)', 'invalid'],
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
        'too_long',
        'nul_byte',
        'unsalted',
    ];
    for (const kind of kinds) {
        const error = new PasswordError(kind);
        expect(error.kind).toBe(kind);
        expect(error.name).toBe('PasswordError');
        expect(error.message).not.toBe('');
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
        const made = await PasswordHash.salted(hashing, PASSWORD, counting(16));
        expect(made.written().expose()).toBe(written);
        expect(made.sameAs(PasswordHash.read(written, new Limits(), 1))).toBe(true);
        expect(made.sameAs(PasswordHash.read(BCRYPT))).toBe(written === BCRYPT);
    }
});

test('a hash is salted with what the source draws, and none without it', async () => {
    const hashing: password.Hashing = { name: 'qt-pbkdf2-sha512', iterations: 1 };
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
    const standard = quick<password.Hashing>(password.ARGON2ID, {
        name: 'argon2id',
        memory: 64,
        passes: 1,
        lanes: 1,
    });
    const another = await PasswordHash.make(standard, PASSWORD);
    expect(another.hashing()).toEqual(standard);
});

test('bcrypt makes no hash of a part of a password', async () => {
    const salt = new Uint8Array(password.SALT_LENGTH);
    const long = Secret.of('a'.repeat(password.MOST_BCRYPT_BYTES + 1));
    expect(await refusal(() => PasswordHash.salted(password.BCRYPT, long, salt))).toBe('too_long');
    const nul = Secret.of('pass\0word');
    expect(await refusal(() => PasswordHash.salted(password.BCRYPT, nul, salt))).toBe('nul_byte');
    const read = PasswordHash.read(BCRYPT);
    expect(await read.verifies(Secret.of('correct horse battery staple\0'))).toBe(false);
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
