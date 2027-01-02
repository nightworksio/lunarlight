import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { quick } from '../../tools/quick.ts';
import { fields } from '../../tools/vectors.ts';
import { Redactor } from '../src/index.ts';
import { LONGEST_LINE } from '../src/stream.ts';
import { cut } from './answer.ts';
import { numbers } from './numbers.ts';
import { chunks, joined, known, streamed, utf8, whole } from './texts.ts';

/** Each text is read twice for every place in it, which coverage makes minutes of. */
const LONG = 600_000;

test('the text of a vector is answered the same wherever it is cut', { timeout: LONG }, () => {
    // A stream stands a marker for a line too long to hold, which a whole text is read past.
    const vectors = vectorsOf('redact').filter(
        ({ input, expect }) =>
            'text' in input &&
            String(input['text']).length <= LONGEST_LINE &&
            'ok' in fields(expect),
    );
    expect(vectors.length).toBeGreaterThan(0);
    vectors.forEach(({ input }) => {
        cut(input, quick(1, 7));
    });
});

/** Short texts over a small alphabet, where every value, marker and shape meets every other. */
test('any text is redacted the same whole, twice and in pieces', () => {
    const below = numbers(0x9e37_79b9);
    const parts = ['a', 'b', 'c', '#', '[X]', '[', 'X', ']', '\n', '\r', 'ab'];
    // What a URL, a form and a JSON string escape, whole and in part.
    parts.push('%62', String.raw`\u0061`, '\\', '%', '+', ' ');
    const values = ['ab', 'bca', 'a\nb', 'X', ']a', 'b[', 'c\n\nc', 'aaa', 'a b'];
    const shapes = [
        { name: 'run', pattern: '#([a-c]+)' },
        { name: 'end', pattern: 'c$' },
        { name: 'pair', pattern: String.raw`b\[?b` },
    ];
    for (let turn = 0; turn < quick(100, 20); turn++) {
        const chosen = values.filter(() => below(3) === 0);
        const redactor = new Redactor({
            marker: '[X]',
            keys: {},
            known: known(...chosen),
            shapes: shapes.slice(below(4)),
        });
        for (let again = 0; again < 10; again++) {
            const text = Array.from({ length: below(14) }, () => parts[below(parts.length)]).join(
                '',
            );
            same(redactor, text, below(5) + 1);
        }
    }
});

/** Pieces of real text, put together in ways nobody writes it. */
test('keys and private keys are redacted the same whole, twice and in pieces', () => {
    const below = numbers(0x4f6c_dd1d);
    const parts = [
        '-----BEGIN RSA PRIV<>ATE KEY-----',
        '-----END RSA PRIV<>ATE KEY-----',
        ...['QUJDRA==', 'log |', '\n', '\n', '\r\n', '\\n', ' ', ' ', '[REDACTED]', 'hunter2'],
        ...['password', 'api_key', '"token"', '=', ': ', ':', '"', '\\"', '&', ';', '{', ']'],
        ...['one\ntwo', 'Version: 1', 'Authorization: ', 'Token', 'a="b', 'dek', '<token>'],
        ...['</token>', ' --password ', 'curl -u a:b', 'secret: |\n  ', '\n    '],
        ...['password:\n  ', 'password: "', 'password = ', "'", '"""', '`', '\\\n', '!s3cr3t '],
        ...['&a ', '# ', '<<EOT\n', "$(cat <<'EOT'\n", '\nEOT'],
    ];
    const redactor = new Redactor({ known: known('one\ntwo', 'QUJD') });
    for (let turn = 0; turn < quick(500, 100); turn++) {
        const text = Array.from({ length: below(16) }, () => parts[below(parts.length)]).join('');
        const size = below(9) + 1;
        same(redactor, joined(text), size);
        const short = (size: number) =>
            streamed(redactor.stream({ longestLine: 40 }), chunks(utf8(joined(text)), size));
        expect(short(size), `${text} by ${size}`).toEqual(short(999));
    }
});

function same(redactor: Redactor, text: string, size: number): void {
    const once = whole(redactor, text);
    expect(redactor.text(once[0]), text).toBe(once[0]);
    expect(streamed(redactor.stream(), chunks(utf8(text), size)), `${text} by ${size}`).toEqual(
        once,
    );
}
