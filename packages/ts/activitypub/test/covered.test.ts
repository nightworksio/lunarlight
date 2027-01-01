// What an inbox demands an RFC 9421 signature covers and says, for the draft's names it is told, and
// the algorithms an actor's key may name.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type HttpRequest, exposedBody, httpRequest } from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Inbox, outbox, signingJwk } from '../src/index.ts';

const KEY = 'https://social.example/users/ana#main-key';
const NOW = new Date('2027-01-15T08:00:00Z');
const SECONDS = NOW.getTime() / 1000;
const clock = new StoppedClock(NOW);
const inbox = new Inbox('inbox.example');

/** A delivery signed by the Ed25519 key of RFC 8037. */
async function signed(): Promise<HttpRequest> {
    const jwk = {
        kty: 'OKP',
        crv: 'Ed25519',
        d: 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A',
        x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
    };
    const plain = httpRequest({
        method: 'POST',
        url: SecretText.of('https://inbox.example/inbox'),
        body: '{"type":"Follow"}',
    });
    return outbox.signMessage(plain, KEY, await signingJwk(Secret.of(JSON.stringify(jwk))), clock);
}

/** The kind `inbox` refuses the delivery with whose signature covers and says `input`, or `taken`. */
async function checked(
    asked: Inbox,
    input: string,
    headers: readonly (readonly [string, string])[] = [],
): Promise<string> {
    const sent = await signed();
    const held = sent.headers.filter(([name]) => name !== 'Signature-Input');
    try {
        await asked.check(
            {
                method: 'POST',
                path: '/inbox',
                headers: [
                    ['Host', 'inbox.example'],
                    ...held.map(([name, value]) => [name, value.expose()] as const),
                    ['Signature-Input', `sig1=${input}`],
                    ...headers,
                ],
                body: new TextEncoder().encode(String(exposedBody(sent))),
            },
            clock,
        );
        return 'taken';
    } catch (error) {
        return String((error as { kind?: unknown }).kind);
    }
}

const COVERS = '("@method" "@target-uri" "content-digest")';
const KEYED = `;keyid="${KEY}"`;

test('a signature says when it was made where the inbox asks for that, and need not elsewhere', async () => {
    const undated = COVERS + KEYED;
    expect(await checked(inbox, undated)).toBe('undated');
    expect(await checked(inbox.covering(['(request-target)', 'host']), undated)).toBe('taken');
    for (const name of ['date', '(created)']) {
        const dated = inbox.covering([name]);
        expect(await checked(dated, undated), name).toBe('undated');
        expect(await checked(dated, `${COVERS};created=${SECONDS}${KEYED}`), name).toBe('taken');
    }
});

test('a signature names any algorithm an actor’s key signs with, and no other', async () => {
    const named = (alg: string) => `${COVERS};created=${SECONDS}${KEYED};alg="${alg}"`;
    for (const alg of ['rsa-v1_5-sha256', 'ed25519', 'ecdsa-p256-sha256', 'ecdsa-p384-sha384']) {
        expect(await checked(inbox, named(alg)), alg).toBe('taken');
    }
    for (const alg of ['hmac-sha256', 'rsa-pss-sha512', '']) {
        expect(await checked(inbox, named(alg)), alg).toBe('algorithm');
    }
});

test('a body is covered through either digest, or through both', async () => {
    const digest = ['Digest', `SHA-256=${await digestOf('{"type":"Follow"}')}`] as const;
    const said = `;created=${SECONDS}${KEYED}`;
    for (const [covers, answer] of [
        ['"digest"', 'taken'],
        ['"content-digest"', 'taken'],
        ['"digest" "content-digest"', 'taken'],
        ['"content-digest" "digest"', 'taken'],
        ['"host"', 'uncovered'],
    ] as const) {
        const input = `("@method" "@target-uri" ${covers})${said}`;
        expect(await checked(inbox, input, [digest]), covers).toBe(answer);
    }
});

/** The SHA-256 of `text` in base64. */
async function digestOf(text: string): Promise<string> {
    const hashed = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
    return btoa(String.fromCharCode(...new Uint8Array(hashed)));
}
