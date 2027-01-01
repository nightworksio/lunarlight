// RFC 9421's signatures of a delivery: made by the outbox, read and checked by the inbox, and the
// signature base and the fields they travel in, as the Rust crate makes and reads them.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import {
    type Bare,
    type HttpRequest,
    exposedBody,
    httpRequest,
} from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { kindOf } from '../../tools/thrown.ts';
import { Ids, Inbox, Owned, PublicKey, message, outbox, rules, signingJwk } from '../src/index.ts';

// The Ed25519 key of RFC 8037, as a JWK and as an actor publishes it.
const JWK = JSON.stringify({
    kty: 'OKP',
    crv: 'Ed25519',
    d: 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A',
    x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
});
const PEM =
    '-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n';
const KEY = 'https://social.example/users/ana#main-key';
const ACTOR = 'https://social.example/users/ana';
const NOW = new Date('2027-01-15T08:00:00Z');
const SECONDS = NOW.getTime() / 1000;
const clock = new StoppedClock(NOW);
const FOLLOW = JSON.stringify({
    '@context': 'https://www.w3.org/ns/activitystreams',
    id: `${ACTOR}#follows/1`,
    type: 'Follow',
    actor: ACTOR,
    object: 'https://inbox.example/users/bo',
});
const owned = Owned.kept(KEY, ACTOR, PublicKey.fromPem(PEM), rules());

interface Received {
    method: string;
    path: string;
    headers: [string, string][];
    body: Uint8Array;
}

async function delivered(body = FOLLOW): Promise<HttpRequest> {
    const request = outbox.delivery('https://inbox.example/inbox', body, new Ids(), 'tester/1.0');
    return outbox.signMessage(request, KEY, await signingJwk(Secret.of(JWK)), clock);
}

function received(request: HttpRequest, path = '/inbox'): Received {
    const body = exposedBody(request);
    return {
        method: request.method,
        path,
        headers: [
            ['Host', 'inbox.example'],
            ...request.headers.map(([name, value]) => [name, value.expose()] as [string, string]),
        ],
        body:
            typeof body === 'string' ? new TextEncoder().encode(body) : (body ?? new Uint8Array()),
    };
}

/** `delivery` with the field `name` given `value`, or left out where `value` is undefined. */
function withField(delivery: Received, name: string, value: string | undefined): Received {
    const headers = delivery.headers.filter(([held]) => held.toLowerCase() !== name.toLowerCase());
    return { ...delivery, headers: value === undefined ? headers : [...headers, [name, value]] };
}

function field(delivery: Received, name: string): string {
    const found = delivery.headers.find(([held]) => held.toLowerCase() === name.toLowerCase());
    return found?.[1] ?? '';
}

test('a delivery signed by RFC 9421 is taken by the inbox as its sender’s', async () => {
    const sent = await delivered();
    const input = sent.headers.find(([name]) => name === 'Signature-Input')?.[1];
    expect(input?.expose()).toBe(
        `sig1=("@method" "@target-uri" "content-digest" "content-type");created=${SECONDS};keyid="${KEY}"`,
    );
    const signature = sent.headers.find(([name]) => name === 'Signature')?.[1];
    expect(signature?.redacted()).not.toBe(signature?.expose());
    expect(sent.headers.map(([name]) => name)).not.toContain('Date');
    expect(outbox.LABEL).toBe('sig1');
    const signed = await new Inbox('inbox.example').check(received(sent), clock);
    expect(signed.keyId()).toBe(KEY);
    expect(signed.presented).toBeInstanceOf(message.Presented);
    const verified = await signed.verify(owned, rules());
    expect([verified.actor, verified.activity.kind]).toEqual([ACTOR, 'Follow']);
    expect(verified.name).toMatch(/^[0-9a-f]{64}$/);
});

test('a fetch is signed by RFC 9421 over its method and target alone, and a key of no kind is refused', async () => {
    const key = await signingJwk(Secret.of(JWK));
    const get = httpRequest({ method: 'GET', url: SecretText.of(`${ACTOR}?page=1`) });
    const signed = await outbox.signMessage(get, KEY, key, clock);
    expect(signed.headers.map(([name]) => name)).toEqual(['Signature-Input', 'Signature']);
    expect(signed.headers[0]?.[1].expose()).toBe(
        `sig1=("@method" "@target-uri");created=${SECONDS};keyid="${KEY}"`,
    );
    const unknown = { ...key, kind: 'ml_dsa_65' } as const;
    await expect(outbox.signMessage(get, KEY, unknown, clock)).rejects.toMatchObject({
        kind: 'algorithm',
    });
    await expect(
        outbox.signMessage(
            httpRequest({ method: 'GET', url: SecretText.of('not a url') }),
            KEY,
            key,
            clock,
        ),
    ).rejects.toMatchObject({ kind: 'bad_id' });
    await expect(outbox.signMessage(get, 'https://é.example/k', key, clock)).rejects.toMatchObject({
        kind: 'unwritable',
    });
    const quoted = await outbox.signMessage(get, 'a "quoted" \\ id', key, clock);
    expect(quoted.headers[0]?.[1].expose()).toContain('keyid="a \\"quoted\\" \\\\ id"');
});

test('an RFC 9421 signature names its key, and an algorithm its key signs with', async () => {
    const inbox = new Inbox('inbox.example');
    const delivery = received(await delivered());
    const input = field(delivery, 'Signature-Input');
    const keyless = withField(delivery, 'Signature-Input', input.replace(/;keyid="[^"]*"/, ''));
    await expect(inbox.check(keyless, clock)).rejects.toMatchObject({ kind: 'keyless' });
    const hmac = withField(delivery, 'Signature-Input', `${input};alg="hmac-sha256"`);
    await expect(inbox.check(hmac, clock)).rejects.toMatchObject({ kind: 'algorithm' });
    // An algorithm an actor signs with is checked against the key's.
    const rsa = withField(delivery, 'Signature-Input', `${input};alg="rsa-v1_5-sha256"`);
    const named = await inbox.check(rsa, clock);
    await expect(named.verify(owned, rules())).rejects.toMatchObject({ kind: 'algorithm' });
    const ed = withField(delivery, 'Signature-Input', `${input};alg="ed25519"`);
    // The parameters are signed, so one added is a forgery.
    await expect((await inbox.check(ed, clock)).verify(owned, rules())).rejects.toMatchObject({
        kind: 'forged',
    });
    await expect(
        (await inbox.check(delivery, clock)).verify(
            Owned.kept(`${ACTOR}#other`, ACTOR, owned.key, rules()),
            rules(),
        ),
    ).rejects.toMatchObject({ kind: 'misnamed' });
});

test('an RFC 9421 signature is refused for what it leaves out, and taken within the window', async () => {
    const inbox = new Inbox('inbox.example');
    const delivery = received(await delivered());
    const input = field(delivery, 'Signature-Input');
    const uncovered = withField(
        delivery,
        'Signature-Input',
        input.replace(' "content-digest"', ''),
    );
    await expect(inbox.check(uncovered, clock)).rejects.toMatchObject({
        kind: 'uncovered',
        message: expect.stringContaining('content-digest') as string,
    });
    const undated = withField(delivery, 'Signature-Input', input.replace(/;created=\d+/, ''));
    await expect(inbox.check(undated, clock)).rejects.toMatchObject({ kind: 'undated' });
    await expect(
        inbox.covering(['date', '(expires)']).check(delivery, clock),
    ).rejects.toMatchObject({ kind: 'unexpiring' });
    await expect(inbox.covering(['date', 'accept']).check(delivery, clock)).rejects.toMatchObject({
        kind: 'uncovered',
    });
    const at = (seconds: number) => new StoppedClock(new Date(NOW.getTime() + seconds * 1000));
    await expect(inbox.check(delivery, at(300))).resolves.toBeDefined();
    await expect(inbox.check(delivery, at(301))).rejects.toMatchObject({ kind: 'lasting' });
    await expect(inbox.check(delivery, at(-300))).resolves.toBeDefined();
    await expect(inbox.check(delivery, at(-301))).rejects.toMatchObject({ kind: 'early' });
    const expiring = withField(delivery, 'Signature-Input', `${input};expires=${SECONDS + 3600}`);
    await expect(inbox.check(expiring, at(301))).rejects.toMatchObject({ kind: 'lasting' });
    const expired = withField(delivery, 'Signature-Input', `${input};expires=${SECONDS - 301}`);
    await expect(inbox.check(expired, clock)).rejects.toMatchObject({ kind: 'expired' });
});

test('an RFC 9421 signature covers the target whole, or by its parts', async () => {
    const inbox = new Inbox('inbox.example');
    const delivery = received(await delivered());
    const input = field(delivery, 'Signature-Input');
    const parted = withField(
        delivery,
        'Signature-Input',
        input.replace('"@target-uri"', '"@authority" "@path"'),
    );
    await expect(inbox.check(parted, clock)).resolves.toBeDefined();
    const pathless = withField(
        delivery,
        'Signature-Input',
        input.replace('"@target-uri"', '"@authority"'),
    );
    await expect(inbox.check(pathless, clock)).rejects.toMatchObject({
        kind: 'uncovered',
        message: expect.stringContaining('@path') as string,
    });
    const hostless = withField(
        delivery,
        'Signature-Input',
        input.replace('"@target-uri"', '"@path"'),
    );
    await expect(inbox.check(hostless, clock)).rejects.toMatchObject({
        kind: 'uncovered',
        message: expect.stringContaining('@authority') as string,
    });
    const queried = { ...parted, path: '/inbox?x=1' };
    await expect(inbox.check(queried, clock)).rejects.toMatchObject({
        kind: 'uncovered',
        message: expect.stringContaining('@query') as string,
    });
    const elsewhere = await inbox.check({ ...delivery, path: '/other' }, clock);
    await expect(elsewhere.verify(owned, rules())).rejects.toMatchObject({ kind: 'forged' });
    await expect(new Inbox('other.example').check(delivery, clock)).rejects.toMatchObject({
        kind: 'misdirected',
    });
    const other = withField(
        delivery,
        'Content-Digest',
        'sha-256=:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=:',
    );
    await expect(inbox.check(other, clock)).rejects.toMatchObject({ kind: 'digest_mismatch' });
});

test('of RFC 9421’s signatures the first is checked, and its fields are read within the inbox’s bytes', async () => {
    const inbox = new Inbox('inbox.example');
    const delivery = received(await delivered());
    const input = field(delivery, 'Signature-Input');
    const noted = withField(delivery, 'Signature-Input', `note=1, ${input}`);
    await expect(inbox.check(noted, clock)).resolves.toBeDefined();
    const alone = withField(delivery, 'Signature-Input', 'note=1');
    await expect(inbox.check(alone, clock)).rejects.toMatchObject({ kind: 'unsigned' });
    const second = withField(
        delivery,
        'Signature-Input',
        `${input.replace('sig1', 'sig0')}, ${input}`,
    );
    await expect(inbox.check(second, clock)).rejects.toMatchObject({ kind: 'no_signature' });
    const broken = withField(delivery, 'Signature-Input', 'sig1=(');
    await expect(inbox.check(broken, clock)).rejects.toMatchObject({ kind: 'malformed' });
    const most = new TextEncoder().encode(input).length;
    const bounded = (bytes: number) => inbox.bounded({ most: bytes, covered: 16 });
    // The `Signature` field is the longer of the two here.
    const longest = Math.max(most, new TextEncoder().encode(field(delivery, 'Signature')).length);
    await expect(bounded(longest).check(delivery, clock)).resolves.toBeDefined();
    await expect(bounded(longest - 1).check(delivery, clock)).rejects.toMatchObject({
        kind: 'too_long',
    });
});

test('a delivery signed by an ECDSA key under RFC 9421 carries its signature at the curve’s length', async () => {
    const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
        'sign',
        'verify',
    ]);
    const jwk = await crypto.subtle.exportKey('jwk', pair.privateKey);
    const spki = new Uint8Array(await crypto.subtle.exportKey('spki', pair.publicKey));
    const pem = `-----BEGIN PUBLIC KEY-----\n${btoa(String.fromCharCode(...spki))}\n-----END PUBLIC KEY-----\n`;
    const request = outbox.delivery('https://inbox.example/inbox', FOLLOW, new Ids(), 'tester/1.0');
    const signed = await outbox.signMessage(
        request,
        KEY,
        await signingJwk(Secret.of(JSON.stringify(jwk))),
        clock,
    );
    const delivery = received(signed);
    const carried = /^sig1=:([^:]*):$/.exec(field(delivery, 'Signature'))?.[1] ?? '';
    expect(atob(carried)).toHaveLength(64);
    const checked = await new Inbox('inbox.example').check(delivery, clock);
    const ec = Owned.kept(KEY, ACTOR, PublicKey.fromPem(pem), rules());
    expect((await checked.verify(ec, rules())).actor).toBe(ACTOR);
    const named = withField(
        delivery,
        'Signature-Input',
        `${field(delivery, 'Signature-Input')};alg="ecdsa-p384-sha384"`,
    );
    await expect(
        (await new Inbox('inbox.example').check(named, clock)).verify(ec, rules()),
    ).rejects.toMatchObject({
        kind: 'algorithm',
    });
});

/** The signature `input` names under `sig`, with `signature`, read from `headers` and the two fields. */
function presented(input: string, headers: [string, string][] = []): message.Presented {
    return message.Presented.find(
        [...headers, ['Signature-Input', `sig=${input}`], ['Signature', 'sig=:AQ==:']],
        'sig',
        8192,
    );
}

const target = (headers: [string, string][] = [], uri = 'https://Inbox.Example:443/a?b=1') => ({
    method: 'POST',
    target: uri,
    headers,
});

test('a signature base holds each component as RFC 9421 derives it, and its parameters last', () => {
    const headers: [string, string][] = [
        ['Dict', 'a=1, b=(x y);z'],
        ['X-Folded', ' one\r\n  two '],
        ['X-Folded', 'three'],
        ['X-Bytes', ' é '],
    ];
    const shown = presented(
        '("@method" "@target-uri" "@authority" "@scheme" "@path" "@query" "dict";key="b" "x-folded" "x-bytes";bs);created=1;keyid="k";tag="t"',
        headers,
    );
    expect(shown.keyId).toBe('k');
    expect(shown.label).toBe('sig');
    expect(shown.base(target(headers))).toBe(
        [
            '"@method": POST',
            '"@target-uri": https://inbox.example/a?b=1',
            '"@authority": inbox.example',
            '"@scheme": https',
            '"@path": /a',
            '"@query": ?b=1',
            '"dict";key="b": (x y);z',
            '"x-folded": one two, three',
            '"x-bytes";bs: :w6k=:',
            '"@signature-params": ("@method" "@target-uri" "@authority" "@scheme" "@path" "@query" "dict";key="b" "x-folded" "x-bytes";bs);created=1;keyid="k";tag="t"',
        ].join('\n'),
    );
    expect(presented('("@query" "@authority")').base(target([], 'foo://Host.Example:8080'))).toBe(
        '"@query": ?\n"@authority": host.example:8080\n"@signature-params": ("@query" "@authority")',
    );
    expect(presented('("@path")').base(target([], 'https://inbox.example'))).toContain(
        '"@path": /\n',
    );
});

test('a signature base is refused for a part the request lacks, holds twice, or cannot hold', () => {
    const base = (input: string, headers: [string, string][] = [], uri?: string) =>
        kindOf(() => presented(input, headers).base(target(headers, uri)));
    expect(base('("accept")')).toBe('missing');
    expect(base('("@status")')).toBe('missing');
    expect(base('("@method";req)')).toBe('missing');
    expect(base('("dict";key="c")', [['Dict', 'a=1']])).toBe('missing');
    expect(base('("dict";key="a")', [['Dict', 'a=(']])).toBe('not_a_dictionary');
    expect(base('("x-bytes";bs)')).toBe('missing');
    expect(base('("accept" "accept")', [['Accept', '*']])).toBe('repeated');
    expect(base('("accept" "accept";bs)', [['Accept', '*']])).toBeUndefined();
    expect(base('("x-broken")', [['X-Broken', 'a\nb']])).toBe('broken');
    expect(base('("@authority")', [], 'https://user@inbox.example/')).toBe('target');
    expect(base('("@authority")', [], '/relative')).toBe('target');
    expect(base('("@authority")', [], 'https://in box.example/')).toBe('target');
    expect(base('("@authority")', [], 'https://inbox.example:99999/')).toBe('target');
    expect(base('("@method")', [], 'not a url')).toBeUndefined();
});

test('a component is one RFC 9421 derives, or a field by a lower-case token', () => {
    const kind = (input: string) => kindOf(() => presented(input));
    for (const input of [
        '("@request-target")',
        '("@query-param";name="a")',
        '("Accept")',
        '("")',
        '("@method";key="a")',
        '("dict";key="a";bs)',
        '("dict";bs=?0)',
        '("dict";sf)',
        '("@status";req)',
        '(accept)',
    ]) {
        expect(kind(input), input).toBe('component');
    }
    expect(kind('("@status")')).toBeUndefined();
    expect(kind('("dict";req;key="a")')).toBeUndefined();
    for (const input of [
        '();created="1"',
        '();expires=1.5',
        '();keyid=k',
        '();alg=1',
        '();nonce=?1',
        '();tag=:AQ==:',
        '();created=253402207201',
    ]) {
        expect(kind(input), input).toBe('parameter');
    }
    expect(kind('();created=253402207200;other=:AQ==:')).toBeUndefined();
    expect(presented('();created=1;expires=2').input.created()).toBe(1);
    expect(presented('();expires=2').input.expires()).toBe(2);
    expect(presented('();alg="ed25519"').input.alg()).toBe('ed25519');
});

test('a signature is found under its label, in two fields read whole within their bytes', () => {
    const find = (headers: [string, string][], most = 8192) =>
        kindOf(() => message.Presented.find(headers, 'sig', most));
    expect(find([])).toBe('unsigned');
    expect(find([['Signature-Input', 'sig=()']])).toBe('unsigned');
    expect(
        find([
            ['Signature-Input', 'other=()'],
            ['Signature', 'sig=:AQ==:'],
        ]),
    ).toBe('unsigned');
    expect(
        find([
            ['Signature-Input', 'sig=1'],
            ['Signature', 'sig=:AQ==:'],
        ]),
    ).toBe('unsigned');
    expect(
        find([
            ['Signature-Input', 'sig=('],
            ['Signature', 'sig=:AQ==:'],
        ]),
    ).toBe('malformed');
    expect(
        find([
            ['Signature-Input', 'sig=()'],
            ['Signature', 'sig="AQ=="'],
        ]),
    ).toBe('no_signature');
    expect(
        find([
            ['Signature-Input', 'sig=()'],
            ['Signature', 'other=:AQ==:'],
        ]),
    ).toBe('no_signature');
    expect(
        find([
            ['Signature-Input', 'sig=()'],
            ['Signature', 'sig=(:AQ==:)'],
        ]),
    ).toBe('no_signature');
    expect(
        find([
            ['Signature-Input', 'sig=()'],
            ['Signature', 'sig=:AQ'],
        ]),
    ).toBe('malformed');
    const lines: [string, string][] = [
        ['Signature-Input', 'a=()'],
        ['Signature-Input', 'sig=()'],
        ['Signature', 'sig=:AQ==:'],
    ];
    expect(find(lines)).toBeUndefined();
    // The lines are joined by `, `, which counts.
    expect(find(lines, 'a=(), sig=()'.length)).toBeUndefined();
    expect(find(lines, 'a=(), sig=()'.length - 1)).toBe('too_long');
    expect(message.firstLabel(lines, 12)).toBe('a');
    expect(message.firstLabel(lines, 11)).toBeUndefined();
    expect(message.firstLabel([['Signature-Input', 'x=1, y=()']], 64)).toBe('y');
    expect(message.firstLabel([['Signature-Input', 'x=(']], 64)).toBeUndefined();
    expect(message.firstLabel([['Signature-Input', 'x=1']], 64)).toBeUndefined();
});

test('a signature meets what is demanded of it, the first demand it fails named', () => {
    const shown = presented('("@method" "content-digest");created=1000;expires=2000');
    const demands = (more: Partial<message.Demands> = {}): message.Demands => ({
        components: [{ name: '@method' }, { name: 'content-digest' }],
        created: true,
        expires: true,
        skew: 10,
        ...more,
    });
    const meets = (more: Partial<message.Demands>, now: number) =>
        kindOf(() => {
            shown.meets(demands(more), now);
        });
    expect(meets({}, 1500)).toBeUndefined();
    expect(meets({ components: [{ name: '@method', requested: true }] }, 1500)).toBe('uncovered');
    expect(meets({ components: [{ name: 'content-digest', bytes: true }] }, 1500)).toBe(
        'uncovered',
    );
    expect(meets({ components: [{ name: 'content-digest', key: 'sha-256' }] }, 1500)).toBe(
        'uncovered',
    );
    expect(meets({}, 990)).toBeUndefined();
    expect(meets({}, 989)).toBe('early');
    expect(meets({}, 2010)).toBeUndefined();
    expect(meets({}, 2011)).toBe('expired');
    const bare = presented('("@method")');
    expect(
        kindOf(() => {
            bare.meets(demands({ components: [] }), 0);
        }),
    ).toBe('undated');
    expect(
        kindOf(() => {
            bare.meets(demands({ components: [], created: false }), 0);
        }),
    ).toBe('unexpiring');
    expect(
        kindOf(() => {
            bare.meets(demands({ components: [], created: false, expires: false }), 0);
        }),
    ).toBeUndefined();
});

test('the fields a signature travels in are written as RFC 9651 writes them', () => {
    const input = new message.Input(
        [
            { name: '@method' },
            { name: 'dict', key: 'a' },
            { name: 'x', bytes: true },
            { name: '@path', requested: true },
        ],
        new Map<string, Bare>([
            ['created', { kind: 'integer', value: -5 }],
            ['d', { kind: 'decimal', thousandths: -1500 }],
            ['e', { kind: 'decimal', thousandths: 2 }],
            ['f', { kind: 'decimal', thousandths: 3000 }],
            ['t', { kind: 'token', value: 'a:b/c' }],
            ['b', { kind: 'bytes', value: new Uint8Array([1, 2]) }],
            ['y', { kind: 'boolean', value: true }],
            ['n', { kind: 'boolean', value: false }],
            ['at', { kind: 'date', value: 7 }],
            ['s', { kind: 'display', value: 'é%"\n' }],
        ]),
    );
    expect(input.covers({ name: 'dict', key: 'a' })).toBe(true);
    expect(input.covers({ name: 'dict' })).toBe(false);
    const params =
        '("@method" "dict";key="a" "x";bs "@path";req);created=-5;d=-1.5;e=0.002;f=3.0;t=a:b/c;b=:AQI=:;y;n=?0;at=@7;s=%"%c3%a9%25%22%0a"';
    expect(input.params()).toBe(params);
    expect(input.fields('sig1', new Uint8Array([255]))).toEqual([`sig1=${params}`, 'sig1=:/w==:']);
    expect(kindOf(() => input.fields('Sig', new Uint8Array()))).toBe('unwritable');
    const unwritable = (bare: object) =>
        kindOf(() => new message.Input([], new Map([['p', bare as never]])).params());
    expect(unwritable({ kind: 'integer', value: 1_000_000_000_000_000 })).toBe('unwritable');
    expect(unwritable({ kind: 'integer', value: 999_999_999_999_999 })).toBeUndefined();
    expect(unwritable({ kind: 'token', value: '1a' })).toBe('unwritable');
    expect(unwritable({ kind: 'string', value: 'tab\t' })).toBe('unwritable');
    expect(
        kindOf(() =>
            new message.Input(
                [],
                new Map<string, Bare>([['P', { kind: 'integer', value: 1 }]]),
            ).params(),
        ),
    ).toBe('unwritable');
    expect(kindOf(() => new message.Input([{ name: 'é' }], new Map()).params())).toBe('unwritable');
    expect(
        message.combined(
            [
                ['A', ' x '],
                ['a', 'y\n z'],
            ],
            'a',
        ),
    ).toBe('x, y z');
    expect(message.combined([], 'a')).toBeUndefined();
    expect(message.SIGNATURE_INPUT).toBe('signature-input');
});

test('a member of a dictionary is signed as it is written again, whatever it holds', () => {
    const line = (dict: string): string => {
        const read = presented('("dict";key="a")').base(target([['Dict', dict]]));
        return String(read.split('\n')[0]);
    };
    expect(line('a, b=2')).toBe('"dict";key="a": ?1');
    expect(line('a=(1 2);x')).toBe('"dict";key="a": (1 2);x');
    expect(line('a=%"is%c3%a9"')).toBe('"dict";key="a": %"is%c3%a9"');
    expect(kindOf(() => line('b=2'))).toBe('missing');
    expect(kindOf(() => presented('("dict";key="a")').base(target([])))).toBe('missing');
    // The platform drops a tab from a host, where the host parser refuses it.
    expect(
        kindOf(() => presented('("@authority")').base(target([], 'https://a\tb.example/'))),
    ).toBe('target');
});

test('an inbox asks of an RFC 9421 signature what it is told to cover of a body by either digest', async () => {
    const key = await signingJwk(Secret.of(JWK));
    const inbox = new Inbox('inbox.example');
    const plain = httpRequest({
        method: 'POST',
        url: SecretText.of('https://inbox.example/inbox'),
        body: FOLLOW,
    });
    const untyped = await outbox.signMessage(plain, KEY, key, clock);
    expect(untyped.headers[1]?.[1].expose()).toContain(
        '("@method" "@target-uri" "content-digest")',
    );
    expect((await inbox.check(received(untyped), clock)).keyId()).toBe(KEY);
    // A signature that covers `Digest` alone is held to that one, which this delivery lacks.
    const digested = withField(
        received(untyped),
        'Signature-Input',
        `sig1=("@method" "@target-uri" "digest");created=${String(SECONDS)};keyid="${KEY}"`,
    );
    await expect(inbox.check(digested, clock)).rejects.toMatchObject({ kind: 'missing' });
    const fetched = await outbox.signMessage(
        httpRequest({ method: 'GET', url: SecretText.of('https://inbox.example/inbox') }),
        KEY,
        key,
        clock,
    );
    expect((await inbox.check({ ...received(fetched), method: 'GET' }, clock)).keyId()).toBe(KEY);
});
