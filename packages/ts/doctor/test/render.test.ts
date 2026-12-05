import { expect, test } from 'vitest';

import { escaped } from '../src/render.ts';
import { Finding, Location, Report, Secret } from '../src/index.ts';

/** The character at `point`, written so that no source file holds one nobody sees. */
const at = (point: number): string => String.fromCodePoint(point);

/** The escape of the character at `point`, as the text renderer writes it. */
const escape = (point: number): string => `${String.fromCharCode(92)}u{${point.toString(16)}}`;

const SPECIMEN = 'specimen-value-1234';

test('a report is written check by check, and counted on its last line', () => {
    const report = new Report('acme doctor');
    report.push('cache.kind', 'The cache', Finding.ok('A cache is set.').shown('cache', 'redis'));
    report.push(
        'cache.ttl',
        'The lifetime',
        Finding.warn('It is long.', 'Old answers are kept.', 'Lower it.').at(
            Location.atColumn('app.toml', 4, 7),
        ),
    );
    report.push('mail', 'The mail', Finding.skip('No mail is set.').withTodo('Set one.'));
    expect(report.text()).toBe(
        '[ok]   cache.kind: The cache\n' +
            '  what:  A cache is set.\n' +
            '  - cache: redis\n' +
            '[warn] cache.ttl: The lifetime\n' +
            '  what:  It is long.\n' +
            '  means: Old answers are kept.\n' +
            '  todo:  Lower it.\n' +
            '  at:    app.toml:4:7\n' +
            '[skip] mail: The mail\n' +
            '  what:  No mail is set.\n' +
            '  todo:  Set one.\n' +
            '[warn] acme doctor: 0 failed, 1 warned, 1 ok, 1 skipped\n',
    );
});

test('a report with nothing in it is its count alone', () => {
    expect(new Report('doctor').text()).toBe(
        '[skip] doctor: 0 failed, 0 warned, 0 ok, 0 skipped\n',
    );
});

test('no credential is in the lines or the annotations', () => {
    const report = new Report('doctor');
    report.push('key', 'The key', Finding.fail('a', 'b', 'c').shown('key', new Secret(SPECIMEN)));
    expect(report.text()).toContain('  - key: [REDACTED]\n');
    expect(report.github()).toContain('%0Akey: [REDACTED]\n');
    for (const written of [report.text(), report.json(), report.json(true), report.github()]) {
        expect(written).not.toContain(SPECIMEN);
    }
});

test('a value of several lines keeps them and starts none of its own', () => {
    const report = new Report('doctor');
    report.push(
        'probe',
        'The probe',
        Finding.warn(
            'probe: Error: unknown option\nUse -help for a list of options.',
            'first\r\nsecond',
            'third',
        ).shown('answer', '100% done\r\n::error::forged\n  ::warning::indented'),
    );
    expect(report.text()).toBe(
        '[warn] probe: The probe\n' +
            '  what:  probe: Error: unknown option\n' +
            '  | Use -help for a list of options.\n' +
            '  means: first\n' +
            '  | second\n' +
            '  todo:  third\n' +
            '  - answer: 100% done\n' +
            '  | ::error::forged\n' +
            '  |   ::warning::indented\n' +
            '[warn] doctor: 0 failed, 1 warned, 0 ok, 0 skipped\n',
    );
});

test('a value that ends its last line is followed by an empty one', () => {
    const report = new Report('doctor');
    report.push('a', 'A', Finding.ok('ended\n').shown('empty', ''));
    expect(report.text()).toBe(
        '[ok]   a: A\n  what:  ended\n  | \n  - empty: \n[ok]   doctor: 0 failed, 0 warned, 1 ok, 0 skipped\n',
    );
});

test('no line begins with what the doctor was handed', () => {
    const forged = '::error::forged\n::add-mask::x\r\n::stop-commands::y';
    const report = new Report(forged);
    report.push(forged, forged, Finding.fail(forged, forged, forged).shown(forged, forged));
    const lines = report.text().split('\n');
    expect(lines.pop()).toBe('');
    expect(lines).toHaveLength(22);
    for (const line of lines) {
        expect(line.trimStart().startsWith('::')).toBe(false);
    }
    const annotations = report.github().split('\n');
    expect(annotations).toEqual([expect.stringMatching(/^::error title=/), '']);
});

test('a control character is written as its escape, and a lone return as one', () => {
    const report = new Report('doc\ttor');
    report.push(
        `bell${at(7)}`,
        'lone\rreturn',
        Finding.ok(`${at(0x1b)}[31mred${at(0x1b)}[0m and a tab\there`).shown(
            `nel${at(0x85)}`,
            `nul${at(0)} and ${at(0xe9)} and ${at(0x2713)}`,
        ),
    );
    const backslash = String.fromCharCode(92);
    expect(report.text()).toBe(
        `[ok]   bell${escape(7)}: lone${backslash}rreturn\n` +
            `  what:  ${escape(0x1b)}[31mred${escape(0x1b)}[0m and a tab${backslash}there\n` +
            `  - nel${escape(0x85)}: nul${escape(0)} and ${at(0xe9)} and ${at(0x2713)}\n` +
            `[ok]   doc${backslash}ttor: 0 failed, 0 warned, 1 ok, 0 skipped\n`,
    );
});

test('a character that shows as nothing is written as its escape', () => {
    const report = new Report('doctor');
    report.push(
        `user${at(0x202e)}nimda`,
        `zero${at(0x200b)}width`,
        Finding.ok(`soft${at(0xad)}hyphen, tag${at(0xe0041)}`).shown(
            `isolate${at(0x2066)}d`,
            `bom${at(0xfeff)}, joined${at(0x200d)}`,
        ),
    );
    expect(report.text()).toBe(
        `[ok]   user${escape(0x202e)}nimda: zero${escape(0x200b)}width\n` +
            `  what:  soft${escape(0xad)}hyphen, tag${escape(0xe0041)}\n` +
            `  - isolate${escape(0x2066)}d: bom${escape(0xfeff)}, joined${escape(0x200d)}\n` +
            '[ok]   doctor: 0 failed, 0 warned, 1 ok, 0 skipped\n',
    );
});

test('the escaped characters are the listed ones and no others', () => {
    const listed = [
        [0xad, 0xad],
        [0x61c, 0x61c],
        [0x180e, 0x180e],
        [0x200b, 0x200f],
        [0x2028, 0x202e],
        [0x2060, 0x206f],
        [0xfeff, 0xfeff],
        [0xfff9, 0xfffb],
        [0x13430, 0x1343f],
        [0x1bca0, 0x1bca3],
        [0x1d173, 0x1d17a],
        [0xe0000, 0xe007f],
        [0x0, 0x1f],
        [0x7f, 0x9f],
    ];
    let count = 0;
    for (let point = 0; point <= 0x10ffff; point += 1) {
        const expected = listed.some(([first = 0, last = 0]) => point >= first && point <= last);
        if (escaped(point) !== expected) {
            expect.fail(`U+${point.toString(16)} is escaped: ${String(escaped(point))}`);
        }
        count += Number(expected);
    }
    expect(count).toBe(1 + 1 + 1 + 5 + 7 + 16 + 1 + 3 + 16 + 4 + 8 + 128 + 32 + 33);
    for (const point of [0x20, 0x7e, 0xa0, 0xe9, 0x2713, 0xfe0f, 0x202f, 0x2027, 0x205f]) {
        expect(escaped(point)).toBe(false);
    }
});

test('each check that did not simply hold is one annotation', () => {
    const report = new Report('doctor');
    report.push('a', 'A', Finding.ok('fine').at(Location.inFile('a')));
    report.push('b', 'B', Finding.warn('what', 'means', 'todo'));
    report.push('c', 'C', Finding.fail('what', 'means', 'todo').shown('key', 'value'));
    report.push('d', 'D', Finding.skip('unknown'));
    expect(report.github()).toBe(
        '::warning title=doctor%3A B::what%0Ameans%0Atodo\n' +
            '::error title=doctor%3A C::what%0Ameans%0Atodo%0Akey: value\n' +
            '::notice title=doctor%3A D::unknown\n',
    );
});

test('a report that holds annotates nothing', () => {
    const report = new Report('doctor');
    report.push('a', 'A', Finding.ok('fine'));
    expect(report.github()).toBe('');
    expect(new Report('doctor').github()).toBe('');
});

test('an annotation is placed where the finding points', () => {
    const report = new Report('doctor');
    const failed = Finding.fail('what', 'means', 'todo');
    report.push('a', 'A', failed.at(Location.inFile('app.toml')));
    report.push('b', 'B', failed.at(Location.atLine('app.toml', 3)));
    report.push('c', 'C', failed.at(Location.atColumn('app.toml', 3, 7)));
    expect(report.github().split('\n').slice(0, 3)).toEqual([
        '::error title=doctor%3A A,file=app.toml::what%0Ameans%0Atodo',
        '::error title=doctor%3A B,file=app.toml,line=3::what%0Ameans%0Atodo',
        '::error title=doctor%3A C,file=app.toml,line=3,col=7::what%0Ameans%0Atodo',
    ]);
});

test('a message, a title and a file stay what they are in', () => {
    const report = new Report('doc, tor: 1');
    report.push(
        'a',
        'T, it: is',
        Finding.skip('50% done\r\nnext').at(Location.atLine('a,line=9::b%\r\n', 1)),
    );
    expect(report.github()).toBe(
        '::notice title=doc%2C tor%3A 1%3A T%2C it%3A is,file=a%2Cline=9%3A%3Ab%25%0D%0A,line=1' +
            '::50%25 done%0D%0Anext\n',
    );
});
