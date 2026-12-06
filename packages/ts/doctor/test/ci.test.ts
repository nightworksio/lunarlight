import { expect, test } from 'vitest';

import { inert } from '../src/ci.ts';
import { Finding, Location, Report, STEP_SUMMARY, Secret } from '../src/index.ts';
import { sha256 } from '../src/sha256.ts';

const SPECIMEN = 'specimen-value-1234';

const encoder = new TextEncoder();

function report(): Report {
    const report = new Report('doctor');
    report.push('a', 'A', Finding.fail('broken', 'means', 'todo').at(Location.atLine('a.toml', 3)));
    report.push('b', 'B', Finding.skip('why').shown('key', new Secret(SPECIMEN)));
    return report;
}

test('the digest is SHA-256 across the edges of a block', () => {
    expect(sha256(encoder.encode(''))).toBe(
        'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    );
    expect(sha256(encoder.encode('abc'))).toBe(
        'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
    );
    expect(sha256(encoder.encode('abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq'))).toBe(
        '248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1',
    );
    expect(sha256(encoder.encode('a'.repeat(55)))).toBe(
        '9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318',
    );
    expect(sha256(encoder.encode('a'.repeat(64)))).toBe(
        'ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb',
    );
    expect(sha256(new Uint8Array(1_000_000).fill(0x61))).toBe(
        'cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0',
    );
});

test('the summary fits a step of GitHub Actions unless told otherwise', () => {
    expect(STEP_SUMMARY).toBe(1_048_576);
    const big = new Report('doctor');
    for (let at = 0; at < 20; at++) {
        big.push('big', 'Big', Finding.ok('x'.repeat(100_000)));
    }
    const summary = big.markdown();
    expect(summary.length).toBeLessThanOrEqual(STEP_SUMMARY);
    expect(summary.endsWith('\nLeft out to fit in 1048576 bytes: 10 of 20 checks.\n')).toBe(true);
    expect(big.markdown(0)).toBe('');
});

test('the limit is counted in bytes of UTF-8', () => {
    const head = '## é: skip\n\n0 failed, 0 warned, 0 ok, 0 skipped\n';
    const size = encoder.encode(head).length;
    expect(new Report('é').markdown(size)).toBe(head);
    expect(new Report('é').markdown(size - 1)).toBe('');
});

test('www is found in any case and only before a dot', () => {
    expect(inert('WwW.a www.b awww.c')).toBe('WwW&#46;a www&#46;b awww&#46;c');
    expect(inert('www ww.a w.w.w. www')).toBe('www ww.a w.w.w. www');
    expect(inert('éww.')).toBe('éww.');
    expect(inert('a\r\nb\n')).toBe('a<br>b<br>');
});

test('the log and the issues are indented by two where asked', () => {
    const one = report();
    for (const [line, indented] of [
        [one.sarif(), one.sarif(undefined, undefined, true)],
        [one.codeQuality(), one.codeQuality(undefined, true)],
    ] as const) {
        expect(line).not.toContain('\n');
        expect(indented).toContain('\n  ');
        expect(JSON.parse(indented)).toEqual(JSON.parse(line));
    }
    expect(one.codeQuality(undefined, true).startsWith('[\n  {\n    "description"')).toBe(true);
});

test('no credential is in a rendering for a CI', () => {
    const one = report();
    for (const written of [
        one.markdown(),
        one.sarif(),
        one.sarif('doctor.toml', undefined, true),
        one.codeQuality('doctor.toml'),
    ]) {
        expect(written).not.toContain(SPECIMEN);
    }
    expect(one.sarif()).toContain('key: \\\\[REDACTED\\\\]');
    expect(one.codeQuality('doctor.toml')).toContain('key: [REDACTED]');
});
