import { type Bytes, utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import {
    BIT_STRING,
    BOOLEAN,
    INTEGER,
    NULL,
    OCTET_STRING,
    SEQUENCE,
    UTC_TIME,
    explicit,
    implicit,
    write,
} from '../src/der.ts';
import { type PublicKey, x509 } from '../src/index.ts';
import {
    AUTHORITY,
    ED25519,
    certificate,
    extension,
    fake,
    key,
    name,
    oid,
    verify,
} from './certificates.ts';

const { Certificate, Check, RevocationList } = x509;

const NOW = new Date('2026-06-01T00:00:00Z');
const ROOT = Certificate.read(certificate('Root', key(1), 'Root', key(1), [AUTHORITY]));
const UPPER = Certificate.read(certificate('Upper', key(2), 'Root', key(1), [AUTHORITY]));
const own = (serial: number): x509.Certificate =>
    Certificate.read(certificate('own', key(3), 'Upper', key(2), [], Uint8Array.of(serial)));

/** An extension marked critical. */
function critical(typed: string, value: Bytes): Bytes {
    return write(
        SEQUENCE,
        oid(typed),
        write(BOOLEAN, Uint8Array.of(0xff)),
        write(OCTET_STRING, value),
    );
}

/** An entry that takes back the serial number `serial`, with `rest` after its date. */
function entry(serial: number, ...rest: readonly Bytes[]): Bytes {
    return write(
        SEQUENCE,
        write(INTEGER, Uint8Array.of(serial)),
        write(UTC_TIME, utf8('260101000000Z')),
        ...rest,
    );
}

/** What a revocation list is made of, each part where it is not the usual one. */
interface Written {
    readonly version?: readonly Bytes[];
    readonly algorithm?: Bytes;
    readonly outer?: Bytes;
    readonly from?: string;
    readonly to?: readonly Bytes[];
    readonly entries?: readonly Bytes[];
    readonly extensions?: readonly Bytes[];
    /** What stands after the signature. */
    readonly beyond?: readonly Bytes[];
}

/** The list `issuer` writes, signed by `by`, as `parts` say. */
function listed(issuer: string, by: PublicKey, parts: Written = {}): Bytes {
    const algorithm = parts.algorithm ?? ED25519;
    const signed = write(
        SEQUENCE,
        ...(parts.version ?? [write(INTEGER, Uint8Array.of(1))]),
        algorithm,
        name(issuer),
        write(UTC_TIME, utf8(parts.from ?? '260101000000Z')),
        ...(parts.to ?? [write(UTC_TIME, utf8('261231235959Z'))]),
        ...(parts.entries === undefined ? [] : [write(SEQUENCE, ...parts.entries)]),
        ...(parts.extensions === undefined
            ? []
            : [write(explicit(0), write(SEQUENCE, ...parts.extensions))]),
    );
    return write(
        SEQUENCE,
        signed,
        parts.outer ?? algorithm,
        write(BIT_STRING, Uint8Array.of(0), fake(by, signed).subarray(0, 32)),
        ...(parts.beyond ?? []),
    );
}

const upper = (parts?: Written): x509.RevocationList =>
    RevocationList.read(listed('Upper', key(2), parts));
const root = (parts?: Written): x509.RevocationList =>
    RevocationList.read(listed('Root', key(1), parts));

/** The kind a chain of `own(7)` and its authority is refused by against `lists`, or nothing. */
async function against(
    lists: readonly x509.RevocationList[],
    chain: readonly x509.Certificate[] = [own(7), UPPER],
): Promise<string | undefined> {
    try {
        await new Check([ROOT], NOW).against(lists).verify(verify, chain);
        return undefined;
    } catch (error) {
        return (error as x509.ChainError).kind;
    }
}

test('a list says whose it is, when it is good and whom it takes back', () => {
    const list = upper({ entries: [entry(7), entry(9)] });
    expect(list.issuer().text('2.5.4.3')).toBe('Upper');
    expect([list.thisUpdate(), list.nextUpdate()]).toEqual([1_767_225_600, 1_798_761_599]);
    expect(list.size).toBe(2);
    expect(String(list)).toBe('RevocationList { revoked: 2 }');
    expect([list.names(own(7)), list.names(own(8))]).toEqual([true, false]);
    const at = (second: number): boolean => list.holdsAt(new Date(second * 1000));
    expect([at(1_767_225_599), at(1_767_225_600)]).toEqual([false, true]);
    expect([at(1_798_761_599), at(1_798_761_600)]).toEqual([true, false]);
    expect(list.holdsAt(new Date(Number.NaN))).toBe(false);
});

test('a negative serial number is another than its magnitude', () => {
    const list = upper({ entries: [entry(0xff)] });
    expect([list.names(own(1)), list.names(own(0xff))]).toEqual([false, true]);
});

test('what is not one list in DER is not read', () => {
    const plain = extension('1.2.3', new Uint8Array());
    const whole = listed('Upper', key(2), { entries: [entry(7)] });
    const cases: readonly Bytes[] = [
        new Uint8Array(),
        whole.subarray(0, -1),
        Uint8Array.of(...whole, 0),
        write(SEQUENCE, whole),
        listed('Upper', key(2), { version: [write(INTEGER, Uint8Array.of(2))] }),
        listed('Upper', key(2), { version: [write(INTEGER, Uint8Array.of(1, 1))] }),
        listed('Upper', key(2), { outer: write(SEQUENCE, oid('1.2.3')) }),
        listed('Upper', key(2), { outer: write(NULL) }),
        listed('Upper', key(2), { algorithm: write(NULL) }),
        listed('Upper', key(2), { from: '261301000000Z' }),
        listed('Upper', key(2), { to: [] }),
        listed('Upper', key(2), { entries: [write(NULL)] }),
        listed('Upper', key(2), { entries: [write(SEQUENCE)] }),
        listed('Upper', key(2), { entries: [entry(0)] }),
        listed('Upper', key(2), {
            entries: [write(SEQUENCE, write(INTEGER, Uint8Array.of(7)))],
        }),
        listed('Upper', key(2), { entries: [entry(7, write(NULL))] }),
        listed('Upper', key(2), { entries: [entry(7, Uint8Array.of(0x30, 5))] }),
        listed('Upper', key(2), { entries: [entry(7, write(SEQUENCE, plain), write(NULL))] }),
        listed('Upper', key(2), { extensions: [] }),
        listed('Upper', key(2), { beyond: [write(NULL)] }),
        listed('Upper', key(2), { version: [], extensions: [plain] }),
        listed('Upper', key(2), { to: [write(UTC_TIME, utf8('261231235959Z')), write(NULL)] }),
    ];
    for (const [at, der] of cases.entries()) {
        expect(() => RevocationList.read(der), String(at)).toThrow(
            expect.objectContaining({ name: 'X509Error', kind: 'unreadable_list' }),
        );
    }
    expect(RevocationList.read(whole).size).toBe(1);
    expect(upper({ version: [], entries: [entry(7)] }).size).toBe(1);
});

test('a list is read up to its most bytes, and is a copy of them', () => {
    const one = extension('1.2.3', new Uint8Array(100_000));
    const beside = listed('Upper', key(2), { extensions: [one] }).length - 100_000;
    const filled = (bytes: number): Bytes =>
        listed('Upper', key(2), {
            extensions: [extension('1.2.3', new Uint8Array(bytes - beside))],
        });
    const most = filled(x509.MOST_LIST_BYTES);
    expect(most).toHaveLength(x509.MOST_LIST_BYTES);
    expect(RevocationList.read(most).size).toBe(0);
    expect(() => RevocationList.read(filled(x509.MOST_LIST_BYTES + 1))).toThrow(
        expect.objectContaining({ kind: 'unreadable_list' }),
    );
});

test('a chain holds where a list of each issuer takes none of it back', async () => {
    expect(await against([root(), upper()])).toBeUndefined();
    expect(await against([root(), upper()], [own(7), UPPER, ROOT])).toBeUndefined();
    // No list answers for the root, not even one that names it by its serial number, 1. Another of
    // the root's name, or of its key, is none.
    const under = (subject: string, of: PublicKey): x509.Certificate =>
        Certificate.read(certificate(subject, of, 'Root', key(1), [], Uint8Array.of(7)));
    const itself = root({ entries: [entry(1)] });
    expect(await against([itself], [under('own', key(3)), ROOT])).toBeUndefined();
    const seven = root({ entries: [entry(7)] });
    expect(await against([seven], [under('Root', key(3))])).toBe('revoked');
    expect(await against([seven], [under('own', key(1))])).toBe('revoked');
    expect(await against([root()])).toBe('revocation_unknown');
    expect(await against([upper()])).toBe('revocation_unknown');
    expect(await against([])).toBe('revocation_unknown');
    // A list whose bytes the caller changes says what it said.
    const der = listed('Upper', key(2), { entries: [entry(7)] });
    const kept = RevocationList.read(der);
    der.fill(0);
    expect(await against([root(), kept])).toBe('revoked');
});

test('a certificate its issuer took back is refused wherever it stands', async () => {
    const [seven, one] = [{ entries: [entry(7)] }, { entries: [entry(1)] }];
    expect(await against([root(), upper(seven)])).toBe('revoked');
    expect(await against([root(one), upper()])).toBe('revoked');
    expect(await against([root(), upper(), upper(seven)])).toBe('revoked');
    // Another key under the issuer's name says nothing.
    const forged = RevocationList.read(listed('Upper', key(9), seven));
    expect(await against([root(), forged, upper()])).toBeUndefined();
    expect(await against([root(), forged])).toBe('revocation_unknown');
});

test("a list answers only where it is its issuer's, good, and read whole", async () => {
    const other = RevocationList.read(listed('Other', key(2)));
    expect(await against([root(), other])).toBe('revocation_unknown');
    for (const parts of [
        { from: '260601000001Z' },
        { to: [write(UTC_TIME, utf8('260531235959Z'))] },
        { extensions: [critical('2.5.29.28', new Uint8Array())] },
        { entries: [entry(9, write(SEQUENCE, critical('2.5.29.29', new Uint8Array())))] },
    ]) {
        expect(await against([root(), upper(parts)])).toBe('revocation_unknown');
    }
    const noted = {
        extensions: [extension('2.5.29.20', Uint8Array.of(2, 1, 7))],
        entries: [entry(9, write(SEQUENCE, extension('2.5.29.21', Uint8Array.of(10, 1, 1))))],
    };
    expect(await against([root(), upper(noted)])).toBeUndefined();
});

test('an authority whose key may not sign lists answers for no certificate', async () => {
    // Certificates alone, bit 5; and lists too, bit 6.
    for (const [unused, bits, answer] of [
        [2, 0x04, 'revocation_unknown'],
        [1, 0x06, undefined],
    ] as const) {
        const usage = extension('2.5.29.15', write(BIT_STRING, Uint8Array.of(unused, bits)));
        const authority = Certificate.read(
            certificate('Upper', key(2), 'Root', key(1), [AUTHORITY, usage]),
        );
        expect(authority.maySignLists()).toBe(answer === undefined);
        expect(await against([root(), upper()], [own(7), authority])).toBe(answer);
    }
    expect(UPPER.maySignLists()).toBe(true);
});

test('a check keeps its lists when it is made into another', async () => {
    const check = new Check([ROOT], NOW).against([]);
    for (const made of [check.accepting(['Ed25519']), check.ignoringTheKeysDates()]) {
        await expect(made.verify(verify, [own(7), UPPER])).rejects.toMatchObject({
            kind: 'revocation_unknown',
        });
    }
    const late = new Check([ROOT], new Date('2036-01-01T00:00:00Z'))
        .ignoringTheKeysDates()
        .ignoringTheRootsDates();
    const leaf = Certificate.read(certificate('own', key(3), 'Root', key(1)));
    await expect(late.against([]).verify(verify, [leaf])).rejects.toMatchObject({
        kind: 'revocation_unknown',
    });
});

test("a certificate says where its issuer's whole list is", () => {
    const uri = (text: string): Bytes => write(implicit(6), utf8(text));
    const point = (names: readonly Bytes[], ...rest: readonly Bytes[]): Bytes =>
        write(SEQUENCE, write(explicit(0), write(explicit(0), ...names)), ...rest);
    const found = (...points: readonly Bytes[]): string[] => {
        const held = extension('2.5.29.31', write(SEQUENCE, ...points));
        return Certificate.read(
            certificate('own', key(3), 'Root', key(1), [held]),
        ).revocationPoints();
    };
    const [one, two] = [uri('http://crl.example/one'), uri('http://crl.example/two')];
    const host = write(implicit(2), utf8('crl.example'));
    expect(found(point([host, one]), point([two]))).toEqual([
        'http://crl.example/one',
        'http://crl.example/two',
    ]);
    expect(
        found(
            point([one], write(implicit(1), Uint8Array.of(1, 2))),
            write(SEQUENCE, write(explicit(0), write(explicit(1)))),
            write(SEQUENCE),
            point([two]),
        ),
    ).toEqual(['http://crl.example/two']);
    expect(found(point([one]), write(NULL))).toEqual([]);
    expect(found(point([one, Uint8Array.of(0x86, 5)]))).toEqual([]);
    expect(UPPER.revocationPoints()).toEqual([]);
});
