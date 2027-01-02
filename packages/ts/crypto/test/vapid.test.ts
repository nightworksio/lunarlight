import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { Secret, SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    type Algorithm,
    Claims,
    Compact,
    Jwk,
    KeyError,
    PrivateKey,
    type SharedKey,
    Subject,
    VAPID_HEADER,
    VAPID_LIFETIME,
    VAPID_MOST_AUDIENCE_BYTES,
    VAPID_MOST_LIFETIME,
    VAPID_MOST_SUBJECT_BYTES,
    VapidError,
    VapidKey,
    vapidAuthorization,
    vapidToken,
} from '../src/index.ts';
import { base64url, fromBase64url } from '@nightworksio/lunarlight-encoding';

/** The public point of RFC 7515 A.3's key, in base64url. */
const POINT =
    'BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0';
/** Its private scalar, in base64url. */
const SCALAR = 'jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI';
/** The receiver's key of RFC 8291's section 5, a point that is not the scalar's. */
const OTHER =
    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';
/** The time 12 hours before the `exp` of RFC 8292's example. */
const NOW = new Date('2016-01-22T16:36:08Z');

function key(): VapidKey {
    return VapidKey.fromBase64url(POINT, Secret.named('vapid', SCALAR));
}

/** What `make` throws, by its kind and the secret it names, or what it answers. */
function why(make: () => unknown): unknown {
    try {
        return make();
    } catch (error) {
        if (error instanceof KeyError) {
            return [error.kind, error.secretName];
        }
        if (error instanceof VapidError) {
            return error.kind;
        }
        throw error;
    }
}

/** The key on P-256 as SEC1 writes it, its curve named, its point left out where `point` is false. */
function sec1(point: boolean): PrivateKey {
    const body = [
        0x02,
        0x01,
        0x01,
        0x04,
        0x20,
        ...(fromBase64url(SCALAR) ?? []),
        ...[0xa0, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07],
        ...(point ? [0xa1, 0x44, 0x03, 0x42, 0x00, ...(fromBase64url(POINT) ?? [])] : []),
    ];
    return PrivateKey.fromSec1(SecretBytes.of(Uint8Array.from([0x30, body.length, ...body])));
}

test('the bounds are the crate’s', () => {
    expect(tables('crypto')).toMatchObject({
        VAPID_LIFETIME_SECONDS: VAPID_LIFETIME,
        VAPID_MOST_LIFETIME_SECONDS: VAPID_MOST_LIFETIME,
        VAPID_MOST_SUBJECT_BYTES,
        VAPID_MOST_AUDIENCE_BYTES,
    });
});

test('a key is read from the pair and from a key that carries its point', () => {
    const pair = key();
    expect(pair.applicationServerKey()).toBe(POINT);
    expect(pair.private().kind()).toBe('ec_p256');
    expect(pair.name()).toBe('vapid');
    expect(VapidKey.of(sec1(true)).applicationServerKey()).toBe(POINT);
    expect(VapidKey.of(pair.private()).public().equals(pair.public())).toBe(true);
    expect(base64url(pair.private().ecPoint() ?? new Uint8Array())).toBe(POINT);
});

test('a key made of a bound private key is bound to the same hosts', () => {
    const der = new SecretBytes(key().private().exposePkcs8(), 'vapid');
    const bound = VapidKey.of(PrivateKey.fromPkcs8(der.onlyTo(['push.example'])));
    expect(bound.bound()?.hosts().map(String)).toEqual(['push.example']);
    expect(bound.applicationServerKey()).toBe(POINT);
    expect(VapidKey.of(PrivateKey.fromPkcs8(der)).bound()).toBeUndefined();
    expect(key().bound()).toBeUndefined();
});

test('a key off P-256 or without its point is no VAPID key', async () => {
    expect(why(() => VapidKey.of(sec1(false)))).toBe('unpaired');
    expect(sec1(false).ecPoint()).toBeUndefined();
    const ed25519 = Jwk.readSecret(
        Secret.of(
            '{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo",' +
                '"d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A"}',
        ),
    ).private();
    expect(ed25519?.ecPoint()).toBeUndefined();
    expect(why(() => VapidKey.of(ed25519 ?? sec1(true)))).toBe('curve');
    const made = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-384' }, true, [
        'sign',
    ]);
    const der = new Uint8Array(await crypto.subtle.exportKey('pkcs8', made.privateKey));
    const p384 = PrivateKey.fromPkcs8(SecretBytes.of(der));
    expect(why(() => VapidKey.of(p384))).toBe('curve');
    expect(p384.ecPoint()).toBeDefined();
});

test('a pair that is none is refused, naming the secret where it is the scalar', () => {
    const pair = (point: string, scalar: string) =>
        why(() => VapidKey.fromBase64url(point, Secret.named('vapid', scalar)));
    const short = base64url((fromBase64url(POINT) ?? new Uint8Array()).slice(0, -1));
    expect(pair(`${POINT}=`, SCALAR)).toEqual(['encoding', undefined]);
    expect(pair(short, SCALAR)).toEqual(['invalid', undefined]);
    expect(pair(base64url(Uint8Array.of(0x02, ...new Uint8Array(32).fill(1))), SCALAR)).toEqual([
        'unsupported',
        undefined,
    ]);
    expect(pair(POINT, `${SCALAR}!`)).toEqual(['encoding', 'vapid']);
    expect(pair(POINT, base64url(new Uint8Array(31).fill(1)))).toEqual(['invalid', 'vapid']);
    expect(pair(POINT, base64url(new Uint8Array(33).fill(1)))).toEqual(['invalid', 'vapid']);
    // Halves that differ are held as they are given: the implementation that signs refuses them.
    expect(VapidKey.fromBase64url(OTHER, Secret.of(SCALAR)).applicationServerKey()).toBe(OTHER);
});

test('a key shows the private key’s secret and never its bytes', () => {
    const pair = key();
    for (const shown of [String(pair), JSON.stringify(pair), inspect(pair)]) {
        expect(shown).toContain('vapid');
        expect(shown).not.toContain(SCALAR);
    }
    expect(pair.redacted()).toBe(pair.private().redacted());
});

test('a contact is a mailbox or a site', () => {
    const longest = `mailto:${'a'.repeat(VAPID_MOST_SUBJECT_BYTES - 7 - 12)}@example.com`;
    expect(longest).toHaveLength(VAPID_MOST_SUBJECT_BYTES);
    for (const text of [
        'mailto:push@example.com',
        'mailto:a@b',
        'https://example.com',
        'https://example.com/contact?x=1',
        'https://[::1]:8443',
        longest,
    ]) {
        expect(Subject.of(text).text()).toBe(text);
    }
    for (const text of [
        '',
        'push@example.com',
        'mailto:',
        'mailto:@example.com',
        'mailto:push@',
        'mailto:push',
        'MAILTO:push@example.com',
        'http://example.com',
        'https://',
        'https:///contact',
        'https://user@example.com',
        'https://example.com/a b',
        'mailto:püsh@example.com',
        'mailto:"push"@example.com',
        `${longest}m`,
    ]) {
        expect(why(() => Subject.of(text))).toBe('subject');
    }
});

test('the claims are RFC 8292’s and last within a day', () => {
    const subject = Subject.of('mailto:push@example.com');
    const claims = Claims.of('https://push.example.net', subject, NOW);
    expect(claims.audience()).toBe('https://push.example.net');
    expect(claims.expires()).toBe(1453523768);
    expect(claims.subject()).toBe(subject);
    expect(claims.payload()).toBe(
        '{"aud":"https://push.example.net","exp":1453523768,"sub":"mailto:push@example.com"}',
    );
    const lasting = (lifetime: number) =>
        why(() => Claims.of('https://push.example.net', subject, NOW, lifetime).expires());
    expect(lasting(1)).toBe(1453480569);
    expect(lasting(1.9)).toBe(1453480569);
    expect(lasting(VAPID_MOST_LIFETIME)).toBe(1453480568 + VAPID_MOST_LIFETIME);
    for (const lifetime of [0, 0.5, -1, VAPID_MOST_LIFETIME + 0.5, Number.NaN]) {
        expect(lasting(lifetime)).toBe('lifetime');
    }
    const within = new Date('2016-01-22T16:36:08.999Z');
    expect(Claims.of('https://push.example.net', subject, within).expires()).toBe(1453523768);
    const before = new Date('1969-12-31T23:59:59.500Z');
    expect(Claims.of('https://push.example.net', subject, before, 60).expires()).toBe(-1 + 60);
    expect(() => Claims.of('https://push.example.net', subject, new Date(Number.NaN))).toThrow(
        new RangeError('a token is made at a time a clock reads, not at an invalid date'),
    );
});

test('the audience is an origin', () => {
    const subject = Subject.of('mailto:push@example.com');
    const longest = `https://${'a'.repeat(VAPID_MOST_AUDIENCE_BYTES - 16)}.example`;
    expect(longest).toHaveLength(VAPID_MOST_AUDIENCE_BYTES);
    for (const origin of [
        'https://push.example.net',
        'https://push.example.net:8443',
        'https://[::1]',
        longest,
    ]) {
        expect(Claims.of(origin, subject, NOW).audience()).toBe(origin);
    }
    for (const audience of [
        '',
        'push.example.net',
        'http://push.example.net',
        'https://',
        'https://push.example.net/',
        'https://push.example.net/push/abc',
        'https://push.example.net?a',
        'https://push.example.net#a',
        'https://user@push.example.net',
        'https://push example.net',
        `${longest}a`,
    ]) {
        expect(why(() => Claims.of(audience, subject, NOW, 0))).toBe('audience');
    }
});

test('a token is signed with ES256 and carried with the key', async () => {
    const pair = key();
    const claims = Claims.of(
        'https://push.example.net',
        Subject.of('mailto:push@example.com'),
        NOW,
    );
    const asked: [Algorithm, SharedKey | PrivateKey][] = [];
    const signer = (algorithm: Algorithm, with_: SharedKey | PrivateKey, message: Uint8Array) => {
        asked.push([algorithm, with_]);
        return Promise.resolve(Uint8Array.from([...utf8('signed:'), ...message]));
    };
    const token = await vapidToken(signer, pair, claims);
    expect(asked).toEqual([['EcdsaP256Sha256', pair.private()]]);
    const read = Compact.read(token.expose());
    expect(new TextDecoder().decode(read.payload())).toBe(claims.payload());
    const [header] = token.expose().split('.');
    expect(new TextDecoder().decode(fromBase64url(header ?? ''))).toBe(VAPID_HEADER);
    expect(new TextDecoder().decode(read.signature())).toBe(`signed:${read.signingInput()}`);
    const authorization = vapidAuthorization(token, pair);
    expect(authorization.expose()).toBe(`vapid t=${token.expose()}, k=${POINT}`);
    expect(authorization.redacted()).toBe(`vapid t=[REDACTED], k=${POINT}`);
    expect(String(authorization)).not.toContain(token.expose());
});

test('each refusal says why', () => {
    for (const [kind, says] of [
        ['curve', 'not an EC key on P-256'],
        ['unpaired', 'no public half'],
        ['subject', 'at most 512 bytes'],
        ['audience', 'https origin of at most 512 bytes'],
        ['lifetime', 'at most 24 hours'],
    ] as const) {
        const error = new VapidError(kind);
        expect(error.kind).toBe(kind);
        expect(error.name).toBe('VapidError');
        expect(error.message).toContain(says);
        expect(error.said.id).toBe(`crypto.vapid.${kind}`);
        expect(error).toBeInstanceOf(TypeError);
    }
});
