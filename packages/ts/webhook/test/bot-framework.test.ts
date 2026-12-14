// The Bot Framework's token, held to its rules by the package's own code: the cloud it is issued
// in, the keys of the set endorsed for the channel, and the delivery it is carried in.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { describe, expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { fields, list, text } from '../../tools/vectors.ts';
import { cloudOf, endorsed } from '../src/bot-framework.ts';
import {
    BOT_FRAMEWORK_CLOUDS,
    BOT_FRAMEWORK_LEEWAY,
    Refused,
    SERVICE_URL,
    verifyBotFramework,
} from '../src/index.ts';

/** The input of the vector `name` of `bot-framework/`. */
function vector(name: string) {
    const found = vectorsOf('webhook').find(({ path }) => path === `bot-framework/${name}.json`);
    if (found === undefined) {
        throw new Error(`bot-framework/${name} is no vector`);
    }
    return fields(found.input);
}

const accepted = vector('accepted');
const given = fields(accepted['bot_framework']);
const authorization = text(list(list(accepted['headers'])[0])[1]);
const delivery = {
    headers: [['Authorization', authorization]] as [string, string][],
    clock: new StoppedClock(new Date(text(accepted['now']))),
    jwks: given['jwks'],
    channel: 'msteams',
    appId: text(given['app_id']),
};

describe('a cloud', () => {
    test('names its issuer and its metadata', () => {
        expect(BOT_FRAMEWORK_CLOUDS).toEqual({
            public: {
                issuer: 'https://api.botframework.com',
                metadata: 'https://login.botframework.com/v1/.well-known/openidconfiguration',
            },
            us_government: {
                issuer: 'https://api.botframework.us',
                metadata: 'https://login.botframework.azure.us/v1/.well-known/openidconfiguration',
            },
        });
        expect(cloudOf(undefined)).toBe('public');
        expect(cloudOf('us_government')).toBe('us_government');
        for (const none of ['moon', 'Public', 'toString', 'hasOwnProperty']) {
            expect(() => cloudOf(none as 'public')).toThrow(TypeError);
        }
        expect(BOT_FRAMEWORK_LEEWAY).toBe(300);
        expect(SERVICE_URL).toBe('serviceurl');
    });
});

describe('the keys endorsed for a channel', () => {
    const key = (kid: string, endorsements?: unknown) => ({ kid, endorsements });
    const set = {
        keys: [
            key('teams', ['msteams', 'skype']),
            key('web', ['webchat']),
            key('none', []),
            key('text', 'msteams'),
            key('cased', ['MSTeams']),
            key('numbered', [1]),
            key('bare'),
            null,
            'msteams',
        ],
    };
    const kept = (channel: string) =>
        endorsed(set, channel).keys.map((one) => (one as { kid: string }).kid);

    test('are those whose endorsements name it, as it is written', () => {
        expect(kept('msteams')).toEqual(['teams']);
        expect(kept('skype')).toEqual(['teams']);
        expect(kept('webchat')).toEqual(['web']);
        expect(kept('MSTeams')).toEqual(['cased']);
        expect(kept('emulator')).toEqual([]);
    });

    test('are of a set read within the limits crypto reads one within', () => {
        for (const none of [[], {}, { keys: {} }, null, undefined, 'keys']) {
            expect(() => endorsed(none, 'msteams')).toThrow(new Refused('unusable_key'));
        }
        const many = (count: number) => ({ keys: Array.from({ length: count }, () => ({})) });
        expect(endorsed(many(64), 'msteams').keys).toEqual([]);
        expect(() => endorsed(many(65), 'msteams')).toThrow(new Refused('unusable_key'));
    });
});

describe('a delivery', () => {
    test('carries its token as its one bearer token', async () => {
        const token = await verifyBotFramework(delivery);
        expect(token.issuer).toBe('https://api.botframework.com');
        expect(token.subject()).toBeUndefined();
        expect(token.claim(SERVICE_URL)).toBe('https://smba.trafficmanager.net/emea/');
        // A claim's name is compared as it is written.
        expect(token.claim('serviceUrl')).toBeUndefined();
        expect(token.verified.proof).toBe('presented');
        const lower = [['authorization', authorization.replace('Bearer', 'bearer')]];
        await verifyBotFramework({ ...delivery, headers: lower as [string, string][] });
        for (const [headers, kind] of [
            [[], 'missing'],
            [
                [
                    ['Authorization', authorization],
                    ['Authorization', authorization],
                ],
                'repeated',
            ],
            [[['Authorization', 'Basic YWxhZGRpbjpvcGVuc2VzYW1l']], 'malformed'],
        ] as [[string, string][], string][]) {
            const error = await verifyBotFramework({ ...delivery, headers }).catch(
                (thrown: unknown) => thrown,
            );
            expect(error).toEqual(new Refused(kind as 'missing', 'authorization'));
        }
    });

    test('is held to its cloud, its bot and its channel', async () => {
        const refused = (changed: object) =>
            verifyBotFramework({ ...delivery, ...changed }).catch((error: unknown) => error);
        expect(await refused({ cloud: 'us_government' })).toEqual(new Refused('wrong_issuer'));
        expect(await refused({ appId: 'another-bot' })).toEqual(new Refused('wrong_audience'));
        expect(await refused({ channel: 'webchat' })).toEqual(new Refused('unknown_key'));
        await expect(refused({ cloud: 'moon' })).resolves.toBeInstanceOf(TypeError);
        // Five minutes past its expiry, and not a second more.
        const at = (seconds: number) => new StoppedClock(new Date(seconds * 1000));
        await verifyBotFramework({ ...delivery, clock: at(1_800_003_600 + 299) });
        const late = await refused({ clock: at(1_800_003_600 + 300) });
        expect(late).toEqual(new Refused('outside_tolerance', undefined, 'expired'));
    });
});
