// What `@nightworksio/lunarlight-web` answers once it is built, read through the package as an
// application installs it: by its name, through its manifest's entry for the runtime. Each check is
// what an application asks of it. `packages/ts/tools/bundled.ts` runs them in Node and inside
// workerd, and reads this file against the package's declarations.

import * as web from '@nightworksio/lunarlight-web';

const {
    clock,
    crypto,
    encoding,
    http,
    ip,
    openid,
    requireModule,
    secret,
    shared,
    signing,
    url,
    webhook,
    webpush,
} = web;

/** A moment every check that reads a clock is stopped at. */
const AT = new Date(Date.UTC(2026, 0, 2, 3, 4, 5));
const stopped = new clock.StoppedClock(AT);

/**
 * A private scalar on P-256 that was derived from a secret, in hex, and its public point as OpenSSL
 * works it out, uncompressed and in base64url: the `applicationServerKey` a browser that subscribed
 * to the scalar's key holds.
 */
const SCALAR = '8278d4ee9b03c11c2ef14cc6b5aedc6cb4a6fbaf9cd02c0521f7a451ed8f2445';
const POINT =
    'BPu3Ek71e2RBHwE-PBNEllManMqfkOMtZs0wvaR3uxeHQWn5GGQX5ZHSGTDDu_RsrQMCm1J6cNguW9Tm_Sm9qaY';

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

/** The bytes `text` writes in hex. */
const unhex = (text: string): Uint8Array<ArrayBuffer> =>
    Uint8Array.from(text.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16));

/** The VAPID key of {@link SCALAR}, made of the scalar alone. */
const seeded = async (): Promise<web.crypto.VapidKey> =>
    crypto.VapidKey.of(await signing.drawn('ec_p256', (drawn) => drawn.set(unhex(SCALAR))));

/** Each check by what it shows; one that throws has failed, and says why. */
export const checks: Readonly<Record<string, () => Promise<void> | void>> = {
    'it exports what its README names'() {
        const names = namesOf(web);
        holds(
            names ===
                'ENGINES ModuleRequired clock crypto encoding http ip openid requireExports requireModule secret shared signing url webhook webpush whyNot',
            `it exports ${names}`,
        );
        holds(
            namesOf(signing) === 'DrawError drawn publicOf sealPush sign verify',
            `signing holds ${Object.keys(signing).join(' ')}`,
        );
    },

    'ip, url and webpush answer before the module is started'() {
        holds(ip.Address.read('2001:DB8:0:0:0:0:0:1').toString() === '2001:db8::1', 'RFC 5952');
        const origin = url.Url.parse('https://example.org/a').origin();
        holds(origin.toString() === 'https://example.org', `an origin is ${origin}`);
        holds(webpush.Message.wake(60).payload() === undefined, 'a wake carries a payload');
    },

    async 'the module is required of webhook, whole, and of openid'() {
        await requireModule();
        await requireModule();
        holds(
            web.whyNot() === undefined,
            `an engine has no module: ${JSON.stringify(web.whyNot())}`,
        );
        holds(openid.whyNot() === undefined, 'openid answers with its own code');
    },

    async "a vendor's delivery is verified by its row of the catalogue"() {
        holds(
            webhook.vendors.length >= 20,
            `the catalogue names ${webhook.vendors.length} vendors`,
        );
        for (const vendor of ['stripe', 'github', 'slack'] as const) {
            holds(webhook.vendors.includes(vendor), `the catalogue does not name ${vendor}`);
        }
        const key = {
            secret: new secret.Secret('whsec_c2VjcmV0IG9mIGEgdGVzdA==', 'STRIPE_KEY'),
        };
        const body = shared.utf8('{"id":"evt_1"}');
        const headers = await webhook.sign('stripe', key, { body, at: AT });
        const verified = await webhook.verify('stripe', {
            headers: [...headers],
            body,
            keys: [key],
            clock: stopped,
        });
        holds(verified.proof === 'signed', `the delivery is ${verified.proof}`);
        const late = new clock.StoppedClock(new Date(AT.getTime() + 3_600_000));
        const refused = await webhook
            .verify('stripe', {
                headers: [...headers],
                body,
                keys: [key],
                clock: late,
            })
            .then(() => undefined)
            .catch((error: unknown) => (error instanceof webhook.Refused ? error.kind : undefined));
        holds(refused === 'outside_tolerance', `a delivery an hour old is ${String(refused)}`);
    },

    'an address is read one way, and a client counted by its range'() {
        const mapped = ip.Address.read('::ffff:10.1.2.3');
        holds(
            ip.Range.read('10.0.0.0/8').contains(mapped),
            'a mapped address is outside its range',
        );
        holds(!ip.Address.read('192.168.1.1').public(), 'a private address is public');
        holds(ip.Address.read('1.1.1.1').public(), 'a public address is not');
        const counted = ip.Range.key(ip.Address.read('2001:db8:1:2:3:4:5:6'));
        holds(counted.toString() === `2001:db8:1:2::/${ip.KEY_PREFIX_V6}`, `counted by ${counted}`);
        const refused = (text: string): boolean => {
            try {
                ip.Range.read(text);
                return false;
            } catch (error) {
                return error instanceof ip.IpError;
            }
        };
        holds(refused('10.0.0.1/8'), 'a range with a bit past its prefix is read');
        holds(refused('010.0.0.0/8'), 'an octet with a leading zero is read');
    },

    'a URL is read as the standard reads it, and shows no login'() {
        const read = url.Url.parse('HTTPS://user:hunter2@Example.ORG:443/a/../b?q=1#f');
        holds(
            read.scheme() === 'https' && read.hostStr() === 'example.org',
            'the host is not lowered',
        );
        holds(
            read.port() === undefined && read.portOrKnownDefault() === 443,
            'the default port stays',
        );
        holds(
            read.path() === '/b' && read.query() === 'q=1' && read.fragment() === 'f',
            'its parts',
        );
        holds(
            !String(read).includes('hunter2') && !JSON.stringify(read).includes('hunter2'),
            'shown',
        );
        holds(read.exposeHref().includes('hunter2'), 'expose does not show the login');
        holds(read.join('/c').path() === '/c', 'a reference is not joined');
        let refused = false;
        try {
            url.Url.parse('no scheme');
        } catch (error) {
            refused = error instanceof url.UrlError;
        }
        holds(refused, 'a text with no scheme is read');
    },

    async 'a VAPID key made of a derived scalar alone is the key a browser subscribed to'() {
        const key = await seeded();
        holds(key.applicationServerKey() === POINT, `its point is ${key.applicationServerKey()}`);
        // The same key as the pair a Web Push library hands out.
        const paired = crypto.VapidKey.fromBase64url(
            POINT,
            new secret.Secret(encoding.base64url(unhex(SCALAR)), 'PUSH_SECRET'),
        );
        holds(paired.public().equals(key.public()), 'the pair is another key');
        holds(!String(key).includes(SCALAR) && !JSON.stringify(key).includes('"d"'), 'it is shown');
        for (const none of ['00'.repeat(32), 'ff'.repeat(32)]) {
            const refused = await signing
                .drawn('ec_p256', (drawn) => drawn.set(unhex(none)))
                .then(() => undefined)
                .catch((error: unknown) =>
                    error instanceof signing.DrawError ? error.kind : undefined,
                );
            holds(refused === 'out_of_range', `bytes that are no scalar make ${String(refused)}`);
        }
    },

    async 'a push is one whole request, its token signed by that key'() {
        const key = await seeded();
        const sender = new webpush.Sender(stopped, key, crypto.Subject.of('https://example.org'));
        // A browser's keys: any point of the curve, and sixteen bytes it drew.
        const to = webpush.Subscription.fromJson(
            JSON.stringify({
                endpoint: 'https://push.example.net/send/abc123',
                keys: {
                    p256dh: POINT,
                    auth: encoding.base64url(new Uint8Array(16).fill(7)),
                },
            }),
        );
        const payload = shared.utf8('{"title":"hello"}');
        const push = await sender.request(
            to,
            webpush.Message.of(payload, 3600).withUrgency('high'),
        );
        holds(push.method === 'POST', `it is a ${push.method}`);
        holds(push.url.expose() === 'https://push.example.net/send/abc123', 'another endpoint');
        holds(!String(push.url).includes('abc123'), "the endpoint's path is shown");
        const header = (name: string): string | undefined => http.headerIn(push, name)?.expose();
        holds(header('TTL') === '3600' && header('Urgency') === 'high', 'TTL and Urgency');
        holds(header('Content-Encoding') === 'aes128gcm', 'the coding is not named');
        const body = http.exposedBody(push);
        holds(
            body instanceof Uint8Array && body.length > payload.length + 86,
            'the body is unsealed',
        );
        const match = /^vapid t=([\w-]+)\.([\w-]+)\.([\w-]+), k=([\w-]+)$/.exec(
            header('Authorization') ?? '',
        );
        holds(match !== null && match[4] === POINT, 'the authorization does not name the key');
        const [, first = '', second = '', third = ''] = match ?? [];
        const claims = JSON.parse(
            new TextDecoder().decode(encoding.fromBase64url(second) ?? new Uint8Array()),
        ) as {
            aud?: unknown;
            exp?: unknown;
            sub?: unknown;
        };
        holds(claims.aud === 'https://push.example.net', `the audience is ${String(claims.aud)}`);
        holds(
            claims.exp === AT.getTime() / 1000 + 12 * 3600,
            `it expires at ${String(claims.exp)}`,
        );
        holds(claims.sub === 'https://example.org', `the contact is ${String(claims.sub)}`);
        const held = await signing.verify(
            'EcdsaP256Sha256',
            key.public(),
            shared.utf8(`${first}.${second}`),
            encoding.fromBase64url(third) ?? new Uint8Array(),
        );
        holds(held, "the token does not hold under the key's public half");
        const answer = webpush.Answer.read({
            status: 410,
            headers: [],
            body: null,
        });
        holds(answer.isGone(), 'a 410 is not gone');
    },
};
