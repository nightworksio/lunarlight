// The public calls, which the wasm module answers where it was given one that carries openid at this
// package's version, and the package's own code otherwise. The two answer the same.

import { nameOf } from '@nightworksio/lunarlight-crypto';
import {
    type Detail,
    type Exports,
    type RequireWasm,
    type UseWasm,
    type WhyNot,
    handoff,
    through,
} from '@nightworksio/lunarlight-handoff';

import { handedAt } from './clock.ts';
import { KINDS, Refused, TIMING_NAMES } from './refused.ts';
import {
    IdToken,
    type IdTokenCheck,
    type IdTokenScreen,
    type ScreenedIdToken,
    checkIdToken as ownCheck,
    rulesOf,
    screenIdToken as ownScreen,
} from './rules.ts';

/**
 * The version of this package. A module is used only where it carries openid at this version,
 * since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

/**
 * What this package asks of the module. Each request is JSON, and every credential it carries, the
 * token and what was issued with it, is handed beside it in `secrets`, the request naming each by
 * its place there: the module holds it as a secret from there, and no credential is written into
 * JSON.
 */
interface Module extends Exports {
    readonly openidCheck: (request: string, secrets: string[]) => Checked;
    readonly openidScreen: (request: string, secrets: string[]) => string;
}

/**
 * A token a module checked, which says what it carries when asked: what it says as JSON,
 * `{ "issuer", "subject" }`, each claim by its name, which token it is, and the last instant it is
 * accepted, in milliseconds since 1970.
 */
export interface Checked {
    said(): string;
    claim(name: string): string | undefined;
    id(): string;
    until(): number;
}

const taken = handoff<Module>('openid', VERSION, ['openidCheck', 'openidScreen']);

/**
 * Makes {@link checkIdToken} and {@link screenIdToken} use the wasm module from now on, where it
 * carries openid at this package's version, and answers whether they do.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without
 * openid, of another version or broken off is refused, and the package's own code is used, which
 * answers the same: {@link whyNot} says which of those it was. The call made last decides, whichever
 * settles first, and one that is refused puts the package's own code back. With `required`, it is
 * {@link requireWasm}.
 */
export const useWasm: UseWasm = taken.useWasm;

/**
 * Takes a module as {@link useWasm} does, and from now on requires one: where it is refused, this
 * rejects with a `ModuleRequired`, and so does every later call that finds none in use, so that the
 * package's own code never answers in the module's place, for as long as the package is loaded.
 */
export const requireWasm: RequireWasm = taken.requireWasm;

/** Why no module answers, in words for a log, or nothing where one does. */
export const whyNot: WhyNot = taken.whyNot;

/**
 * The ID token `check` presents, where one of its keys signed it and it says what its rules ask.
 *
 * A token says who presented it, and nothing of what came with it. Its id is `openid:` and the
 * SHA-256 of what it signs, in hex, which a caller that takes a token once keeps until it expires.
 *
 * @throws {@link Refused}, which says why the token is refused, and `TypeError` where its rules
 * cannot be read.
 */
export async function checkIdToken(check: IdTokenCheck): Promise<IdToken> {
    const asked = taken.module();
    if (asked === undefined) {
        return ownCheck(check);
    }
    const secrets: string[] = [];
    const request = {
        ...stated(check, secrets),
        // Keys that are not there are none, which is what JSON says with `null`.
        jwks: check.jwks ?? null,
    };
    return tokenOf(
        asked,
        through(asked, () => asked.openidCheck(JSON.stringify(request), secrets), refusal),
    );
}

/**
 * The token `screen` presents held to its rules with no key: its form, a critical member of its
 * header, its algorithm, its issuer, its audience and authorized party, and its times. It answers
 * which keys check it, and {@link checkIdToken} then checks the whole token, its signature first.
 *
 * Nothing here is proven. It refuses a token that cannot pass before keys are fetched or a store
 * is read for it, and so it tells whoever presents a token which of these rules it passes, forged
 * or not. It never asks the nonce, which it would tell, how long ago the user signed in, or the
 * claims' patterns.
 *
 * @throws {@link Refused}, in the order `checkIdToken` asks the same, and `TypeError` where its
 * rules cannot be read.
 */
export function screenIdToken(screen: IdTokenScreen): ScreenedIdToken {
    const asked = taken.module();
    if (asked === undefined) {
        return ownScreen(screen);
    }
    const secrets: string[] = [];
    const request = stated(screen, secrets);
    const written = through(
        asked,
        () => asked.openidScreen(JSON.stringify(request), secrets),
        refusal,
    );
    const screened = JSON.parse(written) as {
        readonly issuer: string;
        readonly key_id: string | null;
    };
    // A token that names no key is written with a key of null.
    return { issuer: screened.issuer, keyId: screened.key_id ?? undefined };
}

/**
 * What a check or a screen of `given` hands the module, but the keys: the token, and what it is
 * held to that was issued with it, each added to `secrets` and named by its place, and the time its
 * clock tells, read once, as the request is made. Rules that cannot be read are refused as the
 * package's own code refuses them.
 */
function stated(given: IdTokenScreen, secrets: string[]): object {
    const rules = rulesOf(given);
    const lent = (value: string | undefined): number | undefined =>
        value === undefined ? undefined : secrets.push(value) - 1;
    return {
        token: lent(given.token.expose()),
        issuers: rules.issuers,
        audiences: rules.audiences,
        profile: rules.profile,
        party: rules.party,
        nonce: lent(rules.nonce),
        access_token: lent(rules.accessToken?.expose()),
        code: lent(rules.code?.expose()),
        require_hashes: rules.requireHashes,
        algorithms: rules.algorithms.map((algorithm) => nameOf(algorithm)),
        leeway: rules.leeway,
        max_age: rules.maxAge,
        lifetime: rules.lifetime,
        fewest_rsa_bits: rules.fewestRsaBits,
        claims: Object.fromEntries(rules.claims),
        now: handedAt(given.clock.now()),
    };
}

/**
 * The token `checked`, which the module `asked` gave, as the package's own {@link IdToken}: a token
 * of the Bot Framework that the webhook package hands its module is one too. What it says is asked
 * of the module as long as the token is held, and is a fault once the module broke off.
 */
export function tokenOf(asked: Exports, checked: Checked): IdToken {
    const told = <T>(call: () => T): T => through(asked, call, refusal);
    const said = JSON.parse(told(() => checked.said())) as {
        readonly issuer: string;
        readonly subject: string | null;
    };
    return new IdToken(
        said.issuer,
        // A bearer token that names no one is written with a subject of null.
        said.subject ?? undefined,
        (name) => told(() => checked.claim(name)) ?? undefined,
        told(() => checked.id()),
        new Date(told(() => checked.until())),
    );
}

/**
 * The refusal of the package's own code for the module's of `kind`, built from its detail: what it
 * is about, as `what`, and which time is not accepted, as `timing`. A kind that is none of the
 * package's is no refusal of it.
 */
function refusal(kind: string, _said: string, detail: Detail): Refused | undefined {
    const known = KINDS.find((one) => one === kind);
    const timing = TIMING_NAMES.find((one) => one === detail['timing']);
    return known === undefined ? undefined : new Refused(known, detail['what'], timing);
}
