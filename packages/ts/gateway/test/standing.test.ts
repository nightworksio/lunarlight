import { Backoff } from '@nightworksio/lunarlight-backoff';
import { Secret } from '@nightworksio/lunarlight-secret';
import { describe, expect, test } from 'vitest';

import { Limits, discord } from '../src/index.ts';

const at = (milliseconds: number) => new Date(milliseconds);

/** A source of random bytes that has none to give. */
const none = () => {
    throw new Error('no bytes');
};

/** A source that gives each of `draws` once, as two bytes, and then has none. */
function once(...draws: number[]) {
    const left = [...draws];
    return (into: Uint8Array) => {
        const drawn = left.shift();
        if (drawn === undefined) {
            throw new Error('no bytes');
        }
        into.set([drawn >> 8, drawn & 0xff]);
    };
}

const identify = new discord.Identify(513).properties('linux', 'bot', 'bot');
const HELLO = '{"op":10,"d":{"heartbeat_interval":41250}}';
const READY =
    '{"op":0,"s":1,"t":"READY","d":{"session_id":"session","resume_gateway_url":"wss://resume.discord.gg/"}}';

function session(settings: discord.Settings, random: (into: Uint8Array) => void = none) {
    return new discord.Session(Secret.of('bot.token-1'), identify, settings, random);
}

const standing = (one: discord.Session) => [one.beatEvery(), one.takenUp()];
const lost = (cause: unknown, wait: number) => ({ act: 'lost', cause, wait });

describe('where a Discord session stands', () => {
    test('says how often it beats and whether Discord took it up', () => {
        const one = session(new discord.Settings());
        expect(standing(one)).toEqual([undefined, false]);
        one.start(at(0));
        expect(standing(one)).toEqual([undefined, false]);
        one.received(at(0), HELLO);
        expect(standing(one)).toEqual([41_250, false]);
        one.received(at(10), READY);
        expect(standing(one)).toEqual([41_250, true]);
        one.tick(at(41_250));
        expect(standing(one)).toEqual([41_250, true]);
        one.closed(at(41_260), undefined);
        expect(standing(one)).toEqual([undefined, false]);
        // The next connection is greeted with its own interval, and is taken up only once Discord
        // says so there.
        one.tick(at(42_260));
        one.received(at(42_270), '{"op":10,"d":{"heartbeat_interval":30000}}');
        expect(standing(one)).toEqual([30_000, false]);
        one.received(at(42_280), '{"op":0,"s":2,"t":"RESUMED","d":{}}');
        expect(standing(one)).toEqual([30_000, true]);
        one.stop();
        expect(standing(one)).toEqual([undefined, false]);
    });
});

describe('a Discord session whose caller waits', () => {
    const waiting = new discord.Settings().callerWaits();

    test('is told of each loss with no wait, and takes no draw for one', () => {
        // One draw alone: the first beat's, where no loss takes it.
        const one = session(waiting, once(32_768));
        one.start(at(0));
        for (const now of [10, 20, 30]) {
            expect(one.closed(at(now), undefined)).toEqual([lost({ kind: 'closed' }, 0)]);
            expect(one.deadline()).toEqual(at(now));
            expect(one.tick(at(now))).toEqual([{ act: 'connect', url: discord.GATEWAY }]);
        }
        one.received(at(40), HELLO);
        expect(one.deadline()).toEqual(at(40 + 20_625));
        one.received(at(50), READY);
        expect(one.received(at(60), '{"op":7}')).toEqual([
            { act: 'close', code: discord.RESUMING_CLOSE },
            lost({ kind: 'asked' }, 0),
        ]);
        expect(one.tick(at(60))).toHaveLength(1);
        expect(one.tick(at(60 + 20_000))).toEqual([
            { act: 'close', code: discord.RESUMING_CLOSE },
            lost({ kind: 'ungreeted' }, 0),
        ]);
    });

    test('keeps the wait Discord asks for before a session starts afresh', () => {
        const one = session(waiting);
        one.start(at(0));
        one.received(at(0), HELLO);
        one.received(at(10), READY);
        expect(one.received(at(20), '{"op":9,"d":false}')).toEqual([
            { act: 'close', code: discord.ENDING_CLOSE },
            lost({ kind: 'invalid' }, 5_000),
        ]);
        expect(one.deadline()).toEqual(at(5_020));
    });

    test('is not one that waits itself, which waits longer each time', () => {
        const own = session(new discord.Settings());
        own.start(at(0));
        own.closed(at(0), undefined);
        own.tick(at(1_000));
        expect(own.closed(at(1_000), undefined)).toEqual([lost({ kind: 'closed' }, 2_000)]);
    });

    test('stays the caller’s through every other setting, and is not one unasked', () => {
        const changed = waiting
            .gateway('wss://gateway.discord.gg')
            .domains(['discord.gg'])
            .backoff(Backoff.STANDARD)
            .helloWithin(5_000)
            .limits(new Limits());
        const one = session(changed);
        one.start(at(0));
        expect(one.closed(at(1), undefined)).toEqual([lost({ kind: 'closed' }, 0)]);
        const unasked = session(new discord.Settings().helloWithin(5_000));
        unasked.start(at(0));
        expect(unasked.closed(at(1), undefined)).toEqual([lost({ kind: 'closed' }, 1_000)]);
    });
});
