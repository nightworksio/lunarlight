import { expect, test } from 'vitest';

import { fieldsIn } from '../src/fields.ts';
import { listed } from '../src/keys.ts';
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
    ],
});

const found = (line: string) =>
    fieldsIn(utf8(line), keys).found.map(({ value }) => line.slice(...value));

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
    ]) {
        expect(found(line), line).toEqual([]);
    }
});

test('a number after a quoted key is written between its quote', () => {
    const pin = listed({ named: ['pin'] });
    const quotes = (line: string) =>
        fieldsIn(utf8(line), pin).found.map(({ quote }) => (quote ? line.slice(...quote) : null));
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
