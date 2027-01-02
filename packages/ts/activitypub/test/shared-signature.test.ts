// The vectors of `vectors/signature/` this package answers: a delivery's draft signature and its
// digests are read, demanded of, checked and written here as the `signature` component does it, so
// they are held to its own vectors and not to those of a delivery alone.
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import { Jwk } from '@nightworksio/lunarlight-crypto';
import { Secret } from '@nightworksio/lunarlight-secret';
import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { type Fields, type Vector, failures, fields, kinded } from '../../tools/vectors.ts';
import {
    BOUNDS,
    type Bounds,
    Presented,
    type Target,
    header,
    signed,
    signingString,
} from '../src/cavage.ts';
import {
    type Hash,
    checkContentDigest,
    checkDigest,
    contentDigestField,
    digestField,
} from '../src/digest.ts';
import { ActivityPubError, type Unnamed } from '../src/error.ts';
import { PublicKey, sign, signingJwk } from '../src/keys.ts';

/** What a receiver of the crate's allows where it is told nothing: a minute's skew, and five old. */
const SKEW = 60;
const LONGEST = 300;

/**
 * The vectors of the kinds below that ask what a delivery never does, by why: a header names the
 * algorithm it is signed with and covers no time of its own, its names are this package's, and a key
 * is used by the algorithm of its kind alone, which no shared secret has.
 */
const ASIDE: readonly string[] = [
    // A header that says when it was made, or names no algorithm.
    'cavage/header/created-and-expires.json',
    'cavage/header/no-algorithm.json',
    'cavage/sign/ed25519-with-created.json',
    // Names a caller chose, which are told to be none as the signing string is made.
    'cavage/header/refused/a-name-in-parentheses-no-one-knows.json',
    'cavage/header/refused/a-name-with-a-space.json',
    'cavage/header/refused/no-names.json',
    // An algorithm told apart from the key.
    'cavage/sign/hmac-sha256.json',
    'cavage/sign/refused/a-key-of-another-kind.json',
    'cavage/sign/refused/a-name-that-says-another-algorithm.json',
    'cavage/verify/a-key-of-another-kind.json',
    'cavage/verify/a-name-that-says-another-algorithm.json',
    'cavage/verify/hmac-sha256-by-another-secret.json',
    'cavage/verify/hmac-sha256.json',
    'cavage/verify/hs2019-and-the-key-is-used-otherwise.json',
    'cavage/verify/rsa-pss-sha512-under-hs2019.json',
];

/** The signature a request carries, its demands met where a vector holds it to some. */
function presented(input: Fields): unknown {
    const request = input['request'] as Target;
    const shown = Presented.find(request.headers, {
        ...BOUNDS,
        ...(input['bounds'] as Partial<Bounds> | undefined),
    });
    if (input['demands'] !== undefined) {
        const {
            covered,
            skew = SKEW,
            longest = LONGEST,
        } = input['demands'] as { covered: string[]; skew?: number; longest?: number };
        shown.meets(covered, skew * 1000, longest * 1000, request, Number(input['now']) * 1000);
    }
    return {
        key_id: shown.keyId,
        algorithm: shown.algorithm ?? null,
        covered: shown.covered,
        signature: base64(shown.signature),
        string: shown.signingString(request),
    };
}

/** Whether the signature a request carries holds, met by demands it could not lack. */
async function verified(input: Fields): Promise<true> {
    const request = input['request'] as Target;
    const shown = Presented.find(request.headers, BOUNDS);
    const met = shown.meets([], Infinity, Infinity, request, 0);
    const pem = Jwk.read(JSON.stringify(input['key'])).public()?.toPem() ?? '';
    const key = PublicKey.fromPem(pem);
    await met.verify((message, signature) => key.verifies(message, signature), request);
    return true;
}

/** What a header that is begun as `input` says holds before its signature is made. */
function begun(input: Fields): string {
    // A refusal is the same whatever the algorithm, which a vector of one may leave out.
    const { key_id, algorithm = 'hs2019', covered } = input;
    return header(String(key_id), algorithm as 'hs2019', covered as string[]);
}

async function made(input: Fields): Promise<string> {
    const key = await signingJwk(Secret.of(JSON.stringify(input['key'])));
    const head = begun(input);
    const { algorithm, covered, request } = input;
    const string = signingString(covered as string[], algorithm as 'hs2019', request as Target);
    return signed(head, await sign(key, string));
}

/** Nothing where a digest names its body, and its refusal thrown where it does not. */
async function checked(wrong: Promise<Unnamed | undefined>): Promise<null> {
    const why = await wrong;
    if (why !== undefined) {
        throw ActivityPubError.signature(why.reason.replace('digest_', ''), why.message);
    }
    return null;
}

/** What this package answers a vector of each kind, by the directories it is in. */
const ANSWERS: Readonly<Record<string, (input: Fields) => unknown>> = {
    'cavage/presented': presented,
    'cavage/header': (input) =>
        signed(begun(input), fromBase64(String(input['signature'])) ?? new Uint8Array()),
    'cavage/sign': made,
    'cavage/verify': verified,
    'cavage/digest/check': ({ field, body, most }) =>
        checked(checkDigest(String(field), utf8(String(body)), Number(most))),
    'cavage/digest/write': ({ hash, body }) => digestField(hash as Hash, utf8(String(body))),
    'digest/check': ({ field, body, most }) =>
        checked(checkContentDigest(String(field), utf8(String(body)), Number(most))),
    'digest/write': ({ hash, body }) => contentDigestField(hash as Hash, utf8(String(body))),
};

/** How many directories name the kind of the vector at `path`. */
const depth = (path: string): number => (path.startsWith('cavage/digest/') ? 3 : 2);

/**
 * `vector`, expecting what this package says of it. A digest that is checked answers that it is the
 * body's and not by which algorithm, and a signature's times are told by what its demands refuse.
 */
function told({ path, input, expect: wanted }: Vector): Vector {
    const { ok } = wanted as { readonly ok?: unknown };
    if (ok !== undefined && String(input['kind']).endsWith('digest/check')) {
        return { path, input, expect: { ok: null } };
    }
    if (ok !== undefined && input['kind'] === 'cavage/presented') {
        const rest = Object.entries(fields(ok)).filter(
            ([name]) => name !== 'created' && name !== 'expires',
        );
        return { path, input, expect: { ok: Object.fromEntries(rest) } };
    }
    return { path, input, expect: wanted };
}

const VECTORS = kinded(vectorsOf('signature'), depth).filter(({ input }) =>
    Object.hasOwn(ANSWERS, String(input['kind'])),
);

test('every vector of a draft signature and of a digest is answered', async () => {
    const answered = VECTORS.filter(({ path }) => !ASIDE.includes(path)).map(told);
    expect(
        await failures(answered, ({ kind, ...input }) => ANSWERS[String(kind)]?.(input)),
    ).toEqual([]);
});

test('each kind has vectors, and each vector set aside is one', () => {
    expect(new Set(VECTORS.map(({ input }) => input['kind']))).toEqual(
        new Set(Object.keys(ANSWERS)),
    );
    const paths = VECTORS.map(({ path }) => path);
    expect(ASIDE.filter((path) => !paths.includes(path))).toEqual([]);
});
