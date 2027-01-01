// An authority of the caller's own as the Rust crate makes it: what it says of itself, what it may
// vouch for and how long a path, and what is not made. The vectors hold its bytes.
import { type Bytes, utf8 } from '@nightworksio/lunarlight-shared';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { BOOLEAN, INTEGER, SEQUENCE, explicit, implicit, write } from '../src/der.ts';
import { type Algorithm, Jwk, x509 } from '../src/index.ts';
import { fake, key, verify } from './certificates.ts';
import { SEED, okp } from './keys.ts';

const {
    Authority,
    Check,
    MOST_NAMES,
    MadeError,
    Named,
    Network,
    SelfSigned,
    SelfSignedAuthority,
} = x509;

const JWK = Jwk.readSecret(Secret.of(okp({ d: SEED })));

/** What `half` is, which the fixture holds. */
function there<T>(half: T | undefined): T {
    if (half === undefined) {
        throw new TypeError('the fixture is a private key');
    }
    return half;
}

const KEY = there(JWK.private());
const PUBLIC = there(JWK.public());
const CERTIFIED = key(9);
const NOW = new Date('2027-01-15T08:00:00Z');

/** Signs as `verify` holds a signature of the fixture's key. */
const sign = (_algorithm: Algorithm, _key: unknown, message: Bytes): Promise<Uint8Array> =>
    Promise.resolve(fake(PUBLIC, message).subarray(0, 32));
const publicOf = () => Promise.resolve(PUBLIC);

const owned = (asked: x509.SelfSignedAuthority): Promise<x509.Certificate> =>
    asked.sign(sign, publicOf, KEY);

/** Why `work` is refused, by its kind, or nothing where it is not. */
async function refused(work: () => unknown): Promise<string | undefined> {
    try {
        await work();
    } catch (error) {
        if (error instanceof MadeError || error instanceof x509.ChainError) {
            return error.kind;
        }
        throw error;
    }
    return undefined;
}

/** The subtree of the network whose address and mask are `written`. */
const within = (written: Uint8Array): Bytes => write(SEQUENCE, write(implicit(7), written));

test('an authority says what it may vouch for, and that it is one', async () => {
    const asked = SelfSignedAuthority.permitting('Home CA', ['home.example', 'lan']);
    const made = await owned(asked.holding(1_735_689_600, 2_000_000_000));
    expect(made.issuer().der()).toEqual(made.subject().der());
    expect(made.subject().attributes()).toHaveLength(1);
    expect(made.subject().text('2.5.4.3')).toBe('Home CA');
    expect([made.notBefore(), made.notAfter()]).toEqual([1_735_689_600, 2_000_000_000]);
    expect(made.basicConstraints()?.authority()).toBe(true);
    expect(made.basicConstraints()?.longestPath()).toBe(0);
    expect(made.maySignCertificates()).toBe(true);
    expect(made.extensions().map((held) => [held.oid(), held.critical()])).toEqual([
        ['2.5.29.19', true],
        ['2.5.29.15', true],
        ['2.5.29.30', true],
        ['2.5.29.14', false],
    ]);
    const subtree = (name: string) => write(SEQUENCE, write(implicit(2), utf8(name)));
    expect(made.extension('2.5.29.30')?.value()).toEqual(
        write(
            SEQUENCE,
            write(explicit(0), subtree('home.example'), subtree('lan')),
            write(explicit(1), within(new Uint8Array(8)), within(new Uint8Array(32))),
        ),
    );
});

test('an authority vouches within its names alone', async () => {
    const narrow = await owned(SelfSignedAuthority.permitting('Home CA', ['home.example']));
    // The same name and key with no constraint, which issues what the narrow one refuses to.
    const wide = await owned(SelfSignedAuthority.ofAnyName('Home CA'));
    expect(wide.nameConstraints()).toBeUndefined();
    const issue = (authority: x509.Certificate, name: string) =>
        Authority.of(authority, KEY).issue(
            sign,
            publicOf,
            SelfSigned.of([Named.dns(name)]),
            CERTIFIED,
        );
    const check = new Check([narrow], NOW);
    for (const within of ['home.example', 'nas.home.example', '*.home.example']) {
        await check.verify(verify, [await issue(narrow, within)]);
    }
    for (const outside of ['example', 'nothome.example', 'home.example.net', '*.example']) {
        expect(await refused(() => issue(narrow, outside)), outside).toBe('outside_constraints');
        const forged = await issue(wide, outside);
        expect(await refused(() => check.verify(verify, [forged])), outside).toBe(
            'outside_constraints',
        );
    }
});

const four = Network.of(Uint8Array.of(192, 168, 1, 0), 24);
const fd = Uint8Array.from({ length: 16 }, (_, at) => (at === 0 ? 0xfd : 0));
const six = Network.of(fd, 8);

test('an authority vouches for no kind it was not given', async () => {
    const wide = await owned(SelfSignedAuthority.ofAnyName('Home CA'));
    const names = [
        Named.dns('nas.home.example'),
        Named.address(Uint8Array.of(192, 168, 1, 9)),
        Named.address(fd),
        Named.address(Uint8Array.of(192, 168, 2, 9)),
        Named.address(new Uint8Array(16)),
    ];
    for (const [hosts, networks, vouched] of [
        [['home.example'], [], [true, false, false, false, false]],
        [[], [four], [false, true, false, false, false]],
        [[], [six], [false, false, true, false, false]],
        [['home.example'], [four, six], [true, true, true, false, false]],
    ] as const) {
        const narrow = await owned(SelfSignedAuthority.permitting('Home CA', hosts, networks));
        const check = new Check([narrow], NOW);
        const answers: boolean[] = [];
        for (const name of names) {
            const asked = SelfSigned.of([name]);
            const forged = await Authority.of(wide, KEY).issue(sign, publicOf, asked, CERTIFIED);
            const kind = await refused(() => check.verify(verify, [forged]));
            expect([undefined, 'outside_constraints']).toContain(kind);
            answers.push(kind === undefined);
        }
        expect(answers).toEqual(vouched);
    }
});

test('what an authority excludes is written beside what it permits', async () => {
    const written = async (hosts: readonly string[], networks: readonly x509.Network[]) => {
        const made = await owned(SelfSignedAuthority.permitting('CA', hosts, networks));
        return made.extension('2.5.29.30')?.value();
    };
    const fourWritten = within(Uint8Array.of(192, 168, 1, 0, 255, 255, 255, 0));
    const sixWritten = within(
        Uint8Array.from({ length: 32 }, (_, at) => (at === 0 ? 0xfd : at === 16 ? 0xff : 0)),
    );
    const host = (name: string) => write(SEQUENCE, write(implicit(2), utf8(name)));
    expect(await written([], [four])).toEqual(
        write(
            SEQUENCE,
            write(explicit(0), fourWritten),
            write(explicit(1), host(''), within(new Uint8Array(32))),
        ),
    );
    expect(await written([], [six])).toEqual(
        write(
            SEQUENCE,
            write(explicit(0), sixWritten),
            write(explicit(1), host(''), within(new Uint8Array(8))),
        ),
    );
    expect(await written(['lan'], [six, four])).toEqual(
        write(SEQUENCE, write(explicit(0), host('lan'), sixWritten, fourWritten)),
    );
});

test('a network is an address and its first bits', () => {
    const one = Uint8Array.of(192, 0, 2, 1);
    for (const [octets, bits] of [
        [new Uint8Array(4), 0],
        [Uint8Array.of(128, 0, 0, 0), 1],
        [one, 32],
        [one, undefined],
        [new Uint8Array(16), 0],
        [fd, 128],
    ] as const) {
        expect(Network.of(octets, bits)).toBeInstanceOf(Network);
    }
    for (const [octets, bits] of [
        [one, 31],
        [one, 33],
        [one, -1],
        [new Uint8Array(4), 0.5],
        [new Uint8Array(4), Number.NaN],
        [new Uint8Array(16), 129],
        [Uint8Array.of(1, 0, 0, 0), 0],
        [new Uint8Array(5), 8],
        [new Uint8Array(), undefined],
    ] as const) {
        expect(() => Network.of(octets, bits)).toThrow(new MadeError('network'));
    }
});

test('an authority names a purpose only where it is asked to', async () => {
    const asked = SelfSignedAuthority.ofAnyName('CA');
    expect((await owned(asked)).purposes()).toBeUndefined();
    expect((await owned(asked.forPurposes([]))).purposes()).toBeUndefined();
    const servers = await owned(asked.forPurposes(['server']));
    expect(servers.purposes()).toEqual(['1.3.6.1.5.5.7.3.1']);
    const both = await owned(asked.forPurposes(['client', 'server']));
    expect(both.purposes()).toEqual(['1.3.6.1.5.5.7.3.1', '1.3.6.1.5.5.7.3.2']);
});

test('an authority allows the path it is given', async () => {
    for (const [longest, written] of [
        [0, [0]],
        [1, [1]],
        [128, [0, 128]],
        [4_294_967_295, [0, 255, 255, 255, 255]],
    ] as const) {
        const made = await owned(SelfSignedAuthority.ofAnyName('CA').withPathLength(longest));
        expect(made.basicConstraints()?.longestPath()).toBe(longest);
        expect(made.extension('2.5.29.19')?.value()).toEqual(
            write(
                SEQUENCE,
                write(BOOLEAN, Uint8Array.of(0xff)),
                write(INTEGER, Uint8Array.from(written)),
            ),
        );
    }
    for (const none of [-1, 0.5, 4_294_967_296, Number.NaN]) {
        expect(() => SelfSignedAuthority.ofAnyName('CA').withPathLength(none)).toThrow(RangeError);
    }
});

test('an authority that could not be what it says is not made', async () => {
    const permitting = (names: readonly string[]) =>
        refused(() => SelfSignedAuthority.permitting('CA', names));
    expect(await permitting([])).toBe('unreadable_constraints');
    for (const name of ['', '.home.example', '*.home.example', 'home.example.', '192.0.2.1']) {
        expect(await permitting(['home.example', name]), name).toBe('name');
    }
    const many = (count: number) => Array.from({ length: count }, () => 'a');
    expect(await permitting(many(MOST_NAMES))).toBeUndefined();
    expect(await permitting(many(MOST_NAMES + 1))).toBe('unreadable_constraints');
    const networks = (count: number) => Array.from({ length: count }, () => four);
    const counted = (hosts: readonly string[], count: number) =>
        refused(() => SelfSignedAuthority.permitting('CA', hosts, networks(count)));
    expect(await counted([], MOST_NAMES)).toBeUndefined();
    expect(await counted(['a'], MOST_NAMES - 1)).toBeUndefined();
    expect(await counted(['a'], MOST_NAMES)).toBe('unreadable_constraints');
    expect(await counted([], MOST_NAMES + 1)).toBe('unreadable_constraints');
    for (const name of ['', 'a\nb', 'a'.repeat(x509.MOST_COMMON_NAME + 1)]) {
        expect(await refused(() => SelfSignedAuthority.ofAnyName(name))).toBe('common_name');
        expect(await refused(() => SelfSignedAuthority.permitting(name, ['a']))).toBe(
            'common_name',
        );
    }
    const any = SelfSignedAuthority.ofAnyName('CA');
    expect(await refused(() => any.holding(1, 0))).toBe('dates');
    expect(await refused(() => owned(any.signedUnder('EcdsaP256Sha256')))).toBe('algorithm');
});
