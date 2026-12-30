import { expect, test } from 'vitest';

import {
    Evidence,
    Finding,
    Location,
    STATUSES,
    Secret,
    SecretText,
    type Status,
    worst,
} from '../src/index.ts';

test('the worse of two statuses is the one a reader acts on, and a skip is below a pass', () => {
    expect(STATUSES).toEqual(['fail', 'warn', 'ok', 'skip']);
    const ranked: Status[] = ['skip', 'ok', 'warn', 'fail'];
    for (const [low, one] of ranked.entries()) {
        for (const [high, other] of ranked.entries()) {
            expect(worst(one, other)).toBe(ranked[Math.max(low, high)]);
        }
    }
});

test('a location is a file, a line in it or a column in the line', () => {
    const file = Location.inFile('app.toml');
    const line = Location.atLine('app.toml', 3);
    const column = Location.atColumn('app.toml', 3, 7);
    expect([file.file, file.line, file.column]).toEqual(['app.toml', undefined, undefined]);
    expect([line.line, line.column]).toEqual([3, undefined]);
    expect([column.line, column.column]).toEqual([3, 7]);
    expect([String(file), String(line), String(column)]).toEqual([
        'app.toml',
        'app.toml:3',
        'app.toml:3:7',
    ]);
    expect(JSON.stringify([file, column])).toBe(
        '[{"file":"app.toml","line":null,"column":null},{"file":"app.toml","line":3,"column":7}]',
    );
});

test('zero is no line and no column, and a column is only given with its line', () => {
    expect(String(Location.atLine('a', 0))).toBe('a');
    expect(String(Location.atColumn('a', 0, 7))).toBe('a');
    expect(Location.atColumn('a', 0, 7).column).toBeUndefined();
    expect(String(Location.atColumn('a', 3, 0))).toBe('a:3');
    expect(String(Location.atColumn('a', 0xffff_ffff, 0xffff_ffff))).toBe(
        'a:4294967295:4294967295',
    );
});

test('a backslash between the parts of a file is a slash', () => {
    expect(Location.inFile('config\\app.toml').file).toBe('config/app.toml');
    expect(Location.atLine('a\\b\\c', 3).file).toBe('a/b/c');
    expect(Location.atColumn('config\\app.toml', 3, 7).toString()).toBe('config/app.toml:3:7');
});

test('a file is within the root unless it is absolute or climbs out', () => {
    for (const file of [
        'app.toml',
        'config/app.toml',
        '',
        'a..b/c.toml',
        'a/.../b',
        './a',
        'ab:c',
        '1:/a',
        'é:/a',
    ]) {
        expect(Location.inFile(file).isWithinRoot()).toBe(true);
    }
    for (const file of [
        '/home/someone/app.toml',
        '/',
        'C:/work/app.toml',
        'c:app.toml',
        'C:\\work\\app.toml',
        '\\\\server\\share\\app.toml',
        '..',
        '../app.toml',
        'config/../../app.toml',
        'config/..',
    ]) {
        expect(Location.atLine(file, 3).isWithinRoot()).toBe(false);
    }
});

test('a line or a column that no 32 bits hold is refused', () => {
    for (const count of [-1, 1.5, 0x1_0000_0000, Number.NaN, Infinity]) {
        expect(() => Location.atLine('a', count)).toThrow(
            new RangeError('a line is a whole number from 0 to 4294967295'),
        );
        expect(() => Location.atColumn('a', 1, count)).toThrow(
            new RangeError('a column is a whole number from 0 to 4294967295'),
        );
    }
});

test('evidence is printed less its secrets, and written as null where it is all secret', () => {
    const secret = new Secret('specimen-value-1234', 'KEY');
    const cases: [Evidence, string, string | null][] = [
        [Evidence.shown('a', 'plain'), 'plain', 'plain'],
        [Evidence.shown('a', ''), '', ''],
        [Evidence.shown('a', secret), '[REDACTED:KEY]', null],
        [Evidence.shown('a', new SecretText()), '', ''],
        [Evidence.shown('a', new SecretText(['', secret, ''])), '[REDACTED:KEY]', null],
        [Evidence.shown('a', new SecretText(['x', secret])), 'x[REDACTED:KEY]', 'x[REDACTED:KEY]'],
        [Evidence.displayed('a', 42), '42', '42'],
        [Evidence.withheld('a'), '[REDACTED]', null],
    ];
    for (const [evidence, printed, written] of cases) {
        expect(evidence.name).toBe('a');
        expect(evidence.printed()).toBe(printed);
        expect(evidence.isWithheld).toBe(written === null);
        expect(evidence.toJSON()).toEqual({ name: 'a', value: written });
    }
    expect(Evidence.withheld('a').value).toBeUndefined();
    const text = new SecretText(['x']);
    expect(Evidence.shown('a', text).value).toBe(text);
});

test('a finding is made by its status and given more without being changed', () => {
    const ok = Finding.ok('fine');
    expect([ok.status, ok.what, ok.means, ok.todo, ok.location]).toEqual([
        'ok',
        'fine',
        undefined,
        undefined,
        undefined,
    ]);
    expect(ok.evidence).toEqual([]);
    expect(Finding.skip('unknown').status).toBe('skip');
    const warned = Finding.warn('costly', 'it costs', 'pay');
    expect([warned.status, warned.means, warned.todo]).toEqual(['warn', 'it costs', 'pay']);
    const failed = Finding.fail('broken', 'it breaks', 'mend');
    expect([failed.status, failed.what, failed.means, failed.todo]).toEqual([
        'fail',
        'broken',
        'it breaks',
        'mend',
    ]);

    for (const status of STATUSES) {
        const said = Finding.said(status, 'x is above its default; set it back.');
        expect([said.status, said.what, said.means, said.todo, said.location]).toEqual([
            status,
            'x is above its default; set it back.',
            undefined,
            undefined,
            undefined,
        ]);
        expect(said.evidence).toEqual([]);
    }
    expect(Finding.said('ok', 'fine')).toEqual(ok);
    expect(JSON.stringify(Finding.said('fail', 'broken; mend it'))).toBe(
        '{"status":"fail","what":"broken; mend it","means":null,"todo":null,"location":null,"evidence":[]}',
    );

    const location = Location.atLine('app.toml', 3);
    const more = ok
        .withMeans('means')
        .withTodo('todo')
        .at(location)
        .shown('shown', 'value')
        .displayed('displayed', 7)
        .withheld('withheld')
        .with(Evidence.shown('with', 'more'));
    expect([more.status, more.what, more.means, more.todo, more.location]).toEqual([
        'ok',
        'fine',
        'means',
        'todo',
        location,
    ]);
    expect(more.evidence.map((evidence) => evidence.toJSON())).toEqual([
        { name: 'shown', value: 'value' },
        { name: 'displayed', value: '7' },
        { name: 'withheld', value: null },
        { name: 'with', value: 'more' },
    ]);
    expect(Object.isFrozen(more.evidence)).toBe(true);
    expect([ok.means, ok.todo, ok.location, ok.evidence.length]).toEqual([
        undefined,
        undefined,
        undefined,
        0,
    ]);
    expect(more.withMeans('again').todo).toBe('todo');
});

test('a finding is written with every key, in the order of the format', () => {
    expect(JSON.stringify(Finding.skip('unknown'))).toBe(
        '{"status":"skip","what":"unknown","means":null,"todo":null,"location":null,"evidence":[]}',
    );
    const pointed = Finding.fail('a', 'b', 'c').at(Location.inFile('f')).withheld('k');
    expect(JSON.stringify(pointed)).toBe(
        '{"status":"fail","what":"a","means":"b","todo":"c",' +
            '"location":{"file":"f","line":null,"column":null},' +
            '"evidence":[{"name":"k","value":null}]}',
    );
});
