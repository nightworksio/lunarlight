import { expect, test } from 'vitest';

import { Gate, Leak } from '@nightworksio/lunarlight-redact';

import {
    type Check,
    FAILURES,
    Finding,
    GRADED,
    Location,
    Report,
    Secret,
    VERSION,
    type Status,
} from '../src/index.ts';

/** A check that answers `finding`, and writes down that it ran in `ran`. */
function check(id: string, finding: Finding, ran: string[] = []): Check {
    return {
        id,
        title: id.toUpperCase(),
        run: () => {
            ran.push(`start ${id}`);
            return new Promise((resolve) => {
                setTimeout(() => {
                    ran.push(`end ${id}`);
                    resolve(finding);
                }, 1);
            });
        },
    };
}

test('a report holds what each check found, in the order they ran', async () => {
    const ran: string[] = [];
    const report = await Report.run('doctor', [
        check('a', Finding.ok('fine'), ran),
        check('b', Finding.skip('unknown'), ran),
    ]);
    expect(report.name).toBe('doctor');
    expect(report.checks.map(({ id, title, finding }) => [id, title, finding.status])).toEqual([
        ['a', 'A', 'ok'],
        ['b', 'B', 'skip'],
    ]);
    expect(ran).toEqual(['start a', 'end a', 'start b', 'end b']);
});

test('what was found some other way is added after what is there', async () => {
    const report = await Report.run('doctor', [check('a', Finding.ok('fine'))]);
    const checks = report.checks;
    report.push('config', 'The config', Finding.fail('what', 'means', 'todo'));
    expect(checks).toHaveLength(1);
    expect(report.checks.map(({ id }) => id)).toEqual(['a', 'config']);
    expect(Object.isFrozen(report.checks[1])).toBe(true);
});

test("a report's status is the worst of its checks, and skipped where nothing was looked at", () => {
    const report = new Report('doctor');
    const seen: Status[] = [report.status];
    for (const finding of [
        Finding.skip('unknown'),
        Finding.ok('fine'),
        Finding.skip('unknown'),
        Finding.warn('what', 'means', 'todo'),
        Finding.ok('fine'),
        Finding.fail('what', 'means', 'todo'),
        Finding.warn('what', 'means', 'todo'),
    ]) {
        report.push('a', 'A', finding);
        seen.push(report.status);
    }
    expect(seen).toEqual(['skip', 'skip', 'ok', 'ok', 'warn', 'warn', 'fail', 'fail']);
});

test('a report counts its checks by how they came out', () => {
    const report = new Report('doctor');
    const counts = (): number[] =>
        (['fail', 'warn', 'ok', 'skip'] as const).map((status) => report.count(status));
    expect(counts()).toEqual([0, 0, 0, 0]);
    report.push('a', 'A', Finding.ok('fine'));
    report.push('b', 'B', Finding.ok('fine'));
    report.push('c', 'C', Finding.skip('unknown'));
    report.push('d', 'D', Finding.fail('what', 'means', 'todo'));
    expect(counts()).toEqual([1, 0, 2, 1]);
});

test("the exit code is the caller's for a warning and a failure", () => {
    expect([FAILURES, GRADED]).toEqual([
        { warn: 0, fail: 1 },
        { warn: 1, fail: 2 },
    ]);
    expect(Object.isFrozen(FAILURES) && Object.isFrozen(GRADED)).toBe(true);
    const codes = { warn: 5, fail: 7 };
    const report = new Report('doctor');
    expect(report.exitCode(codes)).toBe(0);
    report.push('a', 'A', Finding.ok('fine'));
    expect(report.exitCode(codes)).toBe(0);
    report.push('b', 'B', Finding.warn('what', 'means', 'todo'));
    expect([report.exitCode(codes), report.exitCode(FAILURES), report.exitCode(GRADED)]).toEqual([
        5, 0, 1,
    ]);
    report.push('c', 'C', Finding.fail('what', 'means', 'todo'));
    expect([report.exitCode(codes), report.exitCode(FAILURES), report.exitCode(GRADED)]).toEqual([
        7, 1, 2,
    ]);
});

test('a report is one JSON document, on one line or indented', () => {
    const report = new Report('doctor');
    report.push('a', 'A', Finding.ok('fine').at(Location.atLine('f', 2)).shown('k', 'v'));
    expect(VERSION).toBe(1);
    expect(report.json()).toBe(
        '{"version":1,"name":"doctor","status":"ok","checks":[{"id":"a","title":"A",' +
            '"status":"ok","what":"fine","means":null,"todo":null,' +
            '"location":{"file":"f","line":2,"column":null},"evidence":[{"name":"k","value":"v"}]}]}',
    );
    expect(report.json(true)).toBe(JSON.stringify(JSON.parse(report.json()), null, 2));
    expect(report.json(true)).toContain('\n  "name": "doctor",\n');
    expect(new Report('doctor').json(true)).toBe(
        '{\n  "version": 1,\n  "name": "doctor",\n  "status": "skip",\n  "checks": []\n}',
    );
});

test("an application's object is kept as it was written, without its space", () => {
    const report = new Report('doctor');
    expect(report.extension).toBeUndefined();
    expect(report.json()).not.toContain('extension');
    expect(JSON.stringify(report)).toBe(report.json());
    report.setExtension('﻿{ "zone": "eu west",\r\n\t"10": 1, "2": 1.50, "said": "a \\" b\\\\" }');
    const object = '{"zone":"eu west","10":1,"2":1.50,"said":"a \\" b\\\\"}';
    expect(report.extension).toBe(object);
    expect(report.json()).toBe(
        `{"version":1,"name":"doctor","status":"skip","checks":[],"extension":${object}}`,
    );
    expect(report.json(true)).toBe(
        `{\n  "version": 1,\n  "name": "doctor",\n  "status": "skip",\n  "checks": [],\n  "extension": ${object}\n}`,
    );
    expect(JSON.parse(JSON.stringify(report))).toEqual(JSON.parse(report.json()));
    const sarif = report.sarif();
    expect(sarif.endsWith(`,"properties":{"extension":${object}}}]}`)).toBe(true);
    expect(JSON.parse(report.sarif(undefined, undefined, true))).toEqual(JSON.parse(sarif));
    expect(report.codeQuality()).toBe('[]');
    // A key of no characters ends where it begins, and the space after it is taken out.
    report.setExtension('{"": "a b", "c" : 1}');
    expect(report.extension).toBe('{"":"a b","c":1}');
});

test("an application's object that is no object, or says a key twice, is refused", () => {
    const report = new Report('doctor');
    report.setExtension('{"kept":true}');
    for (const [text, kind] of [
        ['[]', 'not_an_object'],
        ['{"a":1,"a":2}', 'repeated'],
        ['{', 'end'],
        ['', 'end'],
    ] as const) {
        expect(() => {
            report.setExtension(text);
        }).toThrow(expect.objectContaining({ kind }));
        expect(report.extension).toBe('{"kept":true}');
    }
});

test("a check's text that reads as the stand-in of the object is written as it is", () => {
    const report = new Report('null');
    report.push('null', 'null', Finding.skip('null'));
    report.setExtension('{"a":null}');
    const log = JSON.parse(report.sarif()) as {
        runs: { tool: { driver: { name: string } }; properties: unknown }[];
    };
    expect(log.runs[0]?.tool.driver.name).toBe('null');
    expect(log.runs[0]?.properties).toEqual({ extension: { a: null } });
});

test("an application's object the gate finds a secret in is refused, and the report kept", () => {
    const gate = new Gate([new Secret('hunter2-hunter2')]);
    const report = new Report('doctor');
    report.setExtensionChecked(gate, '{ "zone": "eu" }');
    expect(report.extension).toBe('{"zone":"eu"}');
    for (const text of [
        '{"password":"hunter2-hunter2"}',
        '{"url":"https://a:hunter2%2Dhunter2@b"}',
        '{"key":"aHVudGVyMi1odW50ZXIy"}',
    ]) {
        expect(() => {
            report.setExtensionChecked(gate, text);
        }).toThrow(Leak);
        expect(report.extension).toBe('{"zone":"eu"}');
    }
    // What is no object is refused before the gate reads it.
    for (const text of ['[]', '["hunter2-hunter2"]']) {
        expect(() => {
            report.setExtensionChecked(gate, text);
        }).toThrow(expect.objectContaining({ kind: 'not_an_object' }));
    }
    expect(report.extension).toBe('{"zone":"eu"}');
    report.setExtensionChecked(new Gate([]), '{}');
    expect(report.extension).toBe('{}');
});

/** A timer whose wait ends at once, and one whose wait never ends. */
const now = { sleep: (): Promise<void> => Promise.resolve() };
const ever = { sleep: (): Promise<void> => new Promise<void>(() => undefined) };

/** A check that never answers. */
const never: Check = {
    id: 'never',
    title: 'Never',
    run: () => new Promise<Finding>(() => undefined),
};

test('a check that gives no answer in time fails, and the next one runs', async () => {
    const ran: string[] = [];
    const next: Check = {
        id: 'a',
        title: 'A',
        run: () => {
            ran.push('a');
            return Promise.resolve(Finding.ok('fine'));
        },
    };
    const report = await Report.runWithin('doctor', [never, next], now, 2500.9);
    expect(report.checks[0]).toEqual({
        id: 'never',
        title: 'Never',
        finding: Finding.fail(
            'The check gave no answer within 2500 ms.',
            'What it looks at may wait on a service that does not answer, ' +
                'so what it would have found is not known.',
            'Find out what it waits on, or give it more time.',
        ),
    });
    expect(report.checks[1]?.finding.status).toBe('ok');
    expect(ran).toEqual(['a']);
    const none = await Report.runWithin('doctor', [never], now, -1);
    expect(none.checks[0]?.finding.what).toBe('The check gave no answer within 0 ms.');
});

test('a check that answers in time is reported as it answered', async () => {
    const answers: Check = {
        id: 'b',
        title: 'B',
        run: () => Promise.resolve(Finding.skip('why')),
    };
    for (const timer of [now, ever]) {
        const checks = [answers, check('a', Finding.ok('fine'))];
        const report = await Report.runWithin('doctor', checks, timer, 0);
        expect(report.checks.map(({ id, finding }) => [id, finding.status])).toEqual([
            ['b', 'skip'],
            ['a', timer === now ? 'fail' : 'ok'],
        ]);
    }
});
