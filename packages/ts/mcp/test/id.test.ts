import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { http } from '../src/index.ts';
import { MOST_STREAM } from '../src/http/id.ts';
import { refusal } from './acme.ts';

const { EventId, SessionId } = http;

test('a session id is drawn from 32 random bytes, in hex', () => {
    let asked = 0;
    const id = SessionId.draw((bytes) => {
        asked = bytes.length;
        bytes.forEach((_, at) => {
            bytes[at] = at;
        });
    });
    expect(asked).toBe(32);
    expect(id.expose()).toBe('000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f');
    const other = SessionId.draw();
    expect(other.expose()).toMatch(/^[\da-f]{64}$/);
    expect(other.sameAs(SessionId.draw())).toBe(false);
    expect(
        refusal(() =>
            SessionId.draw(() => {
                throw new RangeError('none');
            }),
        ),
    ).toEqual(['unrandom', undefined]);
});

test('a session id is visible ASCII, within its bound', () => {
    const longest = 'a'.repeat(128);
    expect(http.MOST_SESSION_ID).toBe(128);
    for (const id of ['a', '!', '~', 'abc-DEF_123', longest]) {
        expect(SessionId.read(id).expose()).toBe(id);
    }
    for (const id of ['', `${longest}a`, 'a b', ' ', 'a\n', 'a\u0000', '\u007f', 'é', 'a\tb']) {
        expect(
            refusal(() => SessionId.read(id)),
            id,
        ).toEqual(['bad_session', undefined]);
    }
});

test('a session id is compared whole and printed nowhere', () => {
    const id = SessionId.read('hunter2');
    expect(id.sameAs(SessionId.read('hunter2'))).toBe(true);
    expect(id.sameAs(SessionId.read('hunter3'))).toBe(false);
    expect(id.sameAs(SessionId.read('hunter'))).toBe(false);
    expect(id.header().expose()).toBe('hunter2');
    expect([id.redacted(), String(id), inspect(id), JSON.stringify(id)]).toEqual([
        '[REDACTED]',
        '[REDACTED]',
        '[REDACTED]',
        '"[REDACTED]"',
    ]);
    const shown = `${inspect(id)} ${inspect({ id }, { depth: 9, showHidden: true })}`;
    expect(shown).not.toContain('hunter2');
    expect(`${inspect(id.header())} ${JSON.stringify([id.header()])}`).not.toContain('hunter2');
});

test('an event id is its stream and its place, each written the one way', () => {
    const id = EventId.read('3-7');
    expect([id.stream, id.sequence, id.toString(), String(new EventId(0, 1))]).toEqual([
        3,
        7,
        '3-7',
        '0-1',
    ]);
    expect(EventId.read('0-0').toString()).toBe('0-0');
    expect(MOST_STREAM).toBe(4_294_967_295);
    expect(EventId.read('4294967295-9007199254740991')).toEqual(
        new EventId(4_294_967_295, 9_007_199_254_740_991),
    );
    for (const text of [
        '',
        'x',
        '3',
        '37',
        '3-',
        '-7',
        '-',
        '3-07',
        '03-7',
        '3-7-1',
        '3--7',
        ' 3-7',
        '3-7 ',
        '3_7',
        '4294967296-1',
        '1-9007199254740992',
        '3-x',
        'x-7',
    ]) {
        expect(
            refusal(() => EventId.read(text)),
            text,
        ).toEqual(['bad_event_id', undefined]);
    }
});
