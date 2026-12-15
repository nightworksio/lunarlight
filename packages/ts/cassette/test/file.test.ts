import { expect, test } from 'vitest';

import { Answered, BYTES, Cassette, Held, Limits, ReadError, VERSION } from '../src/index.ts';
import { isAddress } from '../src/read.ts';
import { answered, asked, askedWith, exchange, exposed, headers } from './make.ts';

/** A cassette of one exchange with `text` in place of its URL. */
function withUrl(text: string): string {
    return `{"version":1,"exchanges":[{"request":{"method":"GET","url":${text},"headers":[],"body":{"text":[]}},"failure":"broken"}]}`;
}

/** The error `json` is read with. */
function refusal(json: string): ReadError {
    try {
        Cassette.fromJson(json);
    } catch (error) {
        return error as ReadError;
    }
    throw new Error('read');
}

/** A cassette of one exchange whose response is `response`, as the file writes it. */
function responding(response: string): string {
    return `{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://a.example","headers":[],"body":{"text":[]}},"response":${response}}]}`;
}

test('a misspelt name is refused with the name it meant', () => {
    const failed = (failure: string): string =>
        `{"version":1,"exchanges":[{"request":{"method":"GET","url":"https://a","headers":[],"body":{"text":[]}},"failure":${failure}}]}`;
    const misspelt = refusal(failed('"timed_ot"'));
    expect([misspelt.message, misspelt.meant]).toEqual([
        'exchanges[0].failure in the cassette is not a kind of failure; did you mean `timed_out`?',
        'timed_out',
    ]);
    expect(refusal(failed('"lost"')).meant).toBeUndefined();
    expect([refusal(failed('7')).message, refusal(failed('7')).meant]).toEqual([
        'exchanges[0].failure in the cassette is not a kind of failure',
        undefined,
    ]);
});

test('an error says where and quotes nothing', () => {
    expect(Cassette.fromJson(withUrl('"https://a"')).exchanges).toHaveLength(1);
    const wrong = refusal(withUrl('"hunter2"'));
    expect(wrong.message).toBe(
        'exchanges[0].request.url in the cassette is not an absolute URL without a login or a fragment',
    );
    expect([wrong.name, wrong.kind, wrong.at, wrong.wanted]).toEqual([
        'ReadError',
        'invalid',
        'exchanges[0].request.url',
        'an absolute URL without a login or a fragment',
    ]);
    expect(refusal('{"version":1}').message).toBe('exchanges in the cassette is not a list');
    expect(refusal('{"version":1,"exchanges":[1]}').message).toBe(
        'exchanges[0] in the cassette is not an object',
    );
    expect(refusal('{"version":1,"exchanges":[{"request":{}}]}').message).toBe(
        'exchanges[0] in the cassette is not a request with either a response or a failure',
    );
});

test('what is no cassette is told apart', () => {
    const none =
        'the cassette says no version that is a whole number, and this reads version 1 only';
    const of = (found: number) =>
        `the cassette is of version ${found}, and this reads version 1 only`;
    for (const [text, kind, message, found] of [
        ['{', 'not_json', 'the cassette is not JSON', undefined],
        ['{}', 'version', none, undefined],
        ['[]', 'version', none, undefined],
        ['1', 'version', none, undefined],
        ['null', 'version', none, undefined],
        ['{"version":"1","exchanges":[]}', 'version', none, undefined],
        ['{"version":-1,"exchanges":[]}', 'version', none, undefined],
        ['{"version":1.5,"exchanges":[]}', 'version', none, undefined],
        ['{"version":1e300,"exchanges":[]}', 'version', none, undefined],
        ['{"version":0,"exchanges":[]}', 'version', of(0), 0],
        ['{"version":2,"exchanges":[]}', 'version', of(2), 2],
    ] as const) {
        const error = refusal(text);
        expect([error.kind, error.message, error.found], text).toEqual([kind, message, found]);
        expect([error.at, error.wanted]).toEqual([undefined, undefined]);
    }
    expect(VERSION).toBe(1);
});

test('a file is read within its limits, in bytes', () => {
    const cassette = '{"version":1,"exchanges":[]}';
    const longest = cassette + ' '.repeat(BYTES - cassette.length);
    expect(Cassette.fromJson(longest).exchanges).toEqual([]);
    const error = refusal(`${longest} `);
    expect([error.kind, error.message]).toEqual([
        'too_long',
        'the cassette is longer than 16777216 bytes',
    ]);
    expect(refusal(`${cassette}${' '.repeat(BYTES - cassette.length - 1)}é`).kind).toBe('too_long');
    const set = new Limits().bytes(cassette.length);
    expect(Cassette.fromJson(cassette, set).exchanges).toEqual([]);
    expect(() => Cassette.fromJson(`${cassette} `, set)).toThrow(
        'the cassette is longer than 28 bytes',
    );
    expect(() => Cassette.fromJson(`${cassette.slice(0, -1)}é`, set)).toThrow(
        'the cassette is longer than 28 bytes',
    );
    expect(() => Cassette.fromJson('not json', new Limits(7))).toThrow(
        'the cassette is longer than 7 bytes',
    );
    expect(() => Cassette.fromJson('{}', new Limits(1))).toThrow(
        'the cassette is longer than 1 byte',
    );
    expect([
        new Limits().mostBytes(),
        new Limits(0).mostBytes(),
        new Limits(3).mostBytes(),
        set.mostBytes(),
    ]).toEqual([BYTES, 0, 3, cassette.length]);
    expect(() => new Limits(-1)).toThrow(new RangeError('a limit is a count, not -1'));
    expect(() => new Limits().bytes(0.5)).toThrow(new RangeError('a limit is a count, not 0.5'));
});

test('a whole number may have a point', () => {
    for (const [version, read] of [
        ['1.0', true],
        ['1.5', false],
        ['-1', false],
        ['0', false],
    ] as const) {
        const text = `{"version":${version},"exchanges":[]}`;
        expect(() => Cassette.fromJson(text), version).toSatisfy((read_: () => unknown) => {
            try {
                read_();
                return read;
            } catch {
                return !read;
            }
        });
    }
});

test('a time is written in UTC and whole seconds, and read only so', () => {
    const time = (at: string) => `{"version":1,"recorded_at":"${at}","exchanges":[]}`;
    expect(Cassette.fromJson(time('2027-01-15T08:00:00Z')).recordedAt).toEqual(
        new Date('2027-01-15T08:00:00Z'),
    );
    expect(Cassette.fromJson(time('0001-02-03T04:05:06Z')).recordedAt?.getUTCFullYear()).toBe(1);
    // The first and the latest the Rust crate holds in a year of four digits.
    for (const [at, year] of [
        ['0000-01-01T00:00:00Z', 0],
        ['9999-12-30T22:00:00Z', 9999],
        ['2028-02-29T23:59:59Z', 2028],
    ] as const) {
        const read = Cassette.fromJson(time(at)).recordedAt;
        expect(read?.getUTCFullYear(), at).toBe(year);
        expect(Cassette.fromJson(time(at)).toJson(), at).toContain(`"recorded_at": "${at}"`);
    }
    for (const wrong of [
        '2027-02-30T08:00:00Z',
        '2027-01-15T24:00:00Z',
        '2027-01-15T08:00:60Z',
        '2027-01-15T08:00:00.5Z',
        '2027-01-15T08:00:00+00:00',
        '2027-1-15T08:00:00Z',
        '2027-13-01T08:00:00Z',
        '12027-01-15T08:00:00Z',
        '10000-01-01T00:00:00Z',
        '+012027-01-15T08:00:00Z',
        '+002027-01-15T08:00:00Z',
        '-100-01-01T00:00:00Z',
        '-0001-01-01T00:00:00Z',
        '9999-12-30T22:00:01Z',
        '9999-12-31T00:00:00Z',
        '2027-02-29T08:00:00Z',
        '2027-01-15T23:59:60Z',
        '2027-01-15T08:60:00Z',
        '2027-00-15T08:00:00Z',
        '2027-01-00T08:00:00Z',
        '2027-01-15t08:00:00z',
        '2027-01-15 08:00:00Z',
        '2027-01-15T08:00Z',
        '20270115T080000Z',
        '',
        ' 2027-01-15T08:00:00Z',
        '2027-01-15T08:00:00Z ',
        'Fri, 15 Jan 2027 08:00:00 GMT',
    ]) {
        const error = refusal(time(wrong));
        expect([error.at, error.wanted], wrong).toEqual([
            'recorded_at',
            'a time in UTC and whole seconds',
        ]);
    }
    expect(refusal('{"version":1,"recorded_at":1,"exchanges":[]}').kind).toBe('invalid');
    const made = new Cassette([], new Date('2027-01-15T08:00:00.999Z'));
    expect(made.toJson()).toBe(
        '{\n  "version": 1,\n  "recorded_at": "2027-01-15T08:00:00Z",\n  "exchanges": []\n}\n',
    );
    expect(new Cassette().toJson()).toBe('{\n  "version": 1,\n  "exchanges": []\n}\n');
});

test('what cannot be read is not written, and a header is one line', () => {
    const written = (url: string) =>
        new Cassette([exchange(asked(url), answered(200, ''))]).toJson();
    expect(written('https://api.example/')).toContain('"url": "https://api.example/"');
    expect(() => written('/relative')).toThrow(ReadError);
    const request = asked('https://api.example/', headers('Accept: */*', 'X: a: b'));
    const json = new Cassette([exchange(request, answered(200, ''))]).toJson();
    expect(json).toContain('"X: a: b"\n');
});

test('a body is written as text, in Base64, or as why it is left out', () => {
    const response = new Answered(200, [], new Held(Uint8Array.of(0xff, 0x00), true));
    const request = askedWith(asked('https://api.example/'), {
        body: { omitted: 'secret' as const },
    });
    const cassette = new Cassette([{ request, answer: response, latencyMs: 7 }]);
    const json = cassette.toJson();
    expect(json).toContain('"base64": "/wA=",\n          "scrubbed": true');
    expect(json).toContain('"body": {\n          "omitted": "secret"\n        }');
    expect(json).toContain('"latency_ms": 7');
    expect(exposed(Cassette.fromJson(json))).toEqual(exposed(cassette));
    const failed = new Cassette([{ request: asked('https://a.example/'), answer: 'timed_out' }]);
    expect(failed.toJson()).toContain('"failure": "timed_out"\n');
    expect(Cassette.fromJson(failed.toJson()).exchanges[0]?.answer).toBe('timed_out');
    expect(Object.isFrozen(cassette.exchanges)).toBe(true);
});

test('a response and a request are read as the schema says', () => {
    const cases: [string, string, string][] = [
        [
            '{"status":199,"headers":[],"body":{"text":[]}}',
            'exchanges[0].response.status',
            'a final status code',
        ],
        [
            '{"status":1000,"headers":[],"body":{"text":[]}}',
            'exchanges[0].response.status',
            'a final status code',
        ],
        [
            '{"status":65536,"headers":[],"body":{"text":[]}}',
            'exchanges[0].response.status',
            'a status code',
        ],
        [
            '{"status":200.5,"headers":[],"body":{"text":[]}}',
            'exchanges[0].response.status',
            'a status code',
        ],
        [
            '{"status":200,"headers":{},"body":{"text":[]}}',
            'exchanges[0].response.headers',
            'a list',
        ],
        [
            '{"status":200,"headers":["a:b"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":["abc"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":[": b"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":["a b: c"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":["A: b\\u0000"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":["A: b\\r"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":["A: b\\n"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":["Transfer-encoding: chunked"],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":[1],"body":{"text":[]}}',
            'exchanges[0].response.headers[0]',
            'a header, as `Name: value`',
        ],
        [
            '{"status":200,"headers":["Content-length: 1"],"body":{"text":["a"]}}',
            'exchanges[0].response.headers',
            'without `Content-Length`, which an empty body alone has',
        ],
        [
            '{"status":200,"headers":["Content-Length: 1"],"body":{"omitted":"secret"}}',
            'exchanges[0].response.headers',
            'without `Content-Length`, which an empty body alone has',
        ],
        [
            '{"status":200,"headers":["Content-Encoding: gzip"],"body":{"text":["a"]}}',
            'exchanges[0].response.headers',
            'without `Content-Encoding`, which a text has not',
        ],
        [
            '{"status":200,"headers":[],"body":{"text":[""]}}',
            'exchanges[0].response.body.text[0]',
            'a piece of text',
        ],
        [
            '{"status":200,"headers":[],"body":{"text":[1]}}',
            'exchanges[0].response.body.text[0]',
            'a piece of text',
        ],
        [
            '{"status":200,"headers":[],"body":{"base64":""}}',
            'exchanges[0].response.body.base64',
            'bytes in base64',
        ],
        [
            '{"status":200,"headers":[],"body":{"base64":"a b="}}',
            'exchanges[0].response.body.base64',
            'bytes in base64',
        ],
        [
            '{"status":200,"headers":[],"body":{"omitted":"big"}}',
            'exchanges[0].response.body.omitted',
            'a reason to leave a body out',
        ],
        [
            '{"status":200,"headers":[],"body":{"text":[],"base64":"YQ=="}}',
            'exchanges[0].response.body',
            'a body in one of its forms: `text`, `base64` or `omitted`',
        ],
        [
            '{"status":200,"headers":[],"body":{}}',
            'exchanges[0].response.body',
            'a body in one of its forms: `text`, `base64` or `omitted`',
        ],
        [
            '{"status":200,"headers":[],"body":{"text":[],"scrubbed":false}}',
            'exchanges[0].response.body.scrubbed',
            '`true`',
        ],
        [
            '{"status":200,"headers":[],"body":{"text":[],"scrubbed":1}}',
            'exchanges[0].response.body.scrubbed',
            '`true`',
        ],
    ];
    for (const [response, at, wanted] of cases) {
        const error = refusal(responding(response));
        expect([error.at, error.wanted], response).toEqual([at, wanted]);
    }
    const kept = Cassette.fromJson(
        responding(
            '{"status":999,"headers":["Content-Encoding: gzip"],"body":{"base64":"YQ==","scrubbed":true}}',
        ),
    ).exchanges[0]?.answer;
    expect(exposed(kept)).toEqual({
        status: 999,
        headers: [['Content-Encoding', 'gzip']],
        body: { bytes: Uint8Array.of(0x61), scrubbed: true },
    });
    const gzip = Cassette.fromJson(
        responding(
            '{"status":200,"headers":["Content-Encoding: gzip","content-length: 0"],"body":{"text":[]}}',
        ),
    );
    expect(gzip.exchanges).toHaveLength(1);
    // A body left out was written as no text, so it may have had an encoding.
    const omitted = Cassette.fromJson(
        responding(
            '{"status":200,"headers":["Content-Encoding: gzip"],"body":{"omitted":"secret"}}',
        ),
    );
    expect(exposed(omitted.exchanges[0]?.answer)).toEqual({
        status: 200,
        headers: [['Content-Encoding', 'gzip']],
        body: { omitted: 'secret' },
    });
});

test('a request names its method in capitals and its URL in full', () => {
    const request = (method: string, url: string) =>
        `{"version":1,"exchanges":[{"request":{"method":${method},"url":${url},"headers":[],"body":{"text":[]}},"failure":"refused","latency_ms":4294967295}]}`;
    expect(Cassette.fromJson(request('"M-SEARCH"', '"http://a"')).exchanges[0]?.latencyMs).toBe(
        0xffff_ffff,
    );
    for (const method of ['"get"', '"-A"', '""', '1', '"A B"']) {
        expect(refusal(request(method, '"http://a"')).wanted, method).toBe('a method');
    }
    expect(refusal(request('"GET"', '"http://a"').replace('"refused"', '"lost"')).wanted).toBe(
        'a kind of failure',
    );
    expect(refusal(request('"GET"', '"http://a"').replace('4294967295', '4294967296')).wanted).toBe(
        'a number of milliseconds',
    );
    expect(
        refusal(request('"GET"', '"http://a"').replace('"failure"', '"response":1,"failure"'))
            .wanted,
    ).toBe('a request with either a response or a failure');
    for (const [url, address] of [
        ['https://a.example/b?c', true],
        ['http://a', true],
        ['https://a.example?b/c', true],
        ['ftp://a.example', false],
        ['https:///b', false],
        ['https://?b', false],
        ['https://u@a.example', false],
        ['https://@a.example', false],
        ['https://a.example/@b', true],
        ['https://a.example/#b', false],
        ['https://a.example/ b', false],
        ['ab:https://a.example', false],
        ['ftp://a.example/abcdefghijklmnopqrstuvwxyz', false],
        ['a.example/https://b.example', false],
        [`https://a.example/${String.fromCharCode(0x7f)}b`, true],
        ['//a.example', false],
        ['', false],
    ] as const) {
        expect(isAddress(url), url).toBe(address);
    }
    expect(isAddress(`https://a.example/${String.fromCharCode(0x1f)}`)).toBe(false);
});

test('a cassette that holds the same exchanges keeps the file it would replace', () => {
    const one = exchange(asked('https://api.example/'), answered(200, ''));
    const written = new Cassette([{ ...one, latencyMs: 3 }], new Date(0));
    const again = new Cassette([{ ...one, latencyMs: 4 }], new Date(1000));
    expect(again.over(written)).toBe(written);
    const other = new Cassette([one, one]);
    expect(other.over(written)).toBe(other);
});
