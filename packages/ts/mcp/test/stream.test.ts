import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Limits, http } from '../src/index.ts';
import { refusal } from './acme.ts';

const { EventId, Stream } = http;

/** The frame of the event at `place` of stream 3 that says `data`. */
function frame(place: number, data: string): string {
    return `id: 3-${String(place)}\ndata: ${data}\n\n`;
}

/** The events of `stream` after the one `last` names. */
function after(stream: http.Stream, last: string): string[] {
    return stream.replay(EventId.read(last));
}

test('events are numbered from one, and a stream shows what it holds', () => {
    const stream = new Stream(3);
    expect([stream.number(), stream.kept()]).toEqual([3, 0]);
    expect(stream.expose()).toBe('{"stream":3,"next":1,"floor":0,"kept":[]}');
    expect(stream.event('{}')).toBe(frame(1, '{}'));
    expect(stream.event('[1]')).toBe(frame(2, '[1]'));
    expect(stream.kept()).toBe(2);
    expect(stream.expose()).toBe('{"stream":3,"next":3,"floor":0,"kept":[[1,"{}"],[2,"[1]"]]}');
    expect(JSON.stringify(stream)).toBe('{"number":3,"next":3,"floor":0,"kept":2}');
    expect(inspect(stream)).toBe('Stream { number: 3, next: 3, floor: 0, kept: 2 }');
    expect(new Stream(0).event('a')).toBe('id: 0-1\ndata: a\n\n');
    expect(new Stream(4_294_967_295).number()).toBe(4_294_967_295);
    for (const none of [-1, 1.5, 4_294_967_296, Number.NaN]) {
        expect(() => new Stream(none)).toThrow(
            new RangeError(
                `a stream's number is a count from 0 to 4294967295, not ${String(none)}`,
            ),
        );
    }
    const secret = new Stream(3);
    secret.event('hunter2');
    expect(`${inspect(secret, { depth: 9 })} ${JSON.stringify(secret)}`).not.toContain('hunter2');
});

test('a stream is primed with an event of no data from 2025-11-25', () => {
    const stream = new Stream(3);
    expect(stream.prime('2025-03-26')).toBeUndefined();
    expect(stream.prime('2025-06-18')).toBeUndefined();
    expect(stream.prime('2025-11-25')).toBe('id: 3-1\ndata:\n\n');
    expect(stream.expose()).toBe('{"stream":3,"next":2,"floor":0,"kept":[]}');
    expect(stream.event('a')).toBe(frame(2, 'a'));
    expect(after(stream, '3-1')).toEqual([frame(2, 'a')]);
});

test('a client that resumes is sent what it missed', () => {
    const stream = new Stream(3);
    const [a, b, c] = ['a', 'b', 'c'].map((data) => stream.event(data));
    expect(after(stream, '3-1')).toEqual([b, c]);
    expect(after(stream, '3-0')).toEqual([a, b, c]);
    expect(after(stream, '3-2')).toEqual([c]);
    expect(after(stream, '3-3')).toEqual([]);
    for (const other of ['2-1', '4-1', '3-4', '0-0']) {
        expect(
            refusal(() => after(stream, other)),
            other,
        ).toEqual(['forgotten', undefined]);
    }
    expect(refusal(() => after(new Stream(3), '3-1'))).toEqual(['forgotten', undefined]);
    expect(after(new Stream(3), '3-0')).toEqual([]);
});

test('the oldest events are forgotten, by their count and by their bytes', () => {
    const counted = new Stream(3, new Limits().events(2).held(64));
    for (const data of ['a', 'b', 'c', 'd']) {
        counted.event(data);
    }
    expect(counted.kept()).toBe(2);
    expect(refusal(() => after(counted, '3-1'))).toEqual(['forgotten', undefined]);
    expect(refusal(() => after(counted, '3-0'))).toEqual(['forgotten', undefined]);
    expect(after(counted, '3-2')).toEqual([frame(3, 'c'), frame(4, 'd')]);
    expect(after(counted, '3-3')).toEqual([frame(4, 'd')]);
    expect(counted.expose()).toBe('{"stream":3,"next":5,"floor":2,"kept":[[3,"c"],[4,"d"]]}');

    const sized = new Stream(3, new Limits().events(8).held(4));
    sized.event('ab');
    sized.event('cd');
    expect(after(sized, '3-0')).toEqual([frame(1, 'ab'), frame(2, 'cd')]);
    sized.event('e');
    expect(refusal(() => after(sized, '3-0'))).toEqual(['forgotten', undefined]);
    expect(after(sized, '3-1')).toEqual([frame(2, 'cd'), frame(3, 'e')]);
    // A message is counted by its bytes: two characters here are four.
    sized.event('éé');
    expect(sized.expose()).toBe('{"stream":3,"next":5,"floor":3,"kept":[[4,"éé"]]}');
    // One longer than the bound is written and not kept.
    expect(sized.event('fghij')).toBe(frame(5, 'fghij'));
    expect(refusal(() => after(sized, '3-4'))).toEqual(['forgotten', undefined]);
    expect(after(sized, '3-5')).toEqual([]);
    expect(sized.expose()).toBe('{"stream":3,"next":6,"floor":5,"kept":[]}');
    expect(sized.event('ab')).toBe(frame(6, 'ab'));
    expect(sized.event('c')).toBe(frame(7, 'c'));
    expect(sized.expose()).toBe('{"stream":3,"next":8,"floor":5,"kept":[[6,"ab"],[7,"c"]]}');

    const none = new Stream(3, new Limits().events(0));
    none.event('a');
    expect(none.expose()).toBe('{"stream":3,"next":2,"floor":1,"kept":[]}');
});

test('a stream is restored from what it showed, and goes on', () => {
    const limits = new Limits().events(2).held(64);
    const state = String.raw`{"stream":3,"next":4,"floor":1,"kept":[[2,"{\"b\":1}"],[3,"c"]]}`;
    const stream = Stream.restore(state, limits);
    expect(stream.expose()).toBe(state);
    expect([stream.number(), stream.kept()]).toEqual([3, 2]);
    expect(stream.event('d')).toBe(frame(4, 'd'));
    expect(after(stream, '3-2')).toEqual([frame(3, 'c'), frame(4, 'd')]);
    expect(refusal(() => after(stream, '3-1'))).toEqual(['forgotten', undefined]);
    expect(stream.expose()).toBe('{"stream":3,"next":5,"floor":2,"kept":[[3,"c"],[4,"d"]]}');
    // What is restored is held to the bytes it was given with: one more byte forgets the oldest.
    const tight = new Limits().events(2).held(4);
    const full = Stream.restore(
        '{"stream":1,"next":4,"floor":1,"kept":[[2,"ab"],[3,"cd"]]}',
        tight,
    );
    full.event('');
    expect(full.expose()).toBe('{"stream":1,"next":5,"floor":2,"kept":[[3,"cd"],[4,""]]}');
    const sized = Stream.restore(
        '{"stream":1,"next":4,"floor":1,"kept":[[2,"ab"],[3,"cd"]]}',
        new Limits().events(3).held(4),
    );
    sized.event('e');
    expect(sized.expose()).toBe('{"stream":1,"next":5,"floor":2,"kept":[[3,"cd"],[4,"e"]]}');
    for (const whole of [
        '{"stream":0,"next":1,"floor":0,"kept":[]}',
        '{"stream":4294967295,"next":9007199254740992,"floor":9007199254740990,' +
            '"kept":[[9007199254740991,"a"]]}',
        ' { "kept" : [ ] , "floor" : 0 , "next" : 1 , "stream" : 7 } ',
    ]) {
        expect(Stream.restore(whole).expose()).toBe(
            whole.includes(' ') ? '{"stream":7,"next":1,"floor":0,"kept":[]}' : whole,
        );
    }
});

test('a stream counts no further than an id can', () => {
    const stream = Stream.restore('{"stream":1,"next":9007199254740991,"floor":0,"kept":[]}');
    expect(stream.event('a')).toBe('id: 1-9007199254740991\ndata: a\n\n');
    expect(refusal(() => stream.event('b'))).toEqual(['too_many', undefined]);
    expect(refusal(() => stream.prime('2025-11-25'))).toEqual(['too_many', undefined]);
    expect(stream.prime('2025-06-18')).toBeUndefined();
    expect(stream.expose()).toBe(
        '{"stream":1,"next":9007199254740992,"floor":0,"kept":[[9007199254740991,"a"]]}',
    );
});

test('a state that is not what a stream writes is refused', () => {
    const limits = new Limits().events(2).held(4);
    for (const state of [
        '{"stream":1,"next":1,"floor":1,"kept":[]}',
        '{"stream":1,"next":2,"floor":-1,"kept":[]}',
        '{"stream":1,"next":1,"floor":0,"kept":[],"more":1}',
        '{"stream":1,"next":1,"next":1,"floor":0,"kept":[]}',
        '{"stream":1,"next":0,"floor":0,"kept":[]}',
        '{"stream":1,"next":9007199254740993,"floor":0,"kept":[]}',
        '{"stream":1,"next":2,"floor":9007199254740992,"kept":[]}',
        '{"stream":1,"next":1.0,"floor":0,"kept":[]}',
        '{"stream":"1","next":1,"floor":0,"kept":[]}',
        '{"stream":1,"next":"1","floor":0,"kept":[]}',
        '{"stream":1,"next":1,"floor":"0","kept":[]}',
        '{"stream":4294967296,"next":1,"floor":0,"kept":[]}',
        '[]',
        '{"stream":1,"next":4,"floor":0,"kept":[[1,2]]}',
        '{"stream":1,"next":4,"floor":0,"kept":[1]}',
        '{"stream":1,"next":4,"floor":0,"kept":[[1]]}',
        '{"stream":1,"next":4,"floor":0,"kept":[["1","a"]]}',
        '{"stream":1,"next":4,"floor":0,"kept":[[1.0,"a"]]}',
        '{"stream":1,"next":4,"floor":0,"kept":[[2,"a"],[2,"b"]]}',
        '{"stream":1,"next":4,"floor":0,"kept":{}}',
        '{"stream":1,"next":4,"floor":0,"kept":{"1":"a"}}',
        '{"stream":1,"next":4,"floor":1,"kept":[[1,"a"]]}',
        '{"stream":1,"next":3,"floor":0,"kept":[[3,"a"]]}',
        '{"stream":1,"next":9,"floor":0,"kept":[[1,"abc"],[2,"de"]]}',
        '{"stream":1,"next":9,"floor":0,"kept":[[1,"a"],[2,"b"],[3,"c"]]}',
        '{"stream":1,"next":4,"floor":0,"kept":[[2,"a"],[1,"b"]]}',
        '{"stream":1,"next":4,"floor":0,"kept":[[1,"a",3]]}',
        '{"stream":1,"next":4,"floor":0,"kept":[{"0":1,"1":"a"}]}',
        '{"stream":1,"next":1,"kept":[]}',
        '{"stream":1,"next":1,"floor":0}',
        '{"stream":1,"floor":0,"kept":[]}',
        '{"next":1,"floor":0,"kept":[]}',
        '',
        '{',
    ]) {
        expect(
            refusal(() => Stream.restore(state, limits)),
            state,
        ).toEqual(['bad_state', undefined]);
    }
    // As much as the limits take is taken, and a state is read within the bytes of a message.
    const most = '{"stream":1,"next":4,"floor":1,"kept":[[2,"ab"],[3,"cd"]]}';
    expect(Stream.restore(most, limits).expose()).toBe(most);
    expect(refusal(() => Stream.restore(most, limits.bytes(most.length - 1)))).toEqual([
        'bad_state',
        undefined,
    ]);
    expect(Stream.restore(most, limits.bytes(most.length)).kept()).toBe(2);
});

test('a wait is said in milliseconds, as far as a stream can say one', () => {
    expect(http.retry(1500)).toBe('retry: 1500\n\n');
    expect(http.retry(0)).toBe('retry: 0\n\n');
    expect(http.retry(9_007_199_254_740_991)).toBe('retry: 9007199254740991\n\n');
    expect(refusal(() => http.retry(9_007_199_254_740_992))).toEqual(['bad_retry', undefined]);
    expect(() => http.retry(-1)).toThrow(RangeError);
    expect(() => http.retry(1.5)).toThrow(RangeError);
});
