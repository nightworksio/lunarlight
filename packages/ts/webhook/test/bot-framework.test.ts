// The Bot Framework's token, held to its rules by the package's own code: the cloud it is issued
// in, the keys of the set endorsed for the channel, and the delivery it is carried in.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { describe, expect, test } from 'vitest';

import { tables, vectorsOf } from '../../tools/files.ts';
import { fields, list, text } from '../../tools/vectors.ts';
import { cloudOf, endorsed, endorsement } from '../src/bot-framework.ts';
import {
    BOT_FRAMEWORK_CLOUDS,
    BOT_FRAMEWORK_LEEWAY,
    Refused,
    SERVICE_URL,
    verifiedToken,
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
    test('names its issuer and its metadata, as the Rust crate does', () => {
        const rust = tables('webhook');
        expect(
            Object.entries(BOT_FRAMEWORK_CLOUDS).map(([name, { issuer, metadata }]) => [
                name,
                issuer,
                metadata,
            ]),
        ).toEqual(rust['BOT_FRAMEWORK_CLOUDS']);
        expect(cloudOf(undefined)).toBe('public');
        expect(cloudOf('us_government')).toBe('us_government');
        for (const none of ['moon', 'Public', 'toString', 'hasOwnProperty']) {
            expect(() => cloudOf(none as 'public')).toThrow(
                new TypeError(`"${none}" is no cloud of the Bot Framework`),
            );
        }
        expect(BOT_FRAMEWORK_LEEWAY).toBe(rust['BOT_FRAMEWORK_LEEWAY']);
        expect(SERVICE_URL).toBe(rust['SERVICE_URL']);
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

    test('leave out the ids of the keys published for other channels, each once', () => {
        const sorted = endorsement(set, 'msteams');
        // None of these keys is one crypto reads, so none is endorsed as a key to check with.
        expect(sorted.endorsed).toEqual([]);
        expect(sorted.passedOver).toEqual(['web', 'none', 'text', 'cased', 'numbered', 'bare']);
        expect(sorted.passesOver('web')).toBe(true);
        expect(sorted.passesOver('teams')).toBe(false);
        expect(sorted.passesOver('elsewhere')).toBe(false);
        const twice = {
            keys: [key('web', ['webchat']), key('teams', ['msteams']), key('web', [])],
        };
        expect(endorsement(twice, 'msteams').passedOver).toEqual(['web']);
        // An id an endorsed key has as well may be that key's, and is not left out.
        const shared = { keys: [key('teams', ['webchat']), key('teams', ['msteams'])] };
        expect(endorsement(shared, 'msteams').passedOver).toEqual([]);
        expect(
            endorsement({ keys: [{ endorsements: [] }, { kid: 7 }] }, 'msteams').passedOver,
        ).toEqual([]);
        for (const none of [[], {}, null, undefined]) {
            expect(() => endorsement(none, 'msteams')).toThrow(new Refused('unusable_key'));
        }
    });

    test('name the keys read for the channel by their ids, and one with none as null', () => {
        const published = fields(given['jwks']);
        const [first] = list(published['keys']);
        const unnamed = Object.fromEntries(
            Object.entries(fields(first)).filter(([name]) => name !== 'kid'),
        );
        const read = endorsement(
            { keys: [first, unnamed, { ...fields(first), kty: 'moon', kid: 'moon' }] },
            'msteams',
        );
        expect(read.endorsed).toEqual([fields(first)['kid'], null]);
        expect(read.passedOver).toEqual([]);
        expect(endorsement(published, 'emulator').endorsed).toEqual([]);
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
        // It is presented, and known by the id every ID token is, which is no delivery's.
        expect(verifiedToken(token)).toMatchObject({ proof: 'presented', id: token.id });
        expect(token.id).toMatch(/^openid:[0-9a-f]{64}$/);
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
        // A refusal of openid's rules is the delivery's, in its words.
        const audience = await refused({ appId: 'another-bot' });
        expect(audience).toBeInstanceOf(Refused);
        expect(audience).toEqual(new Refused('wrong_audience'));
        expect(await refused({ channel: 'webchat' })).toEqual(new Refused('unknown_key'));
        await expect(refused({ cloud: 'moon' })).resolves.toBeInstanceOf(TypeError);
        // Five minutes past its expiry, and not a second more.
        const at = (seconds: number) => new StoppedClock(new Date(seconds * 1000));
        await verifyBotFramework({ ...delivery, clock: at(1_800_003_600 + 299) });
        const late = await refused({ clock: at(1_800_003_600 + 300) });
        expect(late).toEqual(new Refused('outside_tolerance', undefined, 'expired'));
    });
});
