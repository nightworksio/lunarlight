import { expect, test } from 'vitest';

import { Redactor } from '../src/index.ts';

/** The secret of each text, which no rule knows by itself. */
const SECRET = 'zqxjkv';

/** What hands the word after it over as a secret. */
const HANDED = [
    ...['mysql -p', 'sshpass -p ', 'curl -u n:', 'curl -un:', 'tool --password ', 'tool --token '],
    ...[
        'tool --password-stdin <<<',
        'tool --password-stdin <<< ',
        'token=<<<',
        'PASSWORD=$(cat <<<',
    ],
];

/** What a word begins with that is no plain one, whatever follows. */
const BEGUN = [
    '"a",b',
    '"a"]b',
    "'a'}b",
    '"a",$(',
    'a"',
    "a'",
    'a\\',
    '$(',
    '$(echo ',
    '`',
    '$X"',
    '${X"',
    '"\\',
    "'\\",
    'b"',
    "$'",
    '""a',
    '"$(',
];

/** What a command line is made of. */
const PIECES = [
    ...[
        '"',
        "'",
        '\\',
        '$(',
        ')',
        '`',
        ' ',
        '  ',
        '\t',
        'a',
        'b1',
        '$X',
        '<<<',
        '|',
        ';',
        ':',
        '=',
    ],
    // What ends a word somewhere, or begins or ends a name, a list or a sentence.
    ...[
        ',',
        ']',
        '}',
        '[',
        '{',
        '(',
        '&',
        '<',
        '>',
        '#',
        '!',
        '-',
        '--',
        '.',
        '/',
        '?',
        '%',
        '@',
        '_',
        'n',
    ],
    // What may be an anchor, a tag or a key, and a note behind a word that may be one.
    ...['&a:', '!x=', '&a=', ': # '],
];

/** Numbers from 0 up to a bound, drawn from `seed`, the same each time. */
function drawn(seed: number): (bound: number) => number {
    let state = seed;
    return (bound) => {
        state = (Math.imul(state, 1_103_515_245) + 12_345) >>> 0;
        return (state >>> 8) % bound;
    };
}

test('a secret in what is handed over never shows, however a shell reads it', () => {
    const redactor = new Redactor();
    const draw = drawn(7);
    const one = (of: readonly string[]) => of[draw(of.length)] ?? '';
    const some = () => Array.from({ length: draw(6) }, () => one(PIECES)).join('');
    for (let count = 0; count < 4000; count++) {
        const before = `${one(HANDED)}${one(BEGUN)}${some()}`;
        // A line that ends in one backslash goes on.
        const next = draw(3) === 0 ? `${before.replace(/\\+$/, '')}\\\n${some()}` : before;
        const text = `${next}${SECRET}${some()}\nafter`;
        const shown = redactor.text(text);
        expect(shown.includes(SECRET), `${text}\n${shown}`).toBe(false);
        expect(redactor.text(shown), text).toBe(shown);
    }
});

test('a plain word is told apart from what stands after it', () => {
    const redactor = new Redactor();
    for (const handed of HANDED.filter((one) => !one.includes('$('))) {
        for (const word of handed.endsWith(':')
            ? [SECRET]
            : [SECRET, `"${SECRET} x"`, `'${SECRET} x'`]) {
            const shown = redactor.text(`${handed}${word} after`);
            expect(shown, handed).not.toContain(SECRET);
            expect(shown, handed).toMatch(/ after$/);
        }
    }
});

test('each secret of a line goes that goes on a line of its own', () => {
    const redactor = new Redactor();
    const draw = drawn(11);
    const one = (of: readonly string[]) => of[draw(of.length)] ?? '';
    const words = [
        '@',
        '"@"',
        "'@'",
        '"@ b"',
        "'a @'",
        '"a"@',
        'a@',
        '"@",b',
        '$(echo @)',
        'a\\ @',
        '-@',
        '"-@"',
    ];
    const listed = [
        '["--password", "@"]',
        '["--password","-@"]',
        '["mysql", "-p@"]',
        '--password "" --x @',
    ];
    for (let count = 0; count < 6000; count++) {
        const parts = Array.from({ length: 2 + draw(2) }, (_, at) => {
            const part = draw(5) === 0 ? one(listed) : `${one(HANDED)}${one(words)}`;
            return [part.replace('@', `${SECRET}${at}`), `${SECRET}${at}`] as const;
        });
        const line = parts
            .map(([part]) => part)
            .join(one([' ', ';', '&&', '|', '&', ' ; ', ' && ', ' | ', ', ']));
        const shown = redactor.text(line);
        for (const [part, secret] of parts) {
            const isLeft = redactor.text(part).includes(secret);
            expect(isLeft || !shown.includes(secret), `${line}\n${shown}`).toBe(true);
        }
    }
});

test('a plain word is no proof for the one after it', () => {
    const redactor = new Redactor();
    const words = ['@', '"@"', '"@ b"', '@" b"', '"@"b', '-@', '$(echo @)', "'@'", '@\\ b', '`@`'];
    for (const one of words) {
        for (const two of words) {
            for (const three of words) {
                const line = ['password=<<<', ';token=<<<', ';secret=<<<']
                    .map(
                        (handed, at) =>
                            handed + ([one, two, three][at] ?? '').replace('@', `${SECRET}${at}`),
                    )
                    .join('');
                expect(redactor.text(line), line).not.toContain(SECRET);
            }
        }
    }
});

test('a secret is read as one whatever the command that is glued to it is called', () => {
    const redactor = new Redactor();
    const handed = [
        'mysql -p@',
        'mysql -p-@',
        'curl -un:@',
        'curl -u n:@',
        'tool --password @',
        'mysql -p"@"',
    ];
    const next = [
        'sshpass -p "#"',
        'dbpassword=#',
        'gh-token --token #',
        'mysql -p#',
        'passwd',
        'ls',
    ];
    for (const first of handed) {
        for (const second of next) {
            for (const sign of [';', '|', '||', '&', '&&', ' ; ']) {
                const line = `${first}${sign}${second}`
                    .replace('@', `${SECRET}0`)
                    .replace('#', `${SECRET}1`);
                expect(redactor.text(line), line).not.toContain(SECRET);
            }
        }
    }
});

test('a flag is read behind what looks like an anchor, and glued to a list', () => {
    const redactor = new Redactor();
    for (const line of [
        ...['"password": &curl -u n:@', '"password": !tool --token @', '"password": &sshpass -p @'],
        ...[
            '"password": &tool --token @',
            '"password": !!str --token @',
            '"password": &curl -un:@',
        ],
        ...['password: [token=]--password @ --host -', 'password: [token=]mysql -p@'],
        ...[
            'password: [token=]--password @x=--password -',
            '"password": [1]--token @',
            '"a": {"b": 1}--token @',
        ],
    ]) {
        expect(redactor.text(line.replace('@', SECRET)), line).not.toContain(SECRET);
    }
    // And one that no flag is behind is an anchor.
    expect(redactor.text('password: &base -s3cret')).toBe('password: &base [REDACTED]');
});

/** What stands between a key and its value, and may be an anchor, a tag, a value or a key. */
const SIGNED = [
    '&a: ',
    '!x= ',
    '&a= ',
    '&a:',
    '!x=',
    '!a &b: ',
    '&token: ',
    '!token= ',
    '&password: ',
];

test('a word that begins as an anchor and ends as a key hides what is after it, and goes', () => {
    const redactor = new Redactor();
    for (const key of ['password: ', '"password": ', 'api_key: ', '- token: ', 'DB_PASSWORD: ']) {
        for (const signed of SIGNED) {
            for (const end of ['', ' # note', ': # note', '= # note']) {
                const line = `${key}${signed}${SECRET}${end}`;
                expect(redactor.text(line), line).not.toContain(SECRET);
            }
        }
        for (const end of [': ', '= ']) {
            for (const begin of ['', '&', '!']) {
                const line = `${key}${begin}${SECRET}0${end}`;
                expect(redactor.text(`${line}# ${SECRET}1`), line).not.toContain(SECRET);
            }
            const after = `${key}&${SECRET}0${end}${SECRET}1`;
            expect(redactor.text(after), after).not.toContain(SECRET);
        }
        // Each of them may be the value of the one before.
        const again = `${key}&token: --password ${SECRET}`;
        expect(redactor.text(again), again).not.toContain(SECRET);
    }
    expect(redactor.text('password: &base: |')).toBe('password: &[REDACTED] |');
});

test('a key within what is hidden hides the value after it', () => {
    const redactor = new Redactor();
    for (const line of [
        ...['--token <<EOTpassword: @', '--token <<EOTpassword= @', '--token <<EOT}token= @'],
        ...[
            'password = <<EOT"token": @',
            'token=<<<!password = @',
            'Authorization: &&Authorization: #@',
        ],
        ...[
            'password=`a`)@',
            '"password": `a`&@',
            '--token password = @:|token=[',
            "token=<<<token={ '@",
        ],
        ...[
            'password= ```@',
            'password = `a password: `;@',
            'password = Xyztoken=`@',
            'password: &token: @',
        ],
    ]) {
        expect(redactor.text(line.replace('@', SECRET)), line).not.toContain(SECRET);
    }
    // What begins a value and has nothing of it left gives the setting before it none.
    expect(redactor.text('password= Hunter=`[REDACTED]')).not.toContain('Hunter');
});

test('a secret may begin with a dash', () => {
    const redactor = new Redactor();
    for (const [text, expected] of [
        ['mysql -p-s3cret x', 'mysql -p[REDACTED] x'],
        ['["--password", "-s3cret"], x', '["--password", "[REDACTED]"], x'],
        ['["--password", "--host", "x"]', '["--password", "--host", "x"]'],
        ['["--password", "-u", "x"]', '["--password", "-u", "x"]'],
        ['mysql -p -h x', 'mysql -p -h x'],
    ] as const) {
        expect(redactor.text(text), text).toBe(expected);
    }
});
