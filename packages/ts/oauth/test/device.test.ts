import { inspect } from 'node:util';

import { type HttpRequest, exposedBody, headerIn } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { kindOf, thrown } from '../../tools/thrown.ts';
import {
    Client,
    DEVICE_CODE,
    Device,
    DeviceAuthorization,
    Failure,
    Grant,
    INTERVAL,
    MOST_ANSWER_BYTES,
    Polling,
    SHORTEST,
} from '../src/index.ts';

const ENDPOINT = 'https://server.example.com/device_authorization';

/** The value of the header `name` of `request`, where it is sent. */
const header = (request: HttpRequest, name: string) => headerIn(request, name)?.expose();

/** RFC 8628's device code. */
const DEVICE_CODE_OF_RFC = 'GmRhmhcxhwAzkoEqiMEg_DnyEysNkuNhszIySk9eS';

const answered = (body: string | null, status = 200, headers: [string, string][] = []) => ({
    status,
    headers,
    body,
});

/** RFC 8628's answer of section 3.2, with `more` members after its own. */
const rfcAnswer = (more = '') =>
    `{"device_code":"${DEVICE_CODE_OF_RFC}","user_code":"WDJB-MJHT","verification_uri":"https://example.com/device","verification_uri_complete":"https://example.com/device?user_code=WDJB-MJHT","expires_in":1800,"interval":5${more}}`;

const read = (body: string) => Device.read(answered(body));

describe('a device authorization request', () => {
    test('is the one of RFC 8628, section 3.1', () => {
        const request = DeviceAuthorization.of()
            .scope('example_scope')
            .request(ENDPOINT, Client.public('1406020730'));
        expect(request.method).toBe('POST');
        expect(request.url.expose()).toBe(ENDPOINT);
        expect(exposedBody(request)).toBe('client_id=1406020730&scope=example_scope');
        expect(header(request, 'Content-Type')).toBe('application/x-www-form-urlencoded');
        expect(header(request, 'Accept')).toBe('application/json');
        expect(header(request, 'Authorization')).toBeUndefined();
        expect(request.mostBytes).toBe(MOST_ANSWER_BYTES);
        expect(exposedBody(DeviceAuthorization.of().request(ENDPOINT, Client.public('app')))).toBe(
            'client_id=app',
        );
    });

    test('has a confidential client prove itself as it does at the token endpoint', () => {
        const basic = DeviceAuthorization.of()
            .scope('a b')
            .request(ENDPOINT, Client.basic('s6BhdRkqt3', Secret.of('gX1fBat3bV')));
        expect(exposedBody(basic)).toBe('scope=a+b');
        expect(header(basic, 'Authorization')).toBe('Basic czZCaGRSa3F0MzpnWDFmQmF0M2JW');
        expect(inspect(basic)).not.toContain('gX1fBat3bV');
        const post = DeviceAuthorization.of()
            .with('audience', 'https://api.example.com')
            .request(ENDPOINT, Client.post('app', Secret.of('s')));
        expect(exposedBody(post)).toBe(
            'client_id=app&client_secret=s&audience=https%3A%2F%2Fapi.example.com',
        );
    });

    test("takes a grant's settings", () => {
        const request = DeviceAuthorization.of()
            .scope('x y')
            .order(['scope'])
            .encoding('unreserved')
            .within(4096)
            .identified('device/1.0')
            .request(ENDPOINT, Client.public('app'));
        expect(exposedBody(request)).toBe('scope=x%20y&client_id=app');
        expect(request.mostBytes).toBe(4096);
        expect(header(request, 'User-Agent')).toBe('device/1.0');
        const plain = 'http://oauth.internal/device';
        expect(kindOf(() => DeviceAuthorization.of().request(plain, Client.public('app')))).toBe(
            'bad_url',
        );
        expect(
            DeviceAuthorization.of()
                .allowingHttp()
                .request(plain, Client.public('app'))
                .url.expose(),
        ).toBe(plain);
    });

    test('is refused where it cannot be sent', () => {
        const client = Client.public('app');
        for (const refused of [
            DeviceAuthorization.of().scope(''),
            DeviceAuthorization.of().scope('a').scope('b'),
            DeviceAuthorization.of().with('client_id', 'other'),
            DeviceAuthorization.of().with('', 'x'),
            DeviceAuthorization.of().order(['scope', 'scope']),
            DeviceAuthorization.of().identified(''),
            DeviceAuthorization.of().identified('a\r\nb'),
            DeviceAuthorization.of().identified('').identified('ok'),
            DeviceAuthorization.of().within(-1),
        ]) {
            expect(kindOf(() => refused.request(ENDPOINT, client))).toBe('bad_setting');
        }
        expect(
            kindOf(() =>
                DeviceAuthorization.of().request(ENDPOINT, Client.post('app', Secret.of(''))),
            ),
        ).toBe('bad_setting');
    });

    test("is previewed with the client's secret left empty", () => {
        const preview = DeviceAuthorization.of()
            .scope('s')
            .preview(ENDPOINT, Client.post('app', Secret.of('hunter2')));
        expect(preview).toEqual({
            method: 'POST',
            url: ENDPOINT,
            headers: [
                ['Content-Type', 'application/x-www-form-urlencoded'],
                ['Accept', 'application/json'],
            ],
            body: 'client_id=app&client_secret=&scope=s',
        });
        expect(
            DeviceAuthorization.of().preview(ENDPOINT, Client.post('app', Secret.of(''))).body,
        ).toBe('client_id=app&client_secret=');
        expect(
            kindOf(() =>
                DeviceAuthorization.of().preview('http://elsewhere/device', Client.public('app')),
            ),
        ).toBe('bad_url');
    });
});

describe("a device's codes", () => {
    test('are read from the answer of RFC 8628, section 3.2', () => {
        const device = read(rfcAnswer());
        expect(device.deviceCode.expose()).toBe(DEVICE_CODE_OF_RFC);
        expect(device.userCode.expose()).toBe('WDJB-MJHT');
        expect(device.verificationUri).toBe('https://example.com/device');
        expect(device.verificationUriComplete?.expose()).toBe(
            'https://example.com/device?user_code=WDJB-MJHT',
        );
        expect(device.expiresIn).toBe(1800);
        expect(device.interval).toBe(5);
        expect(inspect(device)).toMatch(/^Device \{/u);
        expect(JSON.parse(JSON.stringify(device))).toMatchObject({
            deviceCode: '[REDACTED:device_code]',
            userCode: '[REDACTED:user_code]',
            verificationUriComplete: '[REDACTED:verification_uri_complete]',
        });
        // A verification URI may have a query, as an endpoint may.
        expect(read(rfcAnswer().replace('device"', 'device?tenant=a"')).verificationUri).toBe(
            'https://example.com/device?tenant=a',
        );
        for (const shown of [inspect(device), JSON.stringify(device)]) {
            expect(shown).not.toContain(DEVICE_CODE_OF_RFC);
            expect(shown).not.toContain('WDJB-MJHT');
            expect(shown).toContain('https://example.com/device');
        }
    });

    test('wait five seconds unless the service said, and a second at least', () => {
        const unsaid = read(
            '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":"600"}',
        );
        expect(unsaid.interval).toBe(INTERVAL);
        expect(unsaid.expiresIn).toBe(600);
        expect(unsaid.verificationUriComplete).toBeUndefined();
        expect(JSON.stringify(unsaid)).toContain('"verificationUriComplete":null');
        const said = read(
            '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":-1,"interval":"0","verification_uri_complete":null}',
        );
        expect([said.interval, said.expiresIn, said.polling().interval]).toEqual([
            SHORTEST,
            0,
            SHORTEST,
        ]);
        const two = read(
            '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":60,"interval":2}',
        );
        expect(two.interval).toBe(2);
    });

    test('are read with a verification URL where there is no verification URI', () => {
        expect(
            read(
                '{"device_code":"d","user_code":"u","verification_url":"https://example.com/url","expires_in":1}',
            ).verificationUri,
        ).toBe('https://example.com/url');
        expect(
            read(
                '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/uri","verification_url":1,"expires_in":1}',
            ).verificationUri,
        ).toBe('https://example.com/uri');
        expect(
            read(
                '{"device_code":"d","user_code":"u","verification_uri":null,"verification_url":"https://example.com/url","expires_in":1}',
            ).verificationUri,
        ).toBe('https://example.com/url');
    });

    test('are none without a device code, and a refusal where the answer names one', () => {
        for (const body of [
            '{"user_code":"u","verification_uri":"https://example.com/device","expires_in":1}',
            '{"device_code":"","user_code":"u","verification_uri":"https://example.com/device","expires_in":1}',
            '{"device_code":null,"user_code":"u","verification_uri":"https://example.com/device","expires_in":1}',
        ]) {
            expect(kindOf(() => read(body))).toBe('tokenless');
        }
        const refused = thrown(() => read('{"error":"invalid_client","error_description":"x"}'));
        expect(refused).toBeInstanceOf(Failure);
        expect(refused).toMatchObject({ kind: 'refused', status: 200, code: 'invalid_client' });
        expect(kindOf(() => read('{"error":7}'))).toBe('malformed');
    });

    test('are malformed where they lack what RFC 8628 requires', () => {
        for (const body of [
            '{"device_code":"d","verification_uri":"https://example.com/device","expires_in":1}',
            '{"device_code":"d","user_code":"","verification_uri":"https://example.com/device","expires_in":1}',
            '{"device_code":"d","user_code":"u","expires_in":1}',
            '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device"}',
            '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":1.5}',
            '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":1,"interval":true}',
            '{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":1,"verification_uri_complete":2}',
            '{"device_code":1,"user_code":"u","verification_uri":"https://example.com/device","expires_in":1}',
            '{"device_code":"d","device_code":"e","user_code":"u","verification_uri":"https://example.com/device","expires_in":1}',
            '[]',
            '',
        ]) {
            expect([body, kindOf(() => read(body))]).toEqual([body, 'malformed']);
        }
    });

    test('send the user only where a user may sign in', () => {
        const at = (uri: string, complete: string) =>
            `{"device_code":"d","user_code":"u","verification_uri":"${uri}","verification_uri_complete":"${complete}","expires_in":1}`;
        const fine = 'https://example.com/device';
        for (const [uri, complete] of [
            ['http://example.com/device', fine],
            [fine, 'http://example.com/device?user_code=u'],
            ['https://example.com/device#code', fine],
            ['https://user:pass@example.com/device', fine],
            ['example.com/device', fine],
        ] as const) {
            expect(kindOf(() => read(at(uri, complete)))).toBe('bad_url');
        }
        expect(read(at('http://localhost:8080/device', fine)).verificationUri).toBe(
            'http://localhost:8080/device',
        );
        const elsewhere = at('http://oauth.internal/device', 'http://oauth.internal/device?c=u');
        expect(Device.readAllowingHttp(answered(elsewhere)).verificationUri).toBe(
            'http://oauth.internal/device',
        );
        expect(
            kindOf(() =>
                Device.readAllowingHttp(answered(at('http://u:p@oauth.internal/device', fine))),
            ),
        ).toBe('bad_url');
    });

    test("are refused as a token endpoint's answer is", () => {
        expect(thrown(() => Device.read(answered('{"error":"invalid_scope"}', 400)))).toMatchObject(
            {
                kind: 'refused',
                status: 400,
                code: 'invalid_scope',
            },
        );
        expect(thrown(() => Device.read(answered('', 503, [['Retry-After', '30']])))).toMatchObject(
            { kind: 'busy', retryAfter: 30_000_000_000n },
        );
        expect(kindOf(() => Device.read(answered(null)))).toBe('too_large');
    });

    test('are presented as the grant of RFC 8628, section 3.4', () => {
        const request = read(rfcAnswer())
            .grant()
            .request('https://server.example.com/token', Client.public('1406020730'));
        expect(exposedBody(request)).toBe(
            `grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&device_code=${DEVICE_CODE_OF_RFC}&client_id=1406020730`,
        );
        expect(DEVICE_CODE).toBe('urn:ietf:params:oauth:grant-type:device_code');
        expect(
            kindOf(() =>
                Grant.deviceCode(Secret.of('')).request(
                    'https://server.example.com/token',
                    Client.public('app'),
                ),
            ),
        ).toBe('bad_setting');
    });
});

const refused = (code: string) => answered(`{"error":"${code}"}`, 400);

/** How long `polling` waits after `response`, which gives no token. */
const waits = (polling: Polling, response: ReturnType<typeof answered>) => {
    expect(polling.read(response)).toBeUndefined();
    return polling.interval;
};

describe('a polling', () => {
    test('waits while the user has not answered, five seconds longer after each slow down', () => {
        const polling = read(rfcAnswer()).polling();
        expect(polling.interval).toBe(5);
        expect(waits(polling, refused('authorization_pending'))).toBe(5);
        expect(waits(polling, refused('slow_down'))).toBe(10);
        expect(waits(polling, refused('authorization_pending'))).toBe(10);
        expect(waits(polling, refused('slow_down'))).toBe(15);
        // Some services answer a pending device with a success that names it.
        expect(waits(Polling.every(5), answered('{"error":"authorization_pending"}'))).toBe(5);
    });

    test('waits as long as a slow down states, where that is longer', () => {
        const polling = Polling.every(5);
        const stated = (interval: string) =>
            answered(`{"error":"slow_down","interval":${interval}}`);
        expect(waits(polling, stated('12'))).toBe(12);
        // A shorter one than five seconds more is not taken.
        expect(waits(polling, stated('13'))).toBe(17);
        expect(waits(polling, stated('"30"'))).toBe(30);
        // One that is not a whole number is passed over.
        expect(waits(polling, stated('"x"'))).toBe(35);
        expect(waits(polling, stated('null'))).toBe(40);
        expect(waits(Polling.every(5), answered('{"error":"slow_down","interval":60}', 400))).toBe(
            60,
        );
        const long = `{"error":"slow_down","interval":60,"pad":"${'x'.repeat(MOST_ANSWER_BYTES)}"}`;
        // A refusal past the bound is read for no code, and ends the polling.
        expect(thrown(() => Polling.every(5).read(answered(long, 400)))).toMatchObject({
            kind: 'refused',
            code: undefined,
        });
        expect(kindOf(() => Polling.every(5).read(answered(null, 400)))).toBe('refused');
    });

    test('ends at every other answer, as the service said it', () => {
        for (const code of ['access_denied', 'expired_token', 'invalid_grant', 'invalid_client']) {
            const polling = Polling.every(5);
            expect(thrown(() => polling.read(refused(code)))).toMatchObject({
                kind: 'refused',
                code,
            });
            expect(polling.interval).toBe(5);
        }
        expect(
            thrown(() => Polling.every(5).read(answered('', 429, [['Retry-After', '9']]))),
        ).toMatchObject({ kind: 'rate_limited', retryAfter: 9_000_000_000n });
        expect(kindOf(() => Polling.every(5).read(answered('{}')))).toBe('tokenless');
    });

    test('gives the token once the user approved the device', () => {
        const token = Polling.every(5).read(
            answered('{"access_token":"granted","token_type":"Bearer","expires_in":3600}'),
        );
        expect(token?.accessToken.expose()).toBe('granted');
        expect(token?.expiresIn).toBe(3600);
    });

    test('doubles every wait after a request that had no answer', () => {
        const polling = Polling.every(5);
        expect(polling.timedOut()).toBe(10);
        expect(polling.timedOut()).toBe(20);
        expect(polling.interval).toBe(20);
        const none = Polling.every(0);
        expect(none.timedOut()).toBe(2);
        expect(none.timedOut()).toBe(4);
        const most = Polling.every(Number.MAX_SAFE_INTEGER);
        expect(most.timedOut()).toBe(Number.MAX_SAFE_INTEGER);
        expect(waits(most, refused('slow_down'))).toBe(Number.MAX_SAFE_INTEGER);
    });

    test('waits a second at least', () => {
        expect(Polling.every(0).interval).toBe(SHORTEST);
        expect(Polling.every(0.5).interval).toBe(SHORTEST);
        expect(Polling.every(2).interval).toBe(2);
        const none = Polling.every(0);
        expect(waits(none, refused('authorization_pending'))).toBe(SHORTEST);
    });

    test('lets an error that is no failure through', () => {
        const broken = {
            get status(): number {
                throw new TypeError('broken');
            },
            headers: [],
            body: '',
        };
        expect(thrown(() => Polling.every(5).read(broken))).toBeInstanceOf(TypeError);
    });
});
