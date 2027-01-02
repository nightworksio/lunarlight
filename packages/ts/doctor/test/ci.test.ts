import { expect, test } from 'vitest';

import { Finding, Location, Report, STEP_SUMMARY, Secret } from '../src/index.ts';

const SPECIMEN = 'specimen-value-1234';

const encoder = new TextEncoder();

function report(): Report {
    const report = new Report('doctor');
    report.push('a', 'A', Finding.fail('broken', 'means', 'todo').at(Location.atLine('a.toml', 3)));
    report.push('b', 'B', Finding.skip('why').shown('key', new Secret(SPECIMEN)));
    return report;
}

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

test('a root that is the whole file system is the URI of its root', () => {
    expect(JSON.parse(report().sarif(undefined, '/'))).toMatchObject({
        runs: [{ originalUriBaseIds: { '%SRCROOT%': { uri: 'file:///' } } }],
    });
});

test('a check that is no issue is named apart, unless a file is named for it', () => {
    const one = report();
    one.push('c', 'C', Finding.ok('fine'));
    expect(one.codeQualityUnplaced().map(({ id }) => id)).toEqual(['b']);
    expect(one.codeQualityUnplaced()).toEqual(one.annotated().unplaced);
    expect(JSON.parse(one.codeQuality())).toHaveLength(1);
    expect(one.codeQualityUnplaced('doctor.toml')).toEqual([]);
});
