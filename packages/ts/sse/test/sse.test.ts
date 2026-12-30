import { inspect } from 'node:util';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { thrown } from '../../tools/thrown.ts';

import {
    Event,
    Frame,
    Limits,
    MOST_RETRY,
    Parser,
    Reconnect,
    SIXTEEN_MIB,
    SseError,
} from '../src/index.ts';

test('a frame is written and read back in any chunks', () => {
    const frame = Frame.message('first line\nsecond').id('7').name('note');
    const written = frame.write();
    expect(written).toBe('id: 7\nevent: note\ndata: first line\ndata: second\n\n');
    expect(String(frame)).toBe(written);
    const parser = new Parser();
    const events: Event[] = [];
    const bytes = utf8(written);
    for (let at = 0; at < bytes.length; at += 5) {
        parser.feed(bytes.subarray(at, at + 5), events);
    }
    expect(events.map((event) => [event.name, event.data, event.id])).toEqual([
        ['note', 'first line\nsecond', '7'],
    ]);
    expect(parser.reconnect().lastEventId).toBe('7');
});

test('a frame is built without changing the one before', () => {
    const bare = new Frame();
    const commented = bare.comment('still here');
    expect(bare.write()).toBe('\n');
    expect(commented.write()).toBe(': still here\n\n');
    expect(Frame.commentOnly('a\r\n\rb').write()).toBe(': a\n:\n: b\n\n');
    expect(bare.retry(0).write()).toBe('retry: 0\n\n');
    expect(bare.retry(MOST_RETRY).write()).toBe('retry: 9007199254740991\n\n');
});

test('what would start a field of its own is refused', () => {
    const refusals: [() => unknown, string][] = [
        [() => new Frame().id('a\nb'), 'id_breaks_line'],
        [() => new Frame().id('a\rb'), 'id_breaks_line'],
        [() => new Frame().id('a\0b'), 'id_holds_null'],
        [() => new Frame().name('a\nb'), 'name_breaks_line'],
        [() => new Frame().name('a\rb'), 'name_breaks_line'],
        [() => new Frame().retry(MOST_RETRY + 1), 'retry_too_long'],
        [() => Reconnect.resuming('a\nb'), 'id_breaks_line'],
        [() => Reconnect.resuming('a\rb'), 'id_breaks_line'],
        [() => Reconnect.resuming('a\0b'), 'id_holds_null'],
        [() => Reconnect.resuming('\0\n'), 'id_breaks_line'],
        [() => Reconnect.resuming('7 '), 'id_unsendable'],
        [() => Reconnect.resuming(' 7'), 'id_unsendable'],
        [() => Reconnect.resuming('a\u0001b'), 'id_unsendable'],
        [() => Reconnect.resuming('a\tb\t'), 'id_unsendable'],
        [() => Reconnect.resuming('café'), 'id_unsendable'],
        [() => Reconnect.resuming('a\u007f'), 'id_unsendable'],
        [() => new Reconnect().withRetry(MOST_RETRY + 1), 'retry_too_long'],
    ];
    for (const [made, kind] of refusals) {
        const error = thrown(made);
        expect(error).toBeInstanceOf(SseError);
        expect([(error as SseError).kind, (error as SseError).limit]).toEqual([kind, undefined]);
    }
});

test('a wait or a limit that is no number of its kind is a range error', () => {
    for (const wait of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
        expect(() => new Frame().retry(wait)).toThrow(RangeError);
        expect(() => new Reconnect().withRetry(wait)).toThrow(RangeError);
    }
    expect(() => new Limits().line(-1)).toThrow(new RangeError('a limit is a count, not -1'));
    expect(() => new Limits().event(0.5)).toThrow(RangeError);
    expect(() => new Limits().held(-1)).toThrow(RangeError);
    expect(SIXTEEN_MIB).toBe(16_777_216);
    const most = (limits: Limits): number[] => [
        limits.mostLine(),
        limits.mostEvent(),
        limits.mostHeld(),
    ];
    expect(most(new Limits())).toEqual([SIXTEEN_MIB, SIXTEEN_MIB, 2 * SIXTEEN_MIB]);
    expect(most(new Limits().line(1).event(2).held(3))).toEqual([1, 2, 3]);
    expect(most(new Limits().event(2))).toEqual([SIXTEEN_MIB, 2, 2 * SIXTEEN_MIB]);
});

test('a first connection has no id and waits as the caller says', () => {
    const first = new Reconnect();
    expect([first.lastEventId, first.header(), first.retry, first.wait(3000)]).toEqual([
        undefined,
        undefined,
        undefined,
        3000,
    ]);
    expect(Reconnect.HEADER).toBe('Last-Event-ID');
});

test('a kept id is sent back and an asked wait is waited', () => {
    const kept = Reconnect.resuming('42').withRetry(1500);
    expect([kept.header(), kept.lastEventId, kept.retry, kept.wait(3000)]).toEqual([
        ['Last-Event-ID', '42'],
        '42',
        1500,
        1500,
    ]);
});

test('an id no header carries is kept by its event and not for the next connection', () => {
    const parser = new Parser(new Limits(), Reconnect.resuming('a\tb'));
    const events: Event[] = [];
    parser.feed(utf8('id: 7 8\n\nid: 9 \ndata: a\n\n'), events);
    expect(events[0]?.id).toBe('9 ');
    expect(parser.finish().header()).toEqual(['Last-Event-ID', '7 8']);
});

test('a resumed parser carries the id and the wait', () => {
    const parser = new Parser(new Limits(), Reconnect.resuming('9').withRetry(10));
    const events: Event[] = [];
    parser.feed(utf8('data: a\n\n'), events);
    expect(events[0]?.id).toBe('9');
    expect(parser.finish().retry).toBe(10);
});

test('a refused stream is read no further and says the same each time', () => {
    const parser = new Parser(new Limits().line(4).event(100).held(100));
    const events: Event[] = [];
    parser.feed(utf8('data\n\n'), events);
    const refused = thrown(() => {
        parser.feed(utf8('data: 12345\n\ndata\n\n'), events);
    });
    expect(refused).toBeInstanceOf(SseError);
    expect([(refused as SseError).kind, (refused as SseError).limit]).toEqual(['line_too_long', 4]);
    expect((refused as SseError).message).toBe('the stream has a line longer than 4 bytes');
    expect((refused as SseError).name).toBe('SseError');
    expect(events).toHaveLength(1);
    const again = thrown(() => {
        parser.feed(utf8('data\n\n'), events);
    });
    expect([(again as SseError).kind, (again as SseError).limit]).toEqual(['line_too_long', 4]);
    expect(events).toHaveLength(1);
});

test('each reason says what it means with its limit', () => {
    const said = (made: () => unknown): string => (thrown(made) as SseError).message;
    expect(
        said(() => {
            new Parser(new Limits().event(5)).feed(utf8('data: 123456\n'), []);
        }),
    ).toBe('the stream has an event larger than 5 bytes');
    expect(
        said(() => {
            new Parser(new Limits().held(6)).feed(utf8('data: 123456'), []);
        }),
    ).toBe('the stream asks to hold more than 6 bytes');
    expect(new SseError('line_too_long', 1).message).toBe(
        'the stream has a line longer than 1 byte',
    );
    expect(new SseError('event_too_large', 1).message).toBe(
        'the stream has an event larger than 1 byte',
    );
    expect(new SseError('held_too_much', 1).message).toBe(
        'the stream asks to hold more than 1 byte',
    );
    expect(said(() => new Frame().id('\n'))).toBe('the id holds a line break');
    expect(said(() => new Frame().id('\0'))).toBe('the id holds NUL');
    expect(said(() => Reconnect.resuming('7 '))).toBe('the id cannot be sent back in a header');
    expect(said(() => new Frame().name('\r'))).toBe('the event name holds a line break');
    expect(said(() => new Frame().retry(2 ** 53))).toBe('the retry is longer than a reader takes');
});

test('nothing that walks an event, a frame or a parser shows the data', () => {
    const event = new Event('note', 'sk_live_secret', '7');
    expect(event.data).toBe('sk_live_secret');
    const frame = Frame.message('sk_live_secret').comment('sk_live_secret');
    const parser = new Parser();
    parser.feed(utf8('data: sk_live_secret\n'), []);
    for (const held of [event, frame, parser]) {
        expect(inspect(held, { showHidden: true, depth: 9 })).not.toContain('sk_live_secret');
        expect(JSON.stringify(held)).not.toContain('sk_live_secret');
    }
});

test('an empty chunk between a carriage return and its line feed leaves them one line end', () => {
    const parser = new Parser();
    const events: Event[] = [];
    for (const chunk of ['data: a\r', '', '\ndata: b\n\n']) {
        parser.feed(utf8(chunk), events);
    }
    expect(events.map((event) => event.data)).toEqual(['a\nb']);
});

test('what a line sets is kept when its chunk is filled again', () => {
    const parser = new Parser();
    const events: Event[] = [];
    const chunk = utf8('event: a\nid: b\ndata: c\n');
    parser.feed(chunk, events);
    chunk.fill(0x78);
    parser.feed(utf8('\n'), events);
    expect(events.map((event) => [event.name, event.id, event.data])).toEqual([['a', 'b', 'c']]);
});

test('a field of no known name asks for no wait, whatever its value', () => {
    const parser = new Parser();
    parser.feed(utf8('wait: 5\n:7\n\n'), []);
    expect(parser.finish().retry).toBeUndefined();
});

test('a wait no reader takes says why', () => {
    expect(() => new Frame().retry(-1)).toThrow(
        new RangeError('a wait is a whole number of milliseconds, and not negative'),
    );
});
