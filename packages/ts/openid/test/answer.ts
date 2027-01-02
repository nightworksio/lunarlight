import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type Algorithm, fromJws } from '@nightworksio/lunarlight-crypto';
import { Secret } from '@nightworksio/lunarlight-secret';

import {
    type Fields,
    type Places,
    fields,
    list,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import { type IdToken, type IdTokenScreen, checkIdToken, screenIdToken } from '../src/index.ts';

/** What a vector states of a token, beside when it is checked: the input of a vector of `check/`. */
export const STATED: readonly string[] = [
    'token',
    'jwks',
    'issuers',
    'audiences',
    'profile',
    'party',
    'nonce',
    'access_token',
    'code',
    'require_hashes',
    'algorithms',
    'leeway',
    'max_age',
    'lifetime',
    'fewest_rsa_bits',
    'claims',
    'screen',
];

/** The places a refusal names beside its kind: which time is not accepted. */
export const places: Places = placesNamed('timing');

/** What this package answers for the `input` of a vector: the id of the token it accepts. */
export async function answer(input: Fields): Promise<unknown> {
    const { now, ...stated } = fields(input, ['now', ...STATED]);
    const token = await presented(stated, new Date(text(now)));
    return { id: token.id };
}

/**
 * The token `stated` presents, held at `now` to the rules it states: screened first, with no key,
 * where it asks, and refused by the screen where it would be.
 */
export async function presented(stated: Fields, now: Date): Promise<IdToken> {
    const given = fields(stated, STATED);
    const seconds = (value: unknown) => (value === undefined ? undefined : Number(value));
    const profile = optional(given['profile']);
    const rules: IdTokenScreen = {
        token: Secret.of(text(given['token'])),
        clock: new StoppedClock(now),
        profile: profile === undefined ? undefined : (profile as 'id_token' | 'jwt'),
        issuers: list(given['issuers']).map(text),
        audiences: list(given['audiences']).map(text),
        party: optional(given['party']),
        nonce: optional(given['nonce']),
        accessToken: secretOf(given['access_token']),
        code: secretOf(given['code']),
        requireHashes: given['require_hashes'] as boolean | undefined,
        algorithms:
            given['algorithms'] === undefined
                ? undefined
                : list(given['algorithms']).map(
                      (name): Algorithm => fromJws(text(name)) ?? (text(name) as Algorithm),
                  ),
        leeway: seconds(given['leeway']),
        maxAge: seconds(given['max_age']),
        lifetime: seconds(given['lifetime']),
        fewestRsaBits: seconds(given['fewest_rsa_bits']),
        claims:
            given['claims'] === undefined
                ? undefined
                : Object.fromEntries(
                      Object.entries(fields(given['claims'])).map(([name, pattern]) => [
                          name,
                          text(pattern),
                      ]),
                  ),
    };
    if (given['screen'] === true) {
        screenIdToken(rules);
    }
    return checkIdToken({ ...rules, jwks: given['jwks'] });
}

/** The text `value` is, held as a secret, or nothing where it is absent. */
function secretOf(value: unknown): Secret | undefined {
    const given = optional(value);
    return given === undefined ? undefined : Secret.of(given);
}
