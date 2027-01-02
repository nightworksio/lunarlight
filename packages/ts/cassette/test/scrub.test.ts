import { textOf, utf8 } from '@nightworksio/lunarlight-shared';
import { Gate, MOST_VALUES, Redactor, segmentAfter, shapes } from '@nightworksio/lunarlight-redact';
import { Secret } from '@nightworksio/lunarlight-secret';

import { expect, test, vi } from 'vitest';

import {
    Cassette,
    type Exchange,
    Held,
    Ids,
    type Recording,
    Refused,
    SHORTEST_FROM_URL,
    Scrub,
} from '../src/index.ts';
import { thrown } from '../../tools/thrown.ts';
import { type Rewrite, rewritten } from '../src/json.ts';
import { bytesOf } from '../src/body.ts';
import { leaks as placed } from '../src/leak.ts';
import { COMPRESSED_MAGIC, COMPRESSED_TYPES } from '../src/scrub.ts';
import { answered, answeredWith, asked, askedWith, exchange, exposed, headers } from './make.ts';
import { quick } from '../../tools/quick.ts';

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
    // An escaped quote leaves its string open, and a string may end as a list or an object would.
    for (const text of [
        '{"k":"a\\",b","n":1}',
        '["a}", "b]", "{c", "[d"]',
        '{"k":"a\\\\","n":1}',
        '{"k":"{[:,","e":{ },"n":[ {"a]":"}"} , [] ]}',
    ]) {
        expect(rewritten(text, SHOUTING), text).toBe(text);
    }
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
    // A whole number is written as one where what stands for it is a number as JSON writes one,
    // and as a string where it is anything else.
    const numbers: Record<string, string> = {
        '1': '1.25',
        '2': '1e10',
        '3': '1E+5',
        '4': '-0.5e-3',
        '5': '0x10',
        '6': 'x1',
        '7': '1.',
        '8': '01',
        '9': '1e',
    };
    const renumbered: Rewrite = { ...SHOUTING, text: (text) => numbers[text] ?? text };
    expect(rewritten('[1,2,3,4,5,6,7,8,9]', renumbered)).toBe(
        '[1.25,1e10,1E+5,-0.5e-3,"0x10","x1","1.","01","1e"]',
    );
    const empty: string[] = [];
    rewritten('[]', { ...SHOUTING, text: (text) => (empty.push(text), text) });
    expect(empty).toEqual(['']);
});

test('a document is changed at its deepest, and a value is read before its name', () => {
    const nested = (held: string) => `${'{"a": [ '.repeat(60)}${held}${' ] }'.repeat(60)}`;
    expect(rewritten(nested('{"token":1}'), SHOUTING)).toBe(nested('{"token":"[REDACTED]"}'));
    const told: string[] = [];
    rewritten('{"a":{"b":1},"c":[2,"d"],"e":{}}', {
        ...SHOUTING,
        text: (text) => (told.push(text), text),
    });
    expect(told).toEqual(['1', 'b', 'a', '2', 'd', 'c', 'e']);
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
        ['["cookie"]', '["cookie"]'],
        ['["cookie",1]', '["cookie",1]'],
        ['["cookie",["a"]]', '["cookie",["a"]]'],
        ['{"name":["password"],"value":"a"}', '{"name":["password"],"value":"a"}'],
        ['[1,"a"]', '[1,"a"]'],
    ];
    for (const [text, changed] of cases) {
        expect(rewritten(text, SHOUTING), text).toBe(changed);
    }
});

/** Assembled, and with every sign that some way of writing escapes. */
const SECRET = ['hunt/er+2&', '"é <\'\\\n=x'].join('');

function gate(): Gate {
    return new Gate([new Secret(SECRET), new Secret('long'.repeat(9))]);
}

/** Each place {@link placed} finds, as it says itself. */
const leaks = (...given: Parameters<typeof placed>): string[] => placed(...given).map(String);

/** `text` as JSON writes it. */
const escaped = (text: string): string => JSON.stringify(text);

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
    expect(leaks(gate(), recording, [])).toEqual([
        'exchange 1, in the URL',
        'exchange 1, in a header of the request: Authorization',
        'exchange 1, in a header of the response: X-Echo',
        'exchange 1, in the body of the response',
    ]);
    expect(
        leaks(gate(), { exchanges: [quiet, { request: asked(URL), answer: 'broken' }] }, []),
    ).toEqual([]);
    expect(
        leaks(gate(), { exchanges: [quiet, exchange(asked(URL), answered(200, SECRET))] }, []),
    ).toEqual(['exchange 1, in the body of the response']);
    const echoed = exchange(asked(URL, [['X-Key', SECRET]]), answered(200, SECRET));
    expect(
        placed(gate(), { exchanges: [echoed] }, []).map(({ exchange: at, part, of, name }) => [
            at,
            part,
            of,
            name,
        ]),
    ).toEqual([
        [0, 'header', 'request', 'X-Key'],
        [0, 'body', 'response', undefined],
    ]);
    const sent = askedWith(asked(URL), { body: new Held(utf8(SECRET)) });
    expect(leaks(gate(), { exchanges: [{ request: sent, answer: 'broken' }] }, [])).toEqual([
        'exchange 0, in the body of the request',
    ]);
    expect(
        leaks(
            gate(),
            {
                exchanges: [exchange(asked(URL, headers('Cookie: [REDACTED]')), answered(200, ''))],
            },
            [],
        ),
    ).toEqual([]);
    expect(
        leaks(
            gate(),
            {
                exchanges: [
                    exchange(
                        asked(URL),
                        answeredWith(answered(200, ''), { body: new Held(Uint8Array.of(0xff)) }),
                    ),
                ],
            },
            [],
        ),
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
            'data: [{"name":"Authorization","value":"abc"}]\nid: [{"key":"db_password","value":1}]\n',
            'data: [{"name":"Authorization","value":"[REDACTED]"}]\nid: [{"key":"db_password","value":"[REDACTED]"}]\n',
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

test('a refusal names each place that still holds a credential, a line each', () => {
    const body = answered(200, 'hunt&#47;er2');
    const recording = new Cassette([exchange(asked(URL), body), exchange(asked(URL), body)]);
    const refusal = thrown(() => knowing('hunt/er2').scrubbed(recording)) as Refused;
    expect([refusal.message, refusal.places.map(String)]).toEqual([
        'the cassette would hold a credential:\n- exchange 0, in the body of the response\n- exchange 1, in the body of the response',
        ['exchange 0, in the body of the response', 'exchange 1, in the body of the response'],
    ]);
});

test('a text and a name met again are not worked out again', () => {
    const text = vi.spyOn(Redactor.prototype, 'text');
    const value = vi.spyOn(Redactor.prototype, 'value');
    const asked = (body: string) => {
        text.mockClear();
        value.mockClear();
        scrubbed(new Scrub(), body);
        return [text.mock.calls.length, value.mock.calls.length];
    };
    const once = asked('[{"note":"a b"}]');
    expect(asked('[{"note":"a b"},{"note":"a b"},{"note":"a b"}]')).toEqual(once);
    expect(once[0]).toBeGreaterThan(0);
    expect(once[1]).toBeGreaterThan(0);
    text.mockRestore();
    value.mockRestore();
});

test('a member is taken by its name and its value, and a line of text may hold a document', () => {
    expect(scrubbed(new Scrub(), '{"pass":"x9Qhunter","pass":"ok","colour":"x9Qhunter"}')).toBe(
        '{"pass":"[REDACTED]","pass":"ok","colour":"x9Qhunter"}',
    );
    expect(scrubbed(new Scrub(), '{"secret":{"a":"b"}}\n[{"secret":["c"]}]\r\n')).toBe(
        '{"secret":"[REDACTED]"}\n[{"secret":"[REDACTED]"}]\r\n',
    );
    // A line that is no one document from its first bracket on is read as text, which writes the
    // marker of a number, a list or an object after a quoted key between the key's quotes.
    expect(scrubbed(new Scrub(), 'a {"secret":1}\r{"secret":[2]}\n')).toBe(
        'a {"secret":"[REDACTED]"}\r{"secret":"[REDACTED]"}\n',
    );
});

test('a secret written otherwise is refused', () => {
    const refusal = refused(knowing('hunt/er2'), 'hunt&#47;er2');
    expect(refusal.message).toBe(
        'the cassette would hold a credential:\n- exchange 0, in the body of the response',
    );
    expect([refusal.name, refusal.kind, refusal.places.map(String)]).toEqual([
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

test('a compressed body is left out by its first bytes or its type', () => {
    const made = (header: string, body: Uint8Array) => {
        const response = answeredWith(answered(200, '', headers(header)), {
            body: new Held(body),
        });
        const answer = new Scrub().scrubbed(new Cassette([exchange(asked(URL), response)]))
            .exchanges[0]?.answer;
        return exposed(typeof answer === 'object' ? answer.body : undefined);
    };
    const secret = exposed({ omitted: 'secret' as const });
    const kept = (body: Uint8Array) => exposed(new Held(body));
    for (const magic of COMPRESSED_MAGIC) {
        const bytes = Uint8Array.from(magic.match(/../gu) ?? [], (pair) =>
            Number.parseInt(pair, 16),
        );
        const body = Uint8Array.of(...bytes, 0xff);
        expect(made('Content-Type: application/octet-stream', body), magic).toEqual(secret);
        // Too short to be the container, it is what it is.
        const short = Uint8Array.of(...bytes.slice(0, -1), 0xff);
        expect(made('X-A: b', short), magic).toEqual(kept(short));
    }
    // A text that opens as a container does is text, which the gate reads.
    expect(made('X-A: b', utf8('BZh text'))).toEqual(kept(utf8('BZh text')));
    for (const media of COMPRESSED_TYPES) {
        const header = `content-type: ${media.toUpperCase()} ; charset=x`;
        expect(made(header, utf8('a')), media).toEqual(secret);
        expect(made(`X-Type: ${media}`, utf8('a')), media).toEqual(kept(utf8('a')));
    }
    expect(made('Content-Type: text/plain', utf8('a'))).toEqual(kept(utf8('a')));
    expect(made('Content-Type: application/gzip', new Uint8Array())).toEqual(
        kept(new Uint8Array()),
    );
});

test('a header named for a credential is withheld unless a test shows it', () => {
    const value = 'sha1=0123456789abcdef0';
    const recording = new Cassette([
        exchange(asked(URL, headers(`X-Hub-Signature: ${value}`)), answered(200, value)),
    ]);
    const parts = (scrub: Scrub) => {
        const [made] = scrub.scrubbed(recording).exchanges;
        const answer = made?.answer;
        return [
            made?.request.headers[0]?.[1],
            typeof answer === 'object'
                ? textOf(bytesOf(answer.body) ?? new Uint8Array())
                : undefined,
        ];
    };
    expect(parts(new Scrub())).toEqual(['[REDACTED]', '[REDACTED]']);
    expect(parts(new Scrub().showing('x-hub-signature'))).toEqual([value, value]);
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

test('a value too large to read goes whole, as the crate has it', () => {
    // The name is no key of these rules, so the value is read: all of it where it can be, and it
    // stays, and none of it where it is too large.
    const scrub = new Scrub().redacting({ keys: {} }).atMost(1 << 23);
    const numbers = (items: number) => `{"authorization":[${Array(items).fill('7').join(',')}]}`;
    const read = numbers(MOST_VALUES - 2);
    expect(scrubbed(scrub, read)).toBe(read);
    expect(scrubbed(scrub, numbers(MOST_VALUES - 1))).toBe('{"authorization":"[REDACTED]"}');
});

/** A scrub that takes the segment after `/password/reset/` out of a path. */
const resetting = (): Scrub =>
    new Scrub().redacting({ shapes: [...shapes, segmentAfter('reset', '/password/reset/')] });

/** The text of the body of `answer`. */
function bodyOf(answer: Exchange['answer'] | undefined): string {
    if (typeof answer !== 'object' || !('bytes' in answer.body)) {
        throw new Error('no body');
    }
    return textOf(answer.body.bytes) ?? '';
}

const TOKEN = 'f3a9c2e17b4d8a06';

// A mail API's answer hands the reset link out before the reset is asked for, under a name no rule
// reads.
test('what is taken from a URL is taken from every exchange', () => {
    const sent = exchange(asked(URL), answered(200, `{"preview":"Reset: ${URL}r?t=${TOKEN}"}`));
    const request = asked(`${URL}password/reset/${TOKEN}?email=a`, headers(`X-Reset: ${TOKEN}`));
    const response = answered(
        200,
        `<input type="hidden" name="t" value="${TOKEN}"> ${JSON.stringify(TOKEN)}`,
        headers(`Location: /done?from=${TOKEN}`),
    );
    const [first, second] = resetting().scrubbed(
        new Cassette([sent, exchange(request, response)]),
    ).exchanges;
    expect(bodyOf(first?.answer)).toBe(`{"preview":"Reset: ${URL}r?t=[REDACTED]"}`);
    expect(second?.request.url).toBe(`${URL}password/reset/[REDACTED]?email=a`);
    expect(second?.request.headers).toEqual(headers('X-Reset: [REDACTED]'));
    expect(bodyOf(second?.answer)).toBe(
        '<input type="hidden" name="t" value="[REDACTED]"> "[REDACTED]"',
    );
    expect(typeof second?.answer === 'object' && second.answer.headers).toEqual(
        headers('Location: /done?from=[REDACTED]'),
    );
});

test('a short value is taken from the URL alone', () => {
    const short = 'a'.repeat(SHORTEST_FROM_URL - 1);
    const long = 'a'.repeat(SHORTEST_FROM_URL);
    for (const [value, body] of [
        [short, short],
        [long, '[REDACTED]'],
    ] as const) {
        const recorded = new Cassette([
            exchange(asked(`${URL}?access_token=${value}`), answered(200, value)),
        ]);
        const made = new Scrub().scrubbed(recorded).exchanges[0];
        expect(made?.request.url).toBe(`${URL}?access_token=[REDACTED]`);
        expect(bodyOf(made?.answer)).toBe(body);
    }
});

test('what is taken from a URL and written otherwise is refused', () => {
    const hex = [...utf8(TOKEN)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
    const recorded = new Cassette([
        exchange(asked(`${URL}password/reset/${TOKEN}`), answered(200, hex)),
    ]);
    const refusal = thrown(() => resetting().scrubbed(recorded));
    expect(refusal).toBeInstanceOf(Refused);
    expect((refusal as Refused).places.map(String)).toEqual([
        'exchange 0, in the body of the response',
    ]);
});

// The markers a request was recorded with stay, and what is around them is read on its own.
test('what is taken from a URL is taken around its markers', () => {
    const recorded = new Cassette([
        exchange(
            asked(`${URL}[REDACTED:KEY]/token/Zq3vR8kT2pW5nY7mB4x`),
            answered(200, 'Zq3vR8kT2pW5nY7mB4x [REDACTED:KEY]'),
        ),
    ]);
    const made = new Scrub().scrubbed(recorded).exchanges[0];
    expect(made?.request.url).toBe(`${URL}[REDACTED:KEY]/token/[REDACTED]`);
    expect(bodyOf(made?.answer)).toBe('[REDACTED] [REDACTED:KEY]');
});

test('a header whose name announces a secret to the redactor alone is withheld as well', () => {
    const recording = (value: string): Cassette =>
        new Cassette([
            exchange(asked(URL, headers(`Code_Verifier: ${value}`)), answered(200, 'ok')),
        ]);
    const kept = (scrub: Scrub, value: string) =>
        scrub.scrubbed(recording(value)).exchanges[0]?.request.headers[0]?.[1];
    const value = 'a value of some length';
    expect(kept(new Scrub(), value)).toBe('[REDACTED]');
    expect(kept(new Scrub().showing('code_verifier'), value)).toBe(value);
});

// The value is the crate's own, so a rule that takes it says the same of a name in every language.
test('a name beside a value is judged with the value the crate judges it with', () => {
    const body = '{"name":"city","value":"Rome"}';
    const taking = (pattern: string) =>
        new Scrub().redacting({ shapes: [{ name: 'words', pattern }] });
    expect(scrubbed(taking('a value'), body)).toBe('{"name":"city","value":"[REDACTED]"}');
    expect(scrubbed(taking('no value'), body)).toBe(body);
});

test('a line of a stream that is no JSON is read from its bracket on, however long', () => {
    const line = `data: [${'\u4e00'.repeat(quick(10_000_000, 100_000))}`;
    const scrub = new Scrub().redacting({ shapes: [] }).atMost(100_000_000);
    // Held to its length and to what is beside the run, so that a failure prints neither text.
    const kept = scrubbed(scrub, `${line}\n`);
    expect(kept).toHaveLength(line.length + 1);
    expect(kept.replaceAll('\u4e00', '')).toBe('data: [\n');
});
