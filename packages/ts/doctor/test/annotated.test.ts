// A report as the annotations of a check run: each check that did not simply hold is placed or
// listed apart, and what is placed is what the forge's package takes.
import { expect, test } from 'vitest';

import { Api } from '@nightworksio/lunarlight-forge';
import { updateCheckRun } from '@nightworksio/lunarlight-forge-ci';
import { exposedBody } from '@nightworksio/lunarlight-http';

import { tables } from '../../tools/files.ts';
import { Finding, Location, type Placed, Report, Secret } from '../src/index.ts';

const SPECIMEN = 'specimen-value-1234';

/** A report with a check of every status, each pointing where its id says. */
function specimen(): Report {
    const report = new Report('doctor');
    report.push('held', 'Holds', Finding.ok('fine').at(Location.inFile('app.toml')));
    report.push('nowhere', 'No file', Finding.fail('what', 'means', 'todo'));
    report.push(
        'whole',
        'A whole file',
        Finding.warn('what', 'means', 'todo').at(Location.inFile('config/app.toml')),
    );
    report.push(
        'line',
        'A line',
        Finding.fail('what', 'means', 'todo').at(Location.atLine('config/app.toml', 3)),
    );
    report.push(
        'column',
        'A column',
        Finding.skip('why').at(Location.atColumn('config/app.toml', 4, 7)),
    );
    report.push('skipped', 'Not run', Finding.skip('why'));
    return report;
}

/** `placed` without the checks they are of, each by its id. */
function read(placed: readonly Placed[]): unknown[] {
    return placed.map(({ checked, ...said }) => ({ id: checked.id, ...said }));
}

const WHOLE = {
    id: 'whole',
    path: 'config/app.toml',
    line: 1,
    columns: undefined,
    level: 'warning',
    title: 'doctor: A whole file',
    message: 'what\nmeans\ntodo',
};

const LINE = {
    id: 'line',
    path: 'config/app.toml',
    line: 3,
    columns: undefined,
    level: 'failure',
    title: 'doctor: A line',
    message: 'what\nmeans\ntodo',
};

const COLUMN = {
    id: 'column',
    path: 'config/app.toml',
    line: 4,
    columns: [7, 7],
    level: 'notice',
    title: 'doctor: A column',
    message: 'why',
};

test('each check that did not simply hold and points at a file is one annotation', () => {
    const report = specimen();
    const { placed, unplaced } = report.annotated();
    expect(read(placed)).toStrictEqual([WHOLE, LINE, COLUMN]);
    expect(unplaced.map(({ id }) => id)).toEqual(['nowhere', 'skipped']);
    // The check an annotation is of, and one that is unplaced, is the report's own.
    expect(placed.map(({ checked }) => checked)).toEqual(report.checks.slice(2, 5));
    expect(unplaced).toEqual([report.checks[1], report.checks[5]]);
});

test('a finding that points at no file is put at the file named, on its first line', () => {
    const { placed, unplaced } = specimen().annotated('doctor.toml');
    expect(read(placed)).toStrictEqual([
        {
            id: 'nowhere',
            path: 'doctor.toml',
            line: 1,
            columns: undefined,
            level: 'failure',
            title: 'doctor: No file',
            message: 'what\nmeans\ntodo',
        },
        WHOLE,
        LINE,
        COLUMN,
        {
            id: 'skipped',
            path: 'doctor.toml',
            line: 1,
            columns: undefined,
            level: 'notice',
            title: 'doctor: Not run',
            message: 'why',
        },
    ]);
    expect(unplaced).toEqual([]);
});

test('a finding whose file is not written from the root is placed as one with none', () => {
    const report = new Report('doctor');
    for (const [id, file] of [
        ['home', '/home/someone/app.toml'],
        ['drive', 'C:\\work\\app.toml'],
        ['up', 'config/../../app.toml'],
        ['within', 'config\\app.toml'],
    ] as const) {
        report.push(id, id, Finding.fail('what', 'means', 'todo').at(Location.atLine(file, 3)));
    }
    const { placed, unplaced } = report.annotated();
    expect(unplaced.map(({ id }) => id)).toEqual(['home', 'drive', 'up']);
    expect(placed.map(({ path, line }) => [path, line])).toEqual([['config/app.toml', 3]]);
    expect(report.codeQualityUnplaced()).toEqual(unplaced);
    const put = report.annotated('doctor.toml').placed.map(({ path, line }) => [path, line]);
    expect(put).toEqual([
        ['doctor.toml', 1],
        ['doctor.toml', 1],
        ['doctor.toml', 1],
        ['config/app.toml', 3],
    ]);
    expect(report.github().split('\n')[0]).toBe(
        '::error title=doctor%3A home::what%0Ameans%0Atodo',
    );
});

test('every check holds, is placed or is unplaced', () => {
    const report = specimen();
    for (const file of [undefined, 'doctor.toml']) {
        const { placed, unplaced } = report.annotated(file);
        expect(report.count('ok') + placed.length + unplaced.length).toBe(report.checks.length);
    }
    const none = new Report('doctor').annotated('doctor.toml');
    expect(none).toEqual({ placed: [], unplaced: [] });
});

test('it is written as JSON, on one line or indented', () => {
    const report = specimen();
    expect(report.annotations()).toBe(
        '{"placed":[' +
            '{"path":"config/app.toml","line":1,"column":null,"level":"warning",' +
            '"title":"doctor: A whole file","message":"what\\nmeans\\ntodo"},' +
            '{"path":"config/app.toml","line":3,"column":null,"level":"failure",' +
            '"title":"doctor: A line","message":"what\\nmeans\\ntodo"},' +
            '{"path":"config/app.toml","line":4,"column":7,"level":"notice",' +
            '"title":"doctor: A column","message":"why"}],' +
            '"unplaced":["nowhere","skipped"]}',
    );
    const put: unknown = JSON.parse(report.annotations('doctor.toml'));
    expect(put).toMatchObject({
        unplaced: [],
        placed: [{ path: 'doctor.toml', line: 1 }, {}, {}, {}, {}],
    });
    const indented = report.annotations(undefined, true);
    expect(indented.startsWith('{\n  "placed": [\n    {\n      "path": ')).toBe(true);
    expect(JSON.parse(indented)).toEqual(JSON.parse(report.annotations()));
    expect(new Report('doctor').annotations()).toBe('{"placed":[],"unplaced":[]}');
});

test('no credential is in an annotation', () => {
    const report = new Report('doctor');
    report.push(
        'key',
        'A key',
        Finding.skip('held').at(Location.inFile('app.toml')).shown('key', new Secret(SPECIMEN)),
    );
    const { placed } = report.annotated();
    expect(placed[0]?.message).toBe('held\nkey: [REDACTED]');
    expect(JSON.stringify(placed)).not.toContain(SPECIMEN);
    expect(report.annotations()).toBe(
        '{"placed":[{"path":"app.toml","line":1,"column":null,"level":"notice",' +
            '"title":"doctor: A key","message":"held\\nkey: [REDACTED]"}],"unplaced":[]}',
    );
});

test('each level is one the forge has, and the forge takes what is placed', () => {
    const { placed } = specimen().annotated('doctor.toml');
    const levels = tables('forge')['ANNOTATION_LEVELS'];
    for (const { level } of placed) {
        expect(levels).toContain(level);
    }
    const flow = updateCheckRun(Api.github().repository('a/b'), 7, {
        output: { title: 'doctor', summary: '2 failed' },
        annotations: placed,
    });
    const body = JSON.parse(exposedBody(flow.start()) as string) as {
        output: { annotations: unknown[] };
    };
    expect(body.output.annotations.slice(1, 4)).toEqual([
        {
            path: 'config/app.toml',
            start_line: 1,
            end_line: 1,
            annotation_level: 'warning',
            message: 'what\nmeans\ntodo',
            title: 'doctor: A whole file',
        },
        {
            path: 'config/app.toml',
            start_line: 3,
            end_line: 3,
            annotation_level: 'failure',
            message: 'what\nmeans\ntodo',
            title: 'doctor: A line',
        },
        {
            path: 'config/app.toml',
            start_line: 4,
            end_line: 4,
            start_column: 7,
            end_column: 7,
            annotation_level: 'notice',
            message: 'why',
            title: 'doctor: A column',
        },
    ]);
    expect(body.output.annotations).toHaveLength(5);
});
