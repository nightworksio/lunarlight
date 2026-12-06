import { base64, textOf, utf8 } from '@nightworksio/lunarlight-bytes';

import { expect, test } from 'vitest';

import { Cassette, Held, Ids, type Recording, Refused, Scrub } from '../src/index.ts';
import { formEncoded } from '../src/bytes.ts';
import { type Rewrite, rewritten } from '../src/json.ts';
import { Gate } from '../src/leak.ts';
import { answered, answeredWith, asked, askedWith, exchange, exposed, headers } from './make.ts';

const URL = 'https://api.example/';

/** Writes `secret` as `"SE"`, 17 as 18 and 99 as `?`, takes a token and announces a password. */
const SHOUTING: Rewrite = {
    text: (text) => text.replaceAll('secret', '"SE"').replaceAll('17', '18').replaceAll('99', '?'),
    takes: (name, raw) => name === 'token' && raw.trim() !== '0',
    announces: (name) => name === 'password',
};

test('what is not changed is copied', () => {
    const text = '{ "a" : 10.50,\t"a":[ 1 , "\\u00eb,\\"]" ,{ }, [ ]],\r\n"b":1e2,"c":null}\n';
    expect(rewritten(text, SHOUTING)).toBe(text);
    for (const wrong of ['', '1', '"a"', '[1', '{"a":"\\ud800"}', ' x']) {
        expect(rewritten(wrong, SHOUTING), wrong).toBeUndefined();
    }
    expect(rewritten(' \n[1]', SHOUTING)).toBe(' \n[1]');
    expect(rewritten('{}', SHOUTING)).toBe('{}');
    expect(rewritten('[]', SHOUTING)).toBe('[]');
});

test('what is changed stays JSON', () => {
    const cases: [string, string][] = [
        ['["a \\u0073ecret" ]', '["a \\"SE\\"" ]'],
        ['{ "secret" : 170}', '{ "\\"SE\\"" : 180}'],
        ['[ 99]', '[ "?"]'],
        ['[17.5,-17]', '[17.5,-17]'],
        ['{"token" : {"a":[1,"}"]} ,"b":1}', '{"token" : "[REDACTED]" ,"b":1}'],
        ['{"token":0,"b":{"token":1}}', '{"token":0,"b":{"token":"[REDACTED]"}}'],
        ['{"token":"[REDACTED:A]"}', '{"token":"[REDACTED:A]"}'],
        ['[true, null, "17"]', '[true, null, "18"]'],
        ['["\\n17"]', '["\\n18"]'],
    ];
    for (const [text, changed] of cases) {
        expect(rewritten(text, SHOUTING), text).toBe(changed);
    }
    const numbered: Rewrite = { ...SHOUTING, text: (text) => (text === '5' ? ' 6e2 ' : text) };
    expect(rewritten('[5, "5"]', numbered)).toBe('[ 6e2 , " 6e2 "]');
    const infinite: Rewrite = { ...SHOUTING, text: (text) => (text === '5' ? '1e400' : text) };
    expect(rewritten('[5]', infinite)).toBe('["1e400"]');
    const empty: string[] = [];
    rewritten('[]', { ...SHOUTING, text: (text) => (empty.push(text), text) });
    expect(empty).toEqual(['']);
});

test('a value is taken for the name beside it', () => {
    const cases: [string, string][] = [
        [
            '[{"name":"Password","value":"a"},{"value":["a"],"Key":"password"}]',
            '[{"name":"Password","value":"a"},{"value":"[REDACTED]","Key":"password"}]',
        ],
        [
            '{"header":"password","Values":[1],"other":"a"}',
            '{"header":"password","Values":"[REDACTED]","other":"a"}',
        ],
        ['{"other":"password","value":"a"}', '{"other":"password","value":"a"}'],
        ['{"name":1,"value":"a"}', '{"name":1,"value":"a"}'],
        ['[["Authorization", "a"]]', '[["Authorization", "[REDACTED]"]]'],
        ['[["Authorization", " [REDACTED] "]]', '[["Authorization", "[REDACTED]"]]'],
        ['[["Authorization", "[REDACTED:K]"]]', '[["Authorization", "[REDACTED:K]"]]'],
        ['["accept","a"]', '["accept","a"]'],
        ['["cookie","a","b"]', '["cookie","a","b"]'],
        ['["cookie",1]', '["cookie",1]'],
        ['[1,"a"]', '[1,"a"]'],
    ];
    for (const [text, changed] of cases) {
        expect(rewritten(text, SHOUTING), text).toBe(changed);
    }
});

/** Assembled, and with every sign that some way of writing escapes. */
const SECRET = ['hunt/er+2&', '"é <\'\\\n=x'].join('');

function gate(): Gate {
    return new Gate([SECRET, 'long'.repeat(9)]);
}

function finds(text: string): boolean {
    return gate().finds(utf8(`<${text}>`));
}

/** `text` as JSON writes it. */
const escaped = (text: string): string => JSON.stringify(text);

/** `text` in Base64 for a URL, unpadded. */
const urlSafe = (text: string): string =>
    base64(utf8(text), false).replaceAll('+', '-').replaceAll('/', '_');

test('a secret is found however it is written', () => {
    const hex = Array.from(utf8(SECRET), (byte) => byte.toString(16).padStart(2, '0')).join('');
    const form = formEncoded(SECRET);
    const lines = base64(utf8(`a longer text with ${SECRET} in it`));
    const xml = 'hunt&#x2F;er&#43;2&amp;&quot;é &lt;&apos;\\\n=x';
    for (const text of [
        SECRET,
        escaped(SECRET),
        escaped(SECRET).replace('/', '\\/').replace('é', '\\u00E9'),
        form,
        form.replaceAll('+', '%20').replace('%2B', '+'),
        escaped(base64(utf8(escaped(SECRET)))),
        xml,
        xml.replace('&#x2F;', '&#X2f;').replace('=x', '=x&gt;'),
        xml.replace('&#43;', '&#+43;'),
        `/path/${urlSafe(SECRET)}`,
        `/pat/${urlSafe(SECRET)}`,
        `/pa/${urlSafe(SECRET)}`,
        `/p/${urlSafe(SECRET)}`,
        `${lines.slice(0, 30)}\r\n${lines.slice(30)}`,
        `${urlSafe(`${SECRET}.`)}a`,
        hex,
        `a${hex.toUpperCase()}`,
        escaped(SECRET).replace('\\n', '\\u000a'),
        escaped(SECRET).replace('<', '\\u003c').replace('\\n', '\\n'),
    ]) {
        expect(finds(text), text).toBe(true);
    }
    for (const text of [
        '',
        'hunter2',
        '\\',
        '\\u12',
        '\\ud800',
        '%',
        '%zz',
        '&',
        '&#;',
        '&no;',
        '&#x110000;',
        '&#xd800;',
        '&#-5;',
        '&#x;',
        '&amp',
    ]) {
        expect(gate().finds(utf8(text)), text).toBe(false);
    }
    expect(new Gate([]).finds(utf8('text'))).toBe(false);
    expect(new Gate(['abc']).finds(utf8('xabcx'))).toBe(true);
});

test('a secret of whitespace and controls is read as JSON writes it', () => {
    expect(new Gate(['a\tb\rc']).finds(utf8('a\\tb\\rc'))).toBe(true);
    expect(new Gate(['a\tb\rc']).finds(utf8('a\\u0009b\\rc'))).toBe(true);
    expect(new Gate(['a"b/c']).finds(utf8('a\\"b\\/c'))).toBe(true);
    expect(new Gate(['abc']).finds(utf8('a\\bc'))).toBe(true);
    expect(new Gate(['a&b']).finds(utf8('a&#38;b'))).toBe(true);
    expect(new Gate(['a&b']).finds(utf8('a&#x;b'))).toBe(false);
    expect(new Gate(['a b']).finds(utf8('a+b'))).toBe(true);
    expect(new Gate(['a\u0000b']).finds(utf8('a&#x;b'))).toBe(true);
    expect(new Gate(['abcd']).finds(utf8('6162636'))).toBe(false);
    expect(new Gate(['abcd']).finds(utf8('x61626364'))).toBe(true);
    expect(new Gate(['abcd']).finds(utf8('YWJjZA'))).toBe(true);
    expect(new Gate(['abcd']).finds(utf8('xYWJjZA'))).toBe(true);
    expect(new Gate(['abcd']).finds(utf8('YW Jj ZA'))).toBe(false);
    expect(new Gate(['abcdefgh']).finds(utf8('YWJj'))).toBe(false);
    expect(new Gate(['é']).finds(Uint8Array.of(0xc3, 0xa9))).toBe(true);
    expect(new Gate(['é']).finds(utf8('%C3%A9'))).toBe(true);
});

test('each place is named and nothing is quoted', () => {
    const request = askedWith(
        asked(
            `${URL}?a=${'long'.repeat(9)}`,
            headers('Authorization: Bearer token', 'Accept: */*'),
        ),
        { body: { omitted: 'secret' as const } },
    );
    const response = answeredWith(answered(200, '[{"name":"Cookie","value":"a"}]'), {
        headers: headers(`X-Echo: ${escaped(SECRET)}`),
    });
    const quiet = exchange(asked(URL), answered(200, '[1]'));
    const recording: Recording = { exchanges: [quiet, exchange(request, response)] };
    expect(gate().check(recording)).toEqual([
        'exchange 1, in the URL',
        'exchange 1, in a header of the request: Authorization',
        'exchange 1, in a header of the response: X-Echo',
        'exchange 1, in the body of the response',
    ]);
    expect(gate().check({ exchanges: [quiet, { request: asked(URL), answer: 'broken' }] })).toEqual(
        [],
    );
    expect(
        gate().check({ exchanges: [quiet, exchange(asked(URL), answered(200, SECRET))] }),
    ).toEqual(['exchange 1, in the body of the response']);
    const sent = askedWith(asked(URL), { body: new Held(utf8(SECRET)) });
    expect(gate().check({ exchanges: [{ request: sent, answer: 'broken' }] })).toEqual([
        'exchange 0, in the body of the request',
    ]);
    expect(
        gate().check({
            exchanges: [exchange(asked(URL, headers('Cookie: [REDACTED]')), answered(200, ''))],
        }),
    ).toEqual([]);
    expect(
        gate().check({
            exchanges: [
                exchange(
                    asked(URL),
                    answeredWith(answered(200, ''), { body: new Held(Uint8Array.of(0xff)) }),
                ),
            ],
        }),
    ).toEqual([]);
});

/** The text of the only response of what `scrub` makes of one with `body`, as it is flagged. */
function scrubbed(scrub: Scrub, body: string): string {
    const made = scrub.scrubbed(new Cassette([exchange(asked(URL), answered(200, body))]));
    const answer = made.exchanges[0]?.answer;
    if (typeof answer !== 'object' || !('bytes' in answer.body)) {
        throw new Error('no body');
    }
    const text = textOf(answer.body.bytes) ?? '';
    expect(answer.body.scrubbed).toBe(text !== body);
    return text;
}

/** The refusal of what `scrub` makes of a response of `body`. */
function refused(scrub: Scrub, body: string): Refused {
    try {
        scrubbed(scrub, body);
    } catch (error) {
        return error as Refused;
    }
    throw new Error('scrubbed');
}

const knowing = (secret: string): Scrub => new Scrub().knowing([' ', secret]);

test('JSON stays JSON and every other byte stays', () => {
    const scrub = knowing('hunter2');
    const cases: [string, string][] = [
        [
            '{ "token":12, "a" : "x hunter2", "pass":"ok", "list":[1.50]}',
            '{ "token":"[REDACTED]", "a" : "x [REDACTED]", "pass":"ok", "list":[1.50]}',
        ],
        [
            '{"secret":{"a":"b"},"body":"{\\"token\\":1}","c":[{"token":[1]}]}',
            '{"secret":"[REDACTED]","body":"{\\"token\\":\\"[REDACTED]\\"}","c":[{"token":"[REDACTED]"}]}',
        ],
        [
            'data: {"token":1,"a":2}\n\ndata: {"a":hunter2\n',
            'data: {"token":"[REDACTED]","a":2}\n\ndata: {"a":[REDACTED]\n',
        ],
        [
            '[{"name":"Authorization","value":"abc"},{"key":"db_password","value":1}]',
            '[{"name":"Authorization","value":"[REDACTED]"},{"key":"db_password","value":"[REDACTED]"}]',
        ],
        ['[{"name":"colour","value":"red"}]', '[{"name":"colour","value":"red"}]'],
        ['a=1&token=abc&b=2', 'a=1&token=[REDACTED]&b=2'],
        ['{"a":"x","b":"x"}', '{"a":"x","b":"x"}'],
        ['{"token":null}', '{"token":"[REDACTED]"}'],
        ['', ''],
    ];
    for (const [body, expected] of cases) {
        expect(scrubbed(scrub, body), body).toBe(expected);
    }
});

test('a secret is taken out in the ways it is usually written', () => {
    const body = 'hunt er/2 hunt%20er%2F2 hunt+er%2F2 aHVudCBlci8y';
    expect(scrubbed(knowing('hunt er/2'), body)).toBe(
        '[REDACTED] [REDACTED] [REDACTED] [REDACTED]',
    );
});

test('a secret written otherwise is refused', () => {
    const refusal = refused(knowing('hunt/er2'), 'hunt&#47;er2');
    expect(refusal.message).toBe(
        'the cassette would hold a credential:\n- exchange 0, in the body of the response',
    );
    expect([refusal.name, refusal.kind, refusal.places]).toEqual([
        'Refused',
        'leak',
        ['exchange 0, in the body of the response'],
    ]);
});

test('a secret is looked for before ids are renumbered, and after names are replaced', () => {
    const scrub = knowing('12345678/1234').renumbering(new Ids(8, 8, 10_000_001));
    expect(refused(scrub, '12345678&#47;1234').kind).toBe('leak');
    const written = new Scrub().knowing(['hunter2']).replacing('colour', 'hunter2');
    expect(refused(written, 'colour').kind).toBe('leak');
});

test('names and ids are replaced outside the markers', () => {
    const scrub = knowing('hunter2')
        .replacing('RED', 'BLUE')
        .replacing('7777', '8888')
        .renumbering(new Ids(4, 4, 1001));
    expect(scrubbed(scrub, '{"a":"RED hunter2","id":5555,"to":[7777,"5555"],"token":"a"}')).toBe(
        '{"a":"BLUE [REDACTED]","id":1001,"to":[8888,"1001"],"token":"[REDACTED]"}',
    );
    const request = askedWith(
        asked(`${URL}5555?token=abc`, headers('X-Id: 5555', 'Cookie: a=5555')),
        { body: new Held(utf8('6666')) },
    );
    const made = scrub.scrubbed(new Cassette([{ request, answer: 'broken' }], new Date(0)));
    const [first] = made.exchanges;
    expect(first?.request.url).toBe(`${URL}1001?token=[REDACTED]`);
    expect(first?.request.headers).toEqual(headers('X-Id: 1001', 'Cookie: a=[REDACTED]'));
    expect(exposed(first?.request.body)).toEqual({ bytes: utf8('1002'), scrubbed: true });
    expect(first?.answer).toBe('broken');
    expect(made.recordedAt).toEqual(new Date(0));
    expect(scrubbed(new Scrub().replacing('a', 'b'), 'a [REDACTED:a] a')).toBe('b [REDACTED:a] b');
});

test('the headers that say something of the answer are kept', () => {
    const request = asked(
        URL,
        headers(
            'Accept: */*',
            'Content-Length: 3',
            'Transfer-Encoding: chunked',
            'X-My-Token: abc',
            'X-Named-Token: [REDACTED:KEY]',
            'X-Password: a [REDACTED:KEY]',
            'X-Link: https://a.example/[REDACTED:KEY]/b',
        ),
    );
    const response = answered(
        200,
        'abc',
        headers(
            'content-type: text/plain',
            'Content-Encoding: identity',
            'Content-Length: 3',
            'Server: one',
            'X-Page: 2',
            'Set-Cookie: a=abc; Path=/',
        ),
    );
    const scrub = new Scrub().keeping('x-page').keeping('content-length');
    const [made] = scrub.scrubbed(new Cassette([exchange(request, response)])).exchanges;
    expect(made?.request.headers).toEqual(
        headers(
            'Accept: */*',
            'X-My-Token: [REDACTED]',
            'X-Named-Token: [REDACTED:KEY]',
            'X-Password: [REDACTED]',
            'X-Link: https://a.example/[REDACTED:KEY]/b',
        ),
    );
    expect(typeof made?.answer === 'object' && made.answer.headers).toEqual(
        headers('content-type: text/plain', 'X-Page: 2', 'Set-Cookie: a=[REDACTED]; Path=/'),
    );
});

test('a credential of a header is removed where it is repeated', () => {
    const request = asked(URL, headers('Cookie: a=0123456789abcdef'));
    const made = new Scrub().scrubbed(
        new Cassette([exchange(request, answered(200, 'you are 0123456789abcdef'))]),
    );
    const answer = made.exchanges[0]?.answer;
    expect(exposed(typeof answer === 'object' && answer.body)).toEqual({
        bytes: utf8('you are [REDACTED]'),
        scrubbed: true,
    });
    const echoed = new Scrub().scrubbed(
        new Cassette([
            exchange(
                asked(URL),
                answered(200, 'x 0123456789abcdef', headers('Set-Cookie: a=0123456789abcdef')),
            ),
        ]),
    );
    const back = echoed.exchanges[0]?.answer;
    expect(
        typeof back === 'object' &&
            textOf(('bytes' in back.body && back.body.bytes) || new Uint8Array()),
    ).toBe('x [REDACTED]');
});

test('a body that cannot be scrubbed is left out', () => {
    const scrub = knowing('hunter2').atMost(10);
    const made = (encoding: string, body: Uint8Array) => {
        const response = answeredWith(answered(200, '', headers(`Content-Encoding: ${encoding}`)), {
            body: new Held(body),
        });
        const answer = scrub.scrubbed(new Cassette([exchange(asked(URL), response)])).exchanges[0]
            ?.answer;
        return typeof answer === 'object' ? answer.body : undefined;
    };
    const cases: [string, Uint8Array, object][] = [
        ['identity', utf8('0123456789'), new Held(utf8('0123456789'))],
        ['identity', utf8('0123456789a'), { omitted: 'too_long' }],
        ['identity', Uint8Array.of(0xff, ...utf8('hunter2')), { omitted: 'secret' }],
        [
            'identity',
            Uint8Array.of(0xff, ...utf8('hunter')),
            new Held(Uint8Array.of(0xff, ...utf8('hunter'))),
        ],
        ['gzip', utf8('a'), { omitted: 'secret' }],
        ['gzip', new Uint8Array(), new Held(new Uint8Array())],
    ];
    for (const [encoding, body, kept] of cases) {
        expect(exposed(made(encoding, body)), `${encoding} ${String(body)}`).toEqual(exposed(kept));
    }
    const leftOut = askedWith(asked(URL), { body: { omitted: 'too_long' as const } });
    const recorded = new Cassette([exchange(leftOut, answered(200, ''))]);
    expect(exposed(scrub.scrubbed(recorded))).toEqual(exposed(recorded));
});

test("the rules are the caller's", () => {
    const scrub = new Scrub().redacting({ keys: { named: ['colour'] }, marker: '***' });
    expect(scrubbed(scrub, '{"colour":"red","token":"a"}')).toBe(
        '{"colour":"[REDACTED]","token":"a"}',
    );
    const wrong = new Scrub().redacting({ shapes: [{ name: 'broken', pattern: '(' }] });
    const refusal = refused(wrong, 'a');
    expect([refusal.kind, refusal.places]).toEqual(['rules', []]);
    expect(refusal.message).not.toBe('');
});
