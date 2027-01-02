// Google's status list: read as Google writes it, each serial number case-blind and with any leading
// zeros, what it does not read passed over, and a relying party given one only where it takes
// Android keys.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { x509 } from '@nightworksio/lunarlight-crypto';
import { expect, test } from 'vitest';

import { MOST_CONFIGURATION_BYTES, RelyingParty, StatusList } from '../src/index.ts';
import { written } from '../src/status.ts';
import { ROOT, fromHex } from './make.ts';
import { thrown } from './thrown.ts';

/** The serial number of section 16.1's root, as Google writes one. */
const ROOT_SERIAL = 'ed7f905d8bd0b414d1784913170a90b6';

/** The same serial number in decimal. */
const ROOT_DECIMAL = '315689384780531747999792590852910125238';

const PARTY = { id: 'example.org', name: 'Example', origins: ['https://example.org'] };

function root(): x509.Certificate {
    return x509.Certificate.read(fromHex(ROOT));
}

/** Section 16.1's root with its serial number's leading zero taken away, so that it reads as negative. */
function negative(): x509.Certificate {
    const written = ROOT.replace('30820207308201ad', '30820206308201ac').replace(
        '021100ed7f',
        '0210ed7f',
    );
    return x509.Certificate.read(fromHex(written), 'lenient');
}

function listing(entries: string): string {
    return `{"entries":{${entries}}}`;
}

test('a certificate the list names is revoked however its serial is written', () => {
    for (const serial of [ROOT_SERIAL, ROOT_SERIAL.toUpperCase(), `00${ROOT_SERIAL}`]) {
        const list = StatusList.read(
            listing(`"${serial}":{"status":"REVOKED","reason":"KEY_COMPROMISE"}`),
        );
        expect(list.revokes(root()), serial).toBe(true);
        expect(list.revokes(negative()), serial).toBe(false);
    }
    const suspended = StatusList.read(utf8(listing(`"${ROOT_SERIAL}":{"status":"SUSPENDED"}`)));
    expect(suspended.revokes(root())).toBe(true);
});

test('a certificate the list does not name is not, and a negative one is named with its sign', () => {
    const list = StatusList.read(listing(`"1":{},"ed7f905d8bd0b414d1784913170a90b7":{}`));
    expect(list.revokes(root())).toBe(false);
    expect(list.size).toBe(2);
    expect(String(list)).toBe('StatusList { serials: 2 }');
    const signed = StatusList.read(listing(`"-12806fa2742f4beb2e87b6ece8f56f4a":{}`));
    expect(signed.revokes(negative())).toBe(true);
    expect(signed.revokes(root())).toBe(false);
});

test('an entry of digits alone is read in decimal too', () => {
    for (const serial of [ROOT_DECIMAL, `000${ROOT_DECIMAL}`]) {
        const list = StatusList.read(listing(`"${serial}":{"status":"REVOKED"}`));
        expect(list.revokes(root()), serial).toBe(true);
        expect(list.revokes(negative()), serial).toBe(false);
        expect(list.size).toBe(1);
    }
    const signed = StatusList.read(listing('"-24592982140406715463582016578858086218":{}'));
    expect(signed.revokes(negative())).toBe(true);
    expect(signed.revokes(root())).toBe(false);
    const others = StatusList.read(
        listing(`"315689384780531747999792590852910125237":{},"${ROOT_DECIMAL}a":{}`),
    );
    expect(others.revokes(root())).toBe(false);
});

test('what the list holds beside its entries is passed over', () => {
    const list = StatusList.read(
        `{"entries":{"${ROOT_SERIAL}":{"status":"REVOKED","comment":"leaked"}},"updated":"2026-12-01"}`,
    );
    expect(list.revokes(root())).toBe(true);
});

test('a list of the most bytes is read, and one a byte longer is not', () => {
    const json = listing(`"${ROOT_SERIAL}":{}`);
    const longest = json.padEnd(MOST_CONFIGURATION_BYTES, ' ');
    expect(StatusList.read(longest).revokes(root())).toBe(true);
    expect(thrown(() => StatusList.read(`${longest} `))).toBe('status_list');
});

test('a list that is not one is refused', () => {
    for (const json of [
        'not json',
        '[]',
        '{}',
        '{"entries":[]}',
        listing('"ed7f":"REVOKED"'),
        listing('"":{}'),
        listing('"-":{}'),
        listing('"0x1f":{}'),
        listing('"ed 7f":{}'),
    ]) {
        expect(
            thrown(() => StatusList.read(json)),
            json.slice(0, 20),
        ).toBe('status_list');
    }
});

test('a serial of zeros is zero', () => {
    expect(written('000')).toBe('0');
    expect(written('-00a')).toBe('-a');
});

test('a relying party is given a status list where it takes Android keys', () => {
    const list = StatusList.read(listing(`"${ROOT_SERIAL}":{"status":"REVOKED"}`));
    const built = (more: object) =>
        thrown(() => RelyingParty.of({ ...PARTY, unrooted: 'allowed', ...more }));
    expect(built({ formats: ['android-key'], statusList: list })).toBe('taken');
    expect(built({ formats: ['android-key'], statusList: undefined })).toBe('taken');
    expect(built({ statusList: list })).toBe('status_list');
    expect(built({ formats: ['android-key'], statusList: {} })).toBe('configuration');
});
