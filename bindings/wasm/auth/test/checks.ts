// What `@nightworksio/lunarlight-auth` answers once it is built, read through the package as an
// application installs it: by its name, through its manifest's entry for the runtime. Each check is
// what a sign-in service asks of it. `packages/ts/tools/bundled.ts` runs them in Node and inside
// workerd, and reads this file against the package's declarations.

import * as auth from '@nightworksio/lunarlight-auth';

const {
    clock,
    crypto,
    encoding,
    requireModule,
    secret,
    session,
    shared,
    signing,
    token,
    webauthn,
    webhook,
} = auth;

/** A moment every check that reads a clock is stopped at. */
const AT = new Date(Date.UTC(2026, 0, 2, 3, 4, 5));
const stopped = new clock.StoppedClock(AT);

/** The names `of` holds, in the order of their code units, a space between them. */
const namesOf = (of: object): string =>
    Object.keys(of)
        .sort((one, other) => (one < other ? -1 : Number(one > other)))
        .join(' ');

/** Throws `what` where `held` is not so. */
function holds(held: boolean, what: string): void {
    if (!held) {
        throw new Error(what);
    }
}

/** An Ed25519 key of a seed every run makes the same. */
const seeded = (): auth.crypto.PrivateKey =>
    crypto.PrivateKey.ed25519(
        Uint8Array.from({ length: 32 }, (_, at) => at + 1),
        'CHECKED_KEY',
    );

/** `key`'s PKCS#8 as PEM, which webhook reads a sender's key from. */
function pemOf(key: auth.crypto.PrivateKey): auth.secret.Secret {
    const der = key.exposePkcs8();
    const body = btoa(String.fromCodePoint(...der));
    der.fill(0);
    return new secret.Secret(
        `-----BEGIN PRIVATE KEY-----\n${body}\n-----END PRIVATE KEY-----`,
        'CHECKED_KEY',
    );
}

/** Each check by what it shows; one that throws has failed, and says why. */
export const checks: Readonly<Record<string, () => Promise<void> | void>> = {
    'it exports what its README names'() {
        const names = namesOf(auth);
        holds(
            names ===
                'ENGINES ModuleRequired clock crypto encoding requireExports requireModule secret session shared signing token webauthn webhook whyNot',
            `it exports ${names}`,
        );
        holds(
            namesOf(signing) === 'publicOf sign verify',
            `signing holds ${Object.keys(signing).join(' ')}`,
        );
    },

    async 'the module is required of every package of sign-in'() {
        await requireModule();
        await requireModule();
        holds(
            auth.whyNot() === undefined,
            `a package has no module: ${JSON.stringify(auth.whyNot())}`,
        );
    },

    "a session's id is kept by its key, and a request of the site's own is told apart"() {
        const id = session.SessionId.draw();
        const key = id.key().toString();
        holds(key.startsWith('sha256:'), `the key is written ${key.slice(0, 7)}`);
        holds(
            session.SessionKey.of(id.expose()).toString() === key,
            'the id read back has another key',
        );
        const site = session.CrossSite.of(['https://example.org']);
        holds(
            site.check('POST', 'same-origin', 'https://example.org') === 'own',
            'the own origin is not own',
        );
        let refused = false;
        try {
            site.check('POST', 'cross-site', 'https://example.com');
        } catch (error) {
            refused = error instanceof session.SessionError;
        }
        holds(refused, "another site's request is taken");
    },

    async 'a one-time code holds for what it was minted for, and for nothing else'() {
        const key = crypto.SharedKey.fromText(
            new secret.Secret('a key of thirty-two characters!!', 'CODE_KEY'),
        );
        const codes = token.Codes.of(key).digits(6);
        const { code, kept } = await codes.mint('sign-in', 'user-1');
        const read = token.KeptCode.read(kept.toString());
        holds(
            await codes.holds(read, 'sign-in', 'user-1', code.expose()),
            'the code does not hold',
        );
        holds(
            !(await codes.holds(read, 'sign-in', 'user-2', code.expose())),
            'it holds for another',
        );
    },

    async 'a signed token is minted and read with the public half alone'() {
        const key = seeded();
        const half = await signing.publicOf(key);
        const minted = await token.Signing.ed25519('key-1', key).mint(stopped, {
            purpose: 'machine',
            lasts: 60,
            subject: 'worker-1',
        });
        const keys = token.Keys.none().ed25519('key-1', half);
        const read = await keys.read(stopped, minted.token.expose(), { purpose: 'machine' });
        holds(read.subject === 'worker-1', `the subject read is ${String(read.subject)}`);
        holds(read.hash().toString() === minted.hash.toString(), 'the token read has another hash');
        const refused = await keys
            .read(stopped, minted.token.expose(), { purpose: 'another' })
            .then(() => false)
            .catch((error: unknown) => error instanceof token.TokenError);
        holds(refused, 'a token of another purpose is read');
    },

    async "an authenticator app's code holds at its step, once"() {
        // RFC 6238's SHA-1 secret, "12345678901234567890", at its first test time, 59 seconds.
        const totp = token.Totp.fromBase32('GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ');
        const at = new clock.StoppedClock(new Date(59_000));
        const step = await totp.check(at, '287082', undefined);
        holds(step !== undefined, 'the code of RFC 6238 does not hold');
        holds((await totp.check(at, '287082', step)) === undefined, 'the code holds twice');
        holds(token.Totp.draw().base32().expose().length >= 32, 'a drawn secret is short');
    },

    'a passkey registration is begun'() {
        const party = webauthn.RelyingParty.of({
            id: 'example.org',
            name: 'Example',
            origins: ['https://example.org'],
            userVerification: 'required',
        });
        const begun = party.beginRegistration(AT, {
            id: shared.utf8('user-1'),
            name: 'user@example.org',
            displayName: 'User',
        });
        const options = JSON.parse(begun.options()) as {
            challenge?: unknown;
            rp?: { id?: unknown };
        };
        holds(typeof options.challenge === 'string', 'the options carry no challenge');
        holds(options.rp?.id === 'example.org', 'the options name another relying party');
        const again = webauthn.Ceremony.fromJson(begun.ceremony().toJson());
        holds(
            again.toJson() === begun.ceremony().toJson(),
            'the ceremony is not read back as written',
        );
    },

    async 'a request is signed with a key and checked with its public half'() {
        const key = seeded();
        const half = (await signing.publicOf(key)).material();
        holds(half.kind === 'ed25519', 'the public half is no Ed25519 key');
        const raw = half.kind === 'ed25519' ? btoa(String.fromCodePoint(...half.key)) : '';
        const body = shared.utf8('{"asked":"a thing"}');
        const headers = await webhook.sign(
            'standard_webhooks_asymmetric',
            new webhook.PrivateKey(pemOf(key), 'endpoint-1'),
            { body, at: AT, id: 'msg_checked' },
        );
        const delivery = { headers: [...headers], body, clock: stopped };
        const verified = await webhook.verify('standard_webhooks_asymmetric', {
            ...delivery,
            keys: [{ secret: new secret.Secret(`whpk_${raw}`, 'SENDER'), id: 'endpoint-1' }],
        });
        holds(verified.proof === 'signed', `the delivery is ${verified.proof}`);
        const refused = await webhook
            .verify('standard_webhooks_asymmetric', {
                ...delivery,
                body: shared.utf8('{"asked":"another"}'),
                keys: [{ secret: new secret.Secret(`whpk_${raw}`, 'SENDER'), id: 'endpoint-1' }],
            })
            .then(() => false)
            .catch((error: unknown) => error instanceof webhook.Refused);
        holds(refused, 'another body is verified');
    },

    async "a JWT is signed under RS256 through signing's ports, and its key published"() {
        const pair = await globalThis.crypto.subtle.generateKey(
            {
                name: 'RSASSA-PKCS1-v1_5',
                modulusLength: 2048,
                publicExponent: Uint8Array.of(1, 0, 1),
                hash: 'SHA-256',
            },
            true,
            ['sign', 'verify'],
        );
        const der = new Uint8Array(
            await globalThis.crypto.subtle.exportKey('pkcs8', pair.privateKey),
        );
        const key = crypto.PrivateKey.fromPkcs8(secret.SecretBytes.named('OIDC_KEY', der));
        const header = shared.utf8(crypto.jwtHeader('RsaPkcs1Sha256', 'key-1'));
        const payload = shared.utf8('{"iss":"https://example.org","sub":"user-1"}');
        const jwt = await crypto.sign(signing.sign, 'RsaPkcs1Sha256', key, header, payload);
        const [first, second, third, ...rest] = jwt.expose().split('.');
        holds(third !== undefined && rest.length === 0, 'the token is not three parts');
        const signature = encoding.fromBase64url(third ?? '');
        holds(signature !== undefined, 'the signature is not base64url');
        const half = await signing.publicOf(key);
        const held = await signing.verify(
            'RsaPkcs1Sha256',
            half,
            shared.utf8(`${first}.${second}`),
            signature ?? new Uint8Array(),
        );
        holds(held, 'the signature does not hold under the public half');
        const jwk = crypto.Jwk.publicOf(half);
        holds(jwk !== undefined, 'the public half has no JWK');
        const set = jwk === undefined ? '' : crypto.JwkSet.of([jwk.withId('key-1')]).toJson();
        holds(set.includes('"kid":"key-1"') && set.includes('"kty":"RSA"'), `the set is ${set}`);
        holds(
            String(jwt).includes('REDACTED') && !String(key).includes('BEGIN'),
            'a secret is shown',
        );
    },
};
