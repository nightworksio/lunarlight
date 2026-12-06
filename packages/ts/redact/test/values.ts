// Values that JSON cannot write, or writes otherwise than JavaScript holds them, each made anew for
// every redactor that reads it: what the package settles itself before a module is asked.

/** A function and a symbol, the same in every case, which compare by who they are. */
const call = (): number => 1;
const symbol = Symbol('ok');

/** Each case by what it shows, made anew each time, since a redactor may meet a value once. */
export const VALUES: Readonly<Record<string, () => unknown>> = {
    'what JSON cannot write is left as it is, and removed under a key': () => {
        // A list with a hole between its first and its last.
        const list: number[] = [];
        list[0] = 1;
        list[2] = 3;
        return {
            n: Number.NaN,
            up: Number.POSITIVE_INFINITY,
            down: Number.NEGATIVE_INFINITY,
            zero: -0,
            big: 12n,
            small: -12n,
            none: undefined,
            call,
            symbol,
            list,
            password: undefined,
            test_pass: Number.NaN,
            up_pass: Number.POSITIVE_INFINITY,
            run_pass: 12n,
            low_pass: -12n,
            pwd: call,
            token: null,
            spass: null,
            done: true,
        };
    },
    'bytes and what leads back to itself are the marker, and counted under a key': () => {
        const loop: Record<string, unknown> = { name: 'loop' };
        loop['self'] = loop;
        loop['password'] = loop;
        loop['list'] = [loop];
        return {
            loop,
            bytes: new Uint8Array([1]),
            password: new Uint8Array([2]),
            view: new DataView(new ArrayBuffer(1)),
        };
    },
    'what is 256 deep is the marker, and counted as overlong': () => {
        let deep: unknown = { password: 'hunter2', list: [{ token: 'a' }] };
        for (let depth = 0; depth < 254; depth++) {
            deep = [deep];
        }
        return { deep };
    },
    'a toJSON is asked with the name it is under, and its answer is redacted': () => ({
        when: new Date(0),
        told: { toJSON: (key: string) => `password=${key}` },
        list: [{ toJSON: (key: string) => key }],
        self: {
            toJSON(this: object) {
                return this;
            },
        },
    }),
    'fields keep their order, and a name with a credential in it is renamed in its place': () =>
        JSON.parse(
            '{"b":1,"password=hunter2":"x","a":"token=abc","2":"two","password=[REDACTED]":"y","__proto__":"proto","token=c":{"d":1},"token=e":["f"]}',
        ) as unknown,
    'a name and a text with half a character keep it where nothing changes': () => ({
        ['half \ud800']: 'half \udc00',
        ['other \udc00 password=a']: 'half \udc00 password=a',
    }),
    'what is not a list or an object is read as it is': () => 'password=hunter2',
    'nothing is nothing': () => undefined,
};

/** Texts with half a character, where something fires and where nothing does. */
export const TEXTS: readonly string[] = ['half \ud800', 'half \udc00 password=a', '﻿x', ''];

/** `value` as JSON, in the order of its fields, with what JSON leaves out named, to compare by. */
export function written(value: unknown): string {
    return JSON.stringify(value, (_, held: unknown) =>
        typeof held === 'bigint' || typeof held === 'symbol' || typeof held === 'function'
            ? `${typeof held}:${String(held)}`
            : held === undefined
              ? 'undefined'
              : held,
    );
}
