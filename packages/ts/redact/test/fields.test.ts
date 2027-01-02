import { expect, test } from 'vitest';

import { fieldsIn } from '../src/fields.ts';
import { listed } from '../src/keys.ts';
import { MOST_LOOK } from '../src/scan.ts';
import { utf8 } from './texts.ts';

const keys = listed({
    named: [
        'password',
        'api_key',
        'token',
        'cookie',
        'authorization',
        'proxy_authorization',
        'dek',
        'pwd',
    ],
});

const whole = { starts: true, ends: true };

const found = (line: string) =>
    fieldsIn(utf8(line), keys, undefined, whole).found.map(({ value }) => line.slice(...value));

test('a value is found however it is written', () => {
    for (const [line, ...values] of [
        // Joined.
        ['password=hunter2', ['hunter2']],
        ['a=b&token=x%20y&password=z;w', ['x%20y', 'z']],
        ['https://h/p?token=abc#x "', ['abc#x']],
        [String.raw`\npassword=a\b\nnext`, [String.raw`a\b`]],
        ['%26token=abc', ['abc']],
        ['user[password]=abc', ['abc']],
        // Quoted.
        [String.raw`password: "a \" b", x`, [String.raw`a \" b`]],
        ["password = 'a b'", ['a b']],
        ['{"token":"a","password":"b', ['a', 'b']],
        [String.raw`{\"token\":\"a\\\"b\",\"x\":1}`, [String.raw`a\\\"b`]],
        [String.raw`{\\\"token\\\":\\\"a\\\",\\\"x\\\":1}`, ['a']],
        // Under a quoted key.
        ['{"token":12,"x":1}', ['12']],
        ['{"token":null,"password":"null"}', ['null']],
        ['{"token":nullx}', ['nullx']],
        ['{"token":["a",["b"]],"x":1}', ['["a",["b"]]']],
        ['{"token":{"a":{"b":1}},"x":1}', ['{"a":{"b":1}}']],
        ['[password] => hunter2', ['hunter2']],
        // Lists and objects, however deep, and cut short.
        ['{"token":{"a":[{"b":{"c":"}"}}]},"x":1}', ['{"a":[{"b":{"c":"}"}}]}']],
        [String.raw`{"token":["a\"]","b"],"x":1}`, [String.raw`["a\"]","b"]`]],
        [String.raw`{"token":["a\\"],"x":["b"]}`, [String.raw`["a\\"]`]],
        ['{"token":{"a":{"b":1},', ['{"a":{"b":1},']],
        [
            String.raw`"{\"token\":{\"a\":\"it's\\\"}\"},\"x\":1}"`,
            [String.raw`{\"a\":\"it's\\\"}\"}`],
        ],
        [String.raw`{"body":"{\"token\":{\"a\":[1","x":"y"}`, [String.raw`{\"a\":[1`]],
        // Only the quote of a quoted key says how many strings its JSON is in.
        [String.raw`\"token\" = ["a]", 1]`, ['["a]", 1]']],
        // A list that does not close ends where the string around it does.
        [String.raw`{"msg":"{\"token\":[1,2"}`, ['[1,2']],
        [String.raw`{"body":"{\"msg\":\"{\\\"token\\\":[1,2\"}"}`, ['[1,2']],
        [String.raw`{"body":"{\"token\":[\"a\", it's],\"x\":1}"}`, [String.raw`[\"a\", it's]`]],
        [
            String.raw`{"m":"{\"body\":\"{\\\"token\\\":[\\\"a\\\", 2\"}"}`,
            [String.raw`[\\\"a\\\", 2`],
        ],
        ["token={'a': ['b c']} x", ["{'a': ['b c']}"]],
        ['password: {a: b, c: d} x', ['{a: b, c: d}']],
        // A header, whatever its scheme.
        ['Authorization: Bearer abc then', ['Bearer abc']],
        ['authorization: Token abc then', ['Token abc']],
        ['Authorization: Whatever abc', ['Whatever abc']],
        ['Authorization: Whatever a1 then', ['Whatever a1']],
        ['Proxy-Authorization: My abc then', ['My abc']],
        ['Authorization: abc', ['abc']],
        [
            'Authorization: Digest username="a b", nonce=c, response="d" then',
            ['Digest username="a b", nonce=c, response="d"'],
        ],
        [
            'Authorization: Digest username="a", response="d e',
            ['Digest username="a", response="d e'],
        ],
        ['-H "Authorization: ApiKey abc=" -H "Accept: x"', ['ApiKey abc=']],
        ['[Authorization] => Token abc', ['Token abc']],
        ['AUTHORIZATION=Token abc', ['Token abc']],
        ['authorization = Token abc', ['Token abc']],
        ['?authorization=abc HTTP/1.1', ['abc']],
        ['authorization=ok user=12', ['ok']],
        ['password= abc==', ['abc==']],
        ['password = a=b', ['a=b']],
        // A key that is a word as well.
        ['dek=abc', ['abc']],
        ['{"dek":"abc"}', ['abc']],
        ['dek: "0a1b2c3d4e5f6a7b"', ['0a1b2c3d4e5f6a7b']],
        ['dek: 0a1b2c3d4e5f6a7b', ['0a1b2c3d4e5f6a7b']],
        // After a colon.
        ['password: hunter2', ['hunter2']],
        ['password: secret, user: me', ['secret']],
        ['password: hunter2 for me', ['hunter2']],
        ['password:secret for me', ['secret']],
        ['api_key: secret for me', ['secret']],
        ['apiKey: secret for me', ['secret']],
        ['cookie: a=b; c=d=; e', ['a=b; c=d=']],
        // An assignment.
        ['password = hunter2', ['hunter2']],
        ['token := abc', ['abc']],
        // Joined, outside a query, where a quote and `;` are part of a setting.
        [`password=p@ss;word"it's x`, [`p@ss;word"it's`]],
        ['password=a;b;token=c', ['a;b', 'c']],
        ['password=a; x', ['a']],
        ['password=a;', ['a']],
        ['{"m":"password=a;b","x":1}', ['a;b']],
        ["echo 'api_key=a b' x", ['a b']],
        // Under a key spelled as no word is, words up to the next setting.
        ['api_key=correct horse battery', ['correct horse battery']],
        ['api_key=a b token=c', ['a b', 'c']],
        ['api_key=a b&token=c', ['a b', 'c']],
        ['api_key=a b \t', ['a b']],
        [String.raw`api_key=a\b c`, [String.raw`a\b c`]],
        ['api_key=a b=', ['a b=']],
        ['?x=1&api_key=a b', ['a']],
        ['?api_key=a b', ['a']],
        ['api_key=a =b', ['a =b']],
        ['api_key=a b==', ['a b==']],
        ['api_key=a b= c', ['a b= c']],
        ['--api_key=a b', ['a']],
        // Behind an `=` written escaped.
        ['r=%2Fcb%3Ftoken%3Dabc%26x%3D1', ['abc']],
        [String.raw`\u0026token\u003Dabc\u0026x`, ['abc']],
        ['token%3da%3Db c', ['a%3Db']],
        ['token%3Da%2', ['a%2']],
        ['pwd%3Dabc', ['abc']],
        // After a flag named for a key, the word, and a login of a command that has one.
        ['tool --password abcdef', ['abcdef']],
        ['Use --password abc --host x', ['abc']],
        ['The --password a1b2c3 is set', ['a1b2c3']],
        ['tool --token,abc', ['abc']],
        ['tool --password = abc', ['abc']],
        ['wget --user me:hunter2 x', ['me:hunter2']],
        ['curl -u me:hunter2', ['me:hunter2']],
    ] as const) {
        expect(found(line), line).toEqual(values.flat());
    }
});

test('what is no value is left', () => {
    for (const line of [
        'token=',
        'tokens=512',
        'password= host=localhost',
        'token=&x=1',
        'password=""',
        'password: reset it here',
        'password: you get one',
        'let token = token::new();',
        'if token == other',
        'let token = tokens.next().unwrap();',
        'let token = other;',
        'token = f(x1)',
        'api_key = read the manual',
        'password = $other',
        'token=$TOKEN',
        'token=${TOKEN}',
        'token={token}',
        'token=<your-token>',
        'password=***',
        'password: |',
        'token=None',
        'Token: expired',
        'Authorization: the board has to approve',
        'Authorization: not required',
        'authorization = await header();',
        'Het dek: geverfd',
        'Het dek: 2x geverfd',
        'Het dek: onderhoudswerkzaamheden',
        'x=1',
        '{"token":true,"password":false,"api_key":null}',
        'token%3D',
        'token%3D x',
        'x%3Dabc',
        'token%3',
        String.raw`token\u003`,
        'Use --password later',
        'The --password option',
        'tool --password or --token',
        'tool --token id=a,b=c',
        'wget -U agent:x y',
        'rsync -u a:b c:d',
        'wget -Uagent:x y',
        'pwd%3D/srv/app',
    ]) {
        expect(found(line), line).toEqual([]);
    }
});

test('a number after a quoted key is written between its quote', () => {
    const pin = listed({ named: ['pin'] });
    const quotes = (line: string) =>
        fieldsIn(utf8(line), pin, undefined, whole).found.map(({ quote }) =>
            quote ? line.slice(...quote) : null,
        );
    for (const [line, quote] of [
        ['{"pin":1}', '"'],
        ['{"pin":["a]",{"b":1}],"x":1}', '"'],
        ['{"pin":{"a":"}"}}', '"'],
        ['{"pin":[[1]', null],
        [String.raw`{"body":"{\"pin\":[1"}`, null],
        [String.raw`{\"pin\": -0.5E-2}`, String.raw`\"`],
        [String.raw`{\\\"pin\\\":1e3}`, String.raw`\\\"`],
        [`{"'pin'":1234}`, '"'],
        [`{'"pin"':1234}`, "'"],
        [`{"'pin'":[1,2]}`, '"'],
        [String.raw`{"pin\\":1}`, '"'],
        [String.raw`{\"pin\\\\\":1}`, String.raw`\"`],
        [String.raw`{\"'pin'\":[1,2]}`, String.raw`\"`],
        ["['pin'] => 7", "'"],
        ['[pin] => 7', null],
        ['{"pin":"7"}', null],
        ['{"pin":07}', null],
        ['{"pin":1.}', null],
        ['{"pin":-}', null],
        ['pin: 7', null],
        ['pin=7', null],
        ['"pin" = 7', null],
    ] as const) {
        expect(quotes(line), line).toEqual([quote]);
    }
});

test('the header of a block opens the value below its key', () => {
    const opened = (line: string, ends = true) => {
        const { openers } = fieldsIn(utf8(line), keys, undefined, { starts: true, ends });
        return openers.find(({ header }) => header)?.indent;
    };
    const long = 'a'.repeat(MOST_LOOK * 2);
    for (const header of [
        ...['|', '>', '|-', '>+', '|2', '|2-', '>-9', '!!str |', '! |', '!a >-', '&a |'],
        ...['&a !!str >-', '!!str &a\t|', '!<tag:yaml.org,2002:str> |', `!${long} &${long} |`],
    ]) {
        expect(opened(`token: ${header}`), header).toBe(0);
        // One that a marker follows is none, but where a comment does first.
        expect(opened(`token: ${header}`, false), header).toBeUndefined();
        const commented = `  token: ${header}${' '.repeat(MOST_LOOK * 2)}# a |`;
        expect(opened(commented), header).toBe(2);
        expect(opened(commented, false), header).toBe(2);
    }
    for (const [line, indent] of [
        ['token:|', 0],
        ['token : |', 0],
        ['"token": |', 0],
        ["'token' : |", 0],
        ['- token: |', 2],
        ['- - "token": |', 4],
        ['? token: |', 2],
        [': token: |', 2],
    ] as const) {
        expect(opened(line), line).toBe(indent);
    }
    for (const line of [
        ...['token: |x', 'token: |#note', 'token: | note', 'token: |123', 'token: a | b'],
        ...['token: ||', 'token: !a', 'token: & |', 'token: !a!b&c|', 'token: !a !b |'],
        ...['token: &a &b |', 'token = |', 'token=|', 'a token: |', '{token: |', '? token', ': |'],
    ]) {
        expect(opened(line), line).toBeUndefined();
    }
});

test('a header is at the margin or none', () => {
    const { found, openers } = fieldsIn(utf8('token: |'), keys, undefined, {
        starts: false,
        ends: true,
    });
    expect(found).toEqual([]);
    expect(openers.map(({ indent }) => indent)).toEqual([undefined]);
});
