// Lines that the Rust crate answered, and that this package has to answer the same.
//
// They are every text the Rust crate's own tests of withholding are written with, and lines put
// together from the pieces each rule starts at, stops at or looks past. Only a digest of each answer
// of the Rust crate is kept, in `expected.json`, and `../answer.ts` says what is digested.
// `expect.ts` makes that file again where the Rust crate changes. The PHP package's
// `RustAnswersTest` makes the same lines and reads the same file, so a line changed here is
// changed there too.

import { source } from '../../../tools/files.ts';

/** A stand-in for a credential, as the Rust tests assemble theirs. */
const CREDENTIAL = ['abcdef', '1234', '567890'].join('');

const LITERAL = /r#"(.*?)"#|r"(.*?)"|"((?:[^"\\]|\\.)*)"/gs;

/** Every text the Rust tests of withholding are written with, with what they put into them. */
function written(): string[] {
    const tests = source('crates/lunarlight-secret/src/withheld/tests.rs');
    return Array.from(tests.matchAll(LITERAL), ([, hashed, raw, plain]) => {
        const text = hashed ?? raw ?? unescaped(plain ?? '');
        return text.replaceAll('{secret}', CREDENTIAL).replaceAll('{REDACTED}', '[REDACTED]');
    });
}

const ESCAPES: Readonly<Record<string, string>> = { n: '\n', r: '\r', t: '\t', '0': '\0' };

/** The text a Rust string literal writes, with its escapes and its continued lines. */
function unescaped(literal: string): string {
    return literal.replace(
        /\\\n\s*|\\u\{([0-9a-fA-F]+)\}|\\x([0-9a-fA-F]{2})|\\(.)/gs,
        (_, wide?: string, byte?: string, one?: string) =>
            wide !== undefined || byte !== undefined
                ? String.fromCodePoint(parseInt(wide ?? byte ?? '', 16))
                : one === undefined
                  ? ''
                  : (ESCAPES[one] ?? one),
    );
}

const NAMES = [
    'api_key',
    'PASSWORD',
    'X-Api-Key',
    'Authorization',
    'set-cookie',
    'user',
    'sid',
    'INSIDE',
    'DATA_ROOT',
    'Unauthorized',
    'apiKey',
    'émile_token',
    'Été',
    '',
];
const SEPARATORS = [':', '=', ': ', ' = ', ':\u00a0', ':\u0085', ':\ufeff', '='.repeat(2)];
const VALUES = [
    CREDENTIAL,
    'two words',
    '',
    ' ',
    '[REDACTED]',
    '[RED',
    'http://ana:pw@host.example/x?k=v',
    'https://host.example/api/0123456789abcdef0123/x',
    'https://host.example/token/abc/def#f',
    'https://host.example:8443/a?',
    'v=1:2',
];
const AROUND = [
    ['', ''],
    ['  ', '\r'],
    ['the call said: ', ' was rejected'],
    ['Bearer ', '\nnext=line\r\n'],
];

/** Every line that is asked, in one order. */
export function inputs(): string[] {
    const made: string[] = [];
    for (const name of NAMES) {
        for (const separator of SEPARATORS) {
            for (const value of VALUES) {
                for (const [before = '', after = ''] of AROUND) {
                    made.push(`${before}${name}${separator}${value}${after}`);
                }
            }
        }
    }
    return [...written(), ...made];
}
