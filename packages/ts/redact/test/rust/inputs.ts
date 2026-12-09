// Inputs that the Rust crate answered, and that this package has to answer the same.
//
// Each is built from pieces that a rule starts at, stops at or looks past, so that between them they
// reach nearly every branch of both. They are made again from a seed rather than written down, and
// only a digest of each answer of the Rust crate is kept, in `expected.txt`. `expect.ts` makes
// that file again where the Rust crate changes.

import { joined as glued, lossy } from '@nightworksio/lunarlight-bytes';

import { type Options, type Report, Redactor } from '../../src/index.ts';
import { numbers } from '../numbers.ts';
import { joined } from '../texts.ts';

/** What a redactor is asked. */
export type Input =
    | {
          readonly rules: Rules;
          readonly text: string;
          /** The size of each piece the text arrives in, and the longest line of the stream. */
          readonly size: number;
          readonly longest: number;
      }
    | { readonly rules: Rules; readonly value: unknown };

export type Rules = 'standard' | 'settings' | 'odd';

/** The rules of each set, which `probe/src/main.rs` makes in Rust. */
export const RULES: Readonly<Record<Rules, Options>> = {
    standard: { known: [{ name: 'n', value: 'one\ntwo' }, { value: 'QUJD' }] },
    settings: { keys: { sets: ['credentials', 'settings'], named: ['pin'] } },
    odd: {
        marker: '[X]',
        keys: {},
        known: ['ab', 'bca', 'a\nb', 'X', ']a', 'b[', 'aaa'].map((value) => ({ value })),
        shapes: [
            { name: 'run', pattern: '#([a-c]+)' },
            { name: 'end', pattern: 'c$' },
            { name: 'pair', pattern: String.raw`b\[?b` },
            { name: 'lazy', pattern: '(?:x+?|y{2,3})z*?(a|ab)(c|bcd)?' },
        ],
    },
};

const PIECES = [
    ...['password', 'api_key', 'apiKey', 'dek', 'pwd', 'PWD', 'pass', 'DB_PASS', 'bypass', 'token'],
    ...['authorization', 'Authorization: ', 'Proxy-Authorization: ', 'Bearer ', 'Basic ', 'Token '],
    ...['Digest ', 'cookie: ', 'client_secret', 'max_tokens', 'filename', 'secret: |', 'key: >'],
    ...[
        '=',
        ':',
        ' = ',
        ': ',
        ':=',
        '=>',
        '"',
        "'",
        '\\"',
        '\\\\\\"',
        '\\',
        '\\n',
        '\\u0041',
        '%3D',
    ],
    ...['[', '{', ']', '}', '<', '>', '/>', '</password>', '<password>', '<token a="b">', '<!--'],
    ...['--password', '--password=', '--db-secret ', ' -u ', '-u', ' -p', '-pn0t', '--user ', '-U'],
    ...['curl', 'mysql', 'sshpass', 'mariadb-dump', ' or ', ' with ', 'none', ' -- ', ' --flag'],
    ...[' ', ' ', '  ', '\t', ',', ';', '&', '?', '?code=', 'code=', 'a=b', 'a', '1a', 'x1', 'é'],
    ...['[REDACTED]', '-----BEGIN PRIV<>ATE KEY-----', '-----END PRIV<>ATE KEY-----', '-----'],
    ...['-----BEGIN RSA PRIV<>ATE KEY-----', ' BLOCK-----', 'Version: 1', 'Proc-Type: 4,ENCRYPTED'],
    ...[
        'eyJ',
        'eyJhbGciOiJIUzI1NiJ9',
        '.',
        'AK<>IAABCDEFGHIJKLMNO2',
        'gh<>p_',
        'sk_te<>st_',
        '://',
    ],
    ...['@', 'db://u:p@h', 'machine ', 'login ', '|', '\n', '\n', '\r\n', '\n  ', '\n    ', '  '],
    ...['one\ntwo', 'QUJD', 'QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=', 'hunter2', 'n0tARe4lS3cr3tVal'],
    ...['ok', 'passed', '12', '12/12', '12 of 12', '0.5', '98%', '12ms', '/srv/app', '/a1b2c3d4'],
    ...['~/x', './x', 'C:\\Users', 'null', 'true', '${TOKEN}', '<your-token>', '***', '%s'],
    ...['ab', 'bca', 'b[', ']a', 'X', '[X]', '#', 'c', 'x', 'y', 'z', 'abc', 'xyz', 'dXNlcjpwYXNz'],
    'a'.repeat(130),
    'QUJD'.repeat(34),
];

/**
 * Texts that one branch or one bound of a rule answers, and that random pieces seldom put
 * together.
 */
const EDGES = [
    ...['pass:  ok', 'pass= \t12 of 12', 'PWD=ab:\\x', 'PWD=C:\\x', 'pwd: /a+b', 'PWD=/a=b'],
    ...['xPass=12', 'Pass=12', 'aPass=x1', 'DBPass=12', 'db_pass=12', 'tests_pass=1.2.', 'pass=.5'],
    ...['pass=12/', 'pass=/12', 'pass=12x', 'pass=1.2ms', 'pass=ms', 'pass= of 12', 'pass=12 of '],
    `password=$${'A'.repeat(127)} x`,
    `password=$${'A'.repeat(128)} x`,
    `password: ${'a'.repeat(128)}`,
    `password: ${'a'.repeat(129)}`,
    `token = ${'b'.repeat(128)} for`,
    `token = ${'b'.repeat(129)} for`,
    `cookie: ${'c'.repeat(127)}=1; d=2`,
    `cookie: ${'c'.repeat(128)}=1; d=2`,
    'cookie: =1; d=2',
    'Authorization: Digest username="a", realm="b" then',
    'Authorization: Digest username*=UTF-8\'\'a, response="d" then',
    'Authorization: AWS4-HMAC-SHA256 Credential=a/b, SignedHeaders=c, Signature=d then',
    'authorization=Digest abc',
    'authorization=AWS4-HMAC-SHA256 abc',
    'Authorization: Digest =a, b="c" then',
    'Authorization: Digest a=, b=c then',
    'Authorization: Digest a="b\\"c" d',
    'Authorization: Digest a*=b, c=d then',
    '"secret": |\n  value\n',
    "'secret': >\n  value\nnext: 1",
    'x "secret": |\n  value\n',
    '- secret: |\n  a\n\n  b\nnext: 1',
    '  secret: |\n    a\n  \n    b\n  c\n',
    'password = |\n  x\n',
    'password=|\n  x\n',
    '"password": you get one',
    'password = you get one',
    'password=you get one',
    'password: you get one',
    'password:you get one',
    'Password: you get one',
    'token = token::new();',
    'token = a;b',
    'token = f(x)',
    'token = $x',
    'password=a\\b c',
    'password=a\\',
    'password=a\\nb',
    '\\npassword=abc',
    '\\u0041password=abc',
    'x\\npassword=abc',
    '%26token=abc',
    '%2token=abc',
    'apassword=abc',
    'token=abc def',
    '{"token":"a\\"b"}',
    '{\\"token\\":\\"a\\\\\\"b\\"}',
    '"{\\"token\\":{\\"a\\":1}}"',
    '{"token":{"a":"]"},"b":1}',
    '{"token":[\'a]\',"b"],"c":1}',
    "{'token':['a\"',\"b\"],'c':1}",
    '{"token":{"a":"b\\\\"},"c":1}',
    '{"token":"",x}',
    'token="a',
    "token='a\\'b' c",
    '<password>a</password>',
    '<password>a</password >',
    '<password>a</password/>',
    '<password> </password>',
    '<password>\t\n</password>',
    '<password/>a</password>',
    '<password>a</token><password>b</password>',
    '<password>a<password>b</password>',
    '<password>a',
    '<password x<b>y</password>',
    '<password>a</password>b</password>',
    'curl -u a:b',
    'curl -ua:b',
    'curl -u a:',
    'curl -u :b',
    'curl --user=a:b c',
    'mysql -pabc',
    'mysql -p abc',
    'sshpass -p abc ssh',
    'tool -p abc',
    'tool -u admin:n0tARe4lS3cr3tVal2Xq',
    'tool --password abc --flag',
    'tool --password abc or --flag',
    'tool --password',
    'tool --password -x',
    'tool --password "a b" c',
    'tool -- password abc',
    'a-password abc --x',
    'tool --password=abc',
    `${'x '.repeat(30)}-----BEGIN RSA PRIV<>ATE KEY-----\nQUJD\n-----END RSA PRIV<>ATE KEY-----\nafter`,
    `${'x'.repeat(50)}-----BEGIN PRIV<>ATE KEY-----\nQUJD\nafter words\n`,
    '-----BEGIN PRIV<>ATE KEY-----\n   \nQUJD\n-----END PRIV<>ATE KEY-----',
    '-----BEGIN PRIV<>ATE KEY-----\n-----BEGIN PRIV<>ATE KEY-----\nQUJD\n-----END PRIV<>ATE KEY-----',
    '-----END PRIV<>ATE KEY----------BEGIN PRIV<>ATE KEY-----x\n',
    'a\r\n\r\nb password=x\r\n',
    '[REDACTED]password=x [REDACTED]',
    'password=[REDACTED]x',
    'one\ntwo one\ntwo',
    'xone\ntwox',
    '\n\npassword=x\n\n',
    'authorization = Digest abc then',
    'authorization = AWS4-HMAC-SHA256 abc then',
    'authorization = Token abc then',
    'authorization = Foo abc then',
    '"authorization": Foo abc then',
    '  "secret": |\n   value\nnext',
    "  'secret': |\n   value\nnext",
    'x secret: |\n      value\n',
    `PWD=/${'a'.repeat(127)}`,
    `PWD=/${'a'.repeat(128)}`,
    `cookie: ${'c'.repeat(129)}=1; d=2`,
    `${'x '.repeat(60)}-----BEGIN ENCRYPTED PRIV<>ATE KEY-----\nQUJD\n-----END ENCRYPTED PRIV<>ATE KEY-----\nb c`,
    `${'x '.repeat(60)}-----BEGIN PGP PRIV<>ATE KEY BLOCK-----\nQUJD\n-----END PGP PRIV<>ATE KEY BLOCK-----\nb c`,
    `${'x'.repeat(50)}-----BEGIN ABCDEFGHIJKLMNOP QRSTUVWXYZABCDEF PRIV<>ATE KEY-----\nQUJD\n-----END ABCDEFGHIJKLMNOP QRSTUVWXYZABCDEF PRIV<>ATE KEY-----\nafter`,
];

/** Texts for the rules of a caller's own, whose shapes may find more in what was redacted. */
const ODD_EDGES = ['keep\ncccccccccccc\nab ccccccccccc', 'ccccccccccccc\nkeep X\nccc'];

const VALUES: readonly unknown[] = [
    { pass: '  ok', PWD: 'C:\\x', pwd: 'ab:\\x', xPass: '12', Pass: 12, password: { toJSON: 1 } },
    { password: 'x', other: 'y' },
    { headers: { Authorization: ['Bearer abc'] }, count: 3 },
    { pass: 'ok', DB_PASS: '12', PWD: '/srv/app', pwd: 'n0tARe4lS3cr3tVal', tests_pass: 12 },
    { a: [{ token: null }, 'password=hunter2'], 'by hunter2': 1, QUJD: 'QUJD' },
    { pass: 0.5, PWD: ['/srv'], nested: { 'api-key': { deep: true } }, '[REDACTED]': 1 },
];

/** Every input, the same each time. */
export function inputs(): Input[] {
    const below = numbers(0x2c1b_3c6d);
    const made = (count: number) =>
        Array.from({ length: below(count) + 1 }, () => PIECES[below(PIECES.length)]).join('');
    const changed = (value: unknown): unknown => {
        if (typeof value === 'string') {
            return below(3) === 0 ? made(6) : value;
        }
        if (Array.isArray(value)) {
            return value.map(changed);
        }
        if (typeof value === 'object' && value !== null) {
            return Object.fromEntries(
                Object.entries(value).map(([name, held]) => [
                    below(4) === 0 ? made(2) : name,
                    changed(held),
                ]),
            );
        }
        return below(3) === 0 ? [1, 0.5, true, null, 'ok', '/srv'][below(6)] : value;
    };
    const sets: readonly Rules[] = ['standard', 'settings', 'odd'];
    const edges = [
        ...EDGES.map((edge) => [edge, ['standard', 'settings']] as const),
        ...ODD_EDGES.map((edge) => [edge, ['odd']] as const),
    ].flatMap(([edge, named]) =>
        [1, 3, 64].flatMap((size) =>
            named.map((rules): Input => ({
                rules,
                text: joined(edge),
                size,
                longest: size === 3 ? 40 : 64 * 1024,
            })),
        ),
    );
    return edges.concat(
        Array.from({ length: 4_000 }, (_, at): Input => {
            const rules = sets[at % 3] ?? 'standard';
            if (at % 10 === 0 && rules !== 'odd') {
                return { rules, value: changed(VALUES[below(VALUES.length)]) };
            }
            const text = joined(made(16));
            return { rules, text, size: below(12) + 1, longest: below(3) === 0 ? 40 : 64 * 1024 };
        }),
    );
}

/** What this package answers for `input`, as one text whose fields are in order. */
export function answered(redactors: Record<Rules, Redactor>, input: Input): string {
    const redactor = redactors[input.rules];
    const report: Report = new Map();
    if ('value' in input) {
        const value = redactor.value(input.value, report);
        return canonical({ value, report: Object.fromEntries(report) });
    }
    const text = redactor.text(input.text, report);
    const stream = redactor.stream({ longestLine: input.longest });
    const bytes = new TextEncoder().encode(input.text);
    const out: Uint8Array[] = [];
    for (let at = 0; at < bytes.length; at += input.size) {
        out.push(stream.push(bytes.subarray(at, at + input.size)));
    }
    out.push(stream.finish());
    const streamed = lossy(glued(out));
    return canonical({
        text,
        report: Object.fromEntries(report),
        stream: streamed,
        sreport: Object.fromEntries(stream.report),
    });
}

export function canonical(value: unknown): string {
    return JSON.stringify(value, (_, held: unknown) =>
        typeof held === 'object' && held !== null && !Array.isArray(held)
            ? Object.fromEntries(Object.entries(held).sort())
            : held,
    );
}

/** A short digest of `text`: FNV-1a of its UTF-16 units, which is enough to tell two apart. */
export function digest(text: string): string {
    let hash = 0x811c_9dc5;
    for (let at = 0; at < text.length; at++) {
        hash = Math.imul(hash ^ text.charCodeAt(at), 0x0100_0193);
    }
    return (hash >>> 0).toString(16).padStart(8, '0');
}
