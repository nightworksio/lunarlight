import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    Csp,
    HostName,
    Nonce,
    type Referrer,
    SecurityHeaders,
    type SecurityPart,
} from '../src/index.ts';

const strict = SecurityHeaders.strict();
const crate = tables('http')['SECURITY'] as {
    readonly PARTS: readonly SecurityPart[];
    readonly REFERRERS: readonly Referrer[];
};

/** The headers written over TLS with no nonce, by their names. */
const over = (headers: SecurityHeaders): Record<string, string> =>
    Object.fromEntries(headers.write(true));

test('the strict set is written in order, and says HSTS over TLS alone', () => {
    const nonce = Nonce.of(new Uint8Array(16));
    const written = strict.write(true, nonce);
    expect(written).toEqual([
        ['content-security-policy', `${Csp.strict().write(nonce)}; frame-ancestors 'none'`],
        ['strict-transport-security', 'max-age=31536000'],
        ['x-content-type-options', 'nosniff'],
        ['referrer-policy', 'same-origin'],
        ['x-frame-options', 'DENY'],
    ]);
    expect(strict.write(false, nonce)).toEqual(
        written.filter(([name]) => name !== 'strict-transport-security'),
    );
});

test('each part of the crate’s left out takes what it wrote alone', () => {
    const whole = over(strict);
    const policy = Csp.strict().write();
    const left: Record<SecurityPart, Record<string, string | undefined>> = {
        csp: { 'content-security-policy': "frame-ancestors 'none'" },
        hsts: { 'strict-transport-security': undefined },
        nosniff: { 'x-content-type-options': undefined },
        referrer: { 'referrer-policy': undefined },
        framing: { 'content-security-policy': policy, 'x-frame-options': undefined },
    };
    expect(Object.keys(left)).toEqual(crate.PARTS);
    for (const part of crate.PARTS) {
        const expected = Object.entries({ ...whole, ...left[part] });
        expect(over(strict.without(part)), part).toEqual(
            Object.fromEntries(expected.filter(([, value]) => value !== undefined)),
        );
    }
    const none = crate.PARTS.reduce((headers, part) => headers.without(part), strict);
    expect(none.write(true)).toEqual([]);
    expect(over(strict)).toEqual(whole);
});

test('a policy and who may frame a page are one header', () => {
    const headers = strict.csp(Csp.empty().set('default-src', ['https']));
    const framed = (of: SecurityHeaders) => [
        over(of)['content-security-policy'],
        over(of)['x-frame-options'],
    ];
    const own = headers.framedByOwnPages();
    expect(framed(own)).toEqual(["default-src https:; frame-ancestors 'self'", 'SAMEORIGIN']);
    expect(framed(own.framedByNobody())).toEqual([
        "default-src https:; frame-ancestors 'none'",
        'DENY',
    ]);
    const hosts = [HostName.of('A.example'), HostName.of('b.example.')];
    const by = headers.framedBy(hosts);
    hosts.pop();
    expect(framed(by)).toEqual([
        'default-src https:; frame-ancestors a.example b.example',
        undefined,
    ]);
    const empty = strict.csp(Csp.empty()).without('framing');
    expect(framed(empty)).toEqual([undefined, undefined]);
});

test('HSTS is of a whole number of seconds, for a host or every host under it', () => {
    const hsts = (headers: SecurityHeaders) => over(headers)['strict-transport-security'];
    expect(hsts(strict.hsts(60))).toBe('max-age=60');
    expect(hsts(strict.hstsWithSubdomains(0))).toBe('max-age=0; includeSubDomains');
    expect(hsts(strict.hstsWithSubdomains(9).hsts(9))).toBe('max-age=9');
    for (const seconds of [-1, 0.5, Number.NaN]) {
        const refused = new RangeError('a max-age is a whole number of seconds');
        expect(() => strict.hsts(seconds)).toThrow(refused);
        expect(() => strict.hstsWithSubdomains(seconds)).toThrow(refused);
    }
});

test('a referrer policy is written by its name', () => {
    for (const referrer of crate.REFERRERS) {
        expect(over(strict.referrer(referrer))['referrer-policy']).toBe(referrer);
    }
});
