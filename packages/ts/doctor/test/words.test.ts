// What a report says around its findings is said in the language of its reader.
import { inline } from '@nightworksio/lunarlight-ci';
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
