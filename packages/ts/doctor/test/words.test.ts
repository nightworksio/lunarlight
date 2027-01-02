// What a report says around its findings is said in the language of its reader.
import { inline } from '@nightworksio/lunarlight-ci';
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { Finding, Location, Report, type Say } from '../src/index.ts';

/** Each message as its id, but for `means`, which has no words, and `todo`, whose word is markup. */
const byId: Say = ({ id }) => {
    if (id === 'doctor.field.means') {
        return undefined;
    }
    return id === 'doctor.field.todo' ? 'a\n<b>' : id;
};

/** A report of one finding with every part. */
function whole(): Report {
    const report = new Report('doctor');
    const finding = Finding.warn('what', 'means', 'todo').at(Location.atLine('a', 3));
    report.push('a', 'A', finding.shown('seen', 'it'));
    return report;
}

test('the text lines up under the widest name, and hides no character of one', () => {
    const report = whole();
    expect(report.text(() => undefined)).toBe(report.text());
    expect(report.text(byId)).toBe(
        '[warn] a: A\n' +
            '  doctor.field.what: what\n' +
            '  means:             means\n' +
            '  a\\n<b>:            todo\n' +
            '  doctor.field.at:   a:3\n' +
            '  - seen: it\n' +
            '[warn] doctor.counted\n',
    );
});

test('a summary says its words as text and never as markup', () => {
    const report = whole();
    expect(report.markdown(undefined, () => undefined)).toBe(report.markdown());
    const told = report.markdown(undefined, byId);
    expect(told).toBe(
        `## doctor: warn\n\n${inline('doctor.tally')}\n\n### warn: A\n\n` +
            `- ${inline('doctor.field.id')}: <code>a</code>\n` +
            `- ${inline('doctor.field.what')}: what\n` +
            '- means: means\n' +
            `- ${inline('a\n<b>')}: todo\n` +
            `- ${inline('doctor.field.at')}: <code>${inline('a:3')}</code>\n` +
            `- ${inline('doctor.field.evidence')}:\n` +
            '  - <code>seen</code>: it\n',
    );
    expect(told).not.toContain('<b>');
    const left = `\n${inline('doctor.left_out')}\n`;
    expect(report.markdown(told.length - 1, byId).endsWith(left)).toBe(true);
});

/** A report whose every sentence a message says but one. */
function messaged(): Report {
    const report = new Report('doctor');
    const finding = Finding.warn(
        new Message('acme.what', 'It is slow.'),
        'Each answer waits.',
        new Message('acme.todo', 'Look at it.'),
    );
    report.push('a', new Message('acme.title', 'The cache'), finding.at(Location.atLine('a', 3)));
    report.setExtension('{"a":1}');
    return report;
}

/** Each message of a check in Dutch, but for `todo`, which has no words. */
const dutch: Say = ({ id }) =>
    ({ 'acme.title': 'De cache', 'acme.what': 'Hij is traag.' })[id as 'acme.title' | 'acme.what'];

test('a finding made of messages is said in the language of its reader, and a text as it is', () => {
    const [english, told] = [messaged(), messaged().translated(dutch)];
    const [checked] = told.checks;
    expect(checked?.title).toBe('De cache');
    const { what, means, todo, location } = checked?.finding ?? {};
    expect([what, means, todo]).toEqual(['Hij is traag.', 'Each answer waits.', 'Look at it.']);
    expect(String(location)).toBe('a:3');
    expect(told.extension).toBe('{"a":1}');
    expect(english.text(dutch)).toBe(told.text());
    expect(english.markdown(undefined, dutch)).toBe(told.markdown());
    expect(english.checks[0]?.finding.what).toBe('It is slow.');
});

test('what a program reads is the same in every language', () => {
    const [english, told] = [messaged(), messaged().translated(dutch)];
    const read = (report: Report): unknown =>
        (JSON.parse(report.json()) as { checks: { said: unknown }[] }).checks[0]?.said;
    expect(read(told)).toEqual(read(english));
    expect(read(told)).toEqual({
        title: { id: 'acme.title', arguments: {} },
        what: { id: 'acme.what', arguments: {} },
        todo: { id: 'acme.todo', arguments: {} },
    });
    const prints = (report: Report) => report.codeQuality().match(/"fingerprint":"[0-9a-f]+"/g);
    expect(prints(told)).toEqual(prints(english));
    expect(told.codeQuality()).toContain('Hij is traag.');
    const { whatSaid, meansSaid, todoSaid } = told.checks[0]?.finding ?? {};
    expect([whatSaid?.id, meansSaid, todoSaid?.id]).toEqual(['acme.what', undefined, 'acme.todo']);
});

test('a check said in words alone is written with no message', () => {
    expect(whole().json()).not.toContain('"said"');
    expect(whole().checks[0]?.finding.todoSaid).toBeUndefined();
    expect(Finding.ok('fine').translated(dutch).meansSaid).toBeUndefined();
});
