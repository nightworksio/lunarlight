import { base64 } from '@nightworksio/lunarlight-encoding';
import { describe, expect, test } from 'vitest';

import { count, hundredths, member, objectOf, optional, stringOf } from '../src/frame.ts';
import {
    Address,
    BrowserError,
    type Effect,
    Limits,
    MOST_COORDINATE,
    MOST_MARKER,
    MOST_NAME,
    MOST_PAGES,
    MOST_SCALE,
    MOST_SIDE,
    MOST_URL,
    type Options,
    Plan,
    type Protocol,
    SIGNATURE,
    Shots,
    bidi,
    cdp,
    isMarker,
    isName,
    read,
} from '../src/index.ts';
import { measured, png } from '../src/page.ts';

/** The kind and the offset `call` throws. */
function refused(call: () => unknown): [string, number | undefined] {
    try {
        call();
    } catch (error) {
        const { kind, offset } = error as BrowserError;
        return [kind, offset];
    }
    throw new Error('it was not refused');
}

const PNG: string = base64(Uint8Array.from(SIGNATURE));

describe('an error', () => {
    test('says its reason and where, and nothing of the frame', () => {
        const plain = new BrowserError('closed');
        expect([plain.name, plain.kind, plain.offset]).toEqual([
            'BrowserError',
            'closed',
            undefined,
        ]);
        expect(plain.message).toBe('the connection to the browser ended');
        expect(new BrowserError('unreadable', 7).message).toBe('the frame is not JSON, at byte 7');
        expect(new BrowserError('bad_url', 0).message).toBe(
            "the page's address is no http or https URL a run takes, at page 0",
        );
    });
});

describe('a frame', () => {
    test('is one object within its limits, each member once', () => {
        expect(read('{"id": 1}').kind).toBe('object');
        expect(refused(() => read('{'))).toEqual(['unreadable', 1]);
        expect(refused(() => read('[]'))).toEqual(['malformed', 0]);
        expect(refused(() => read('{"id": 1, "id": 2}'))).toEqual(['repeated', 10]);
        const small = new Limits().bytes(8);
        expect(refused(() => read('{"id": 10}', small))).toEqual(['too_large', 8]);
        expect(refused(() => read('{"d":{}}', small.depth(1)))).toEqual(['too_deep', 5]);
        expect(read('{"id": 1}', small.bytes(9)).span).toEqual([0, 9]);
        expect([new Limits().mostBytes(), new Limits().mostDepth()]).toEqual([
            64 * 1024 * 1024,
            64,
        ]);
    });

    test('is read a member at a time, each as what it is', () => {
        const root = read('{"s": "t", "n": 7, "o": {"k": "v"}, "f": 1.5, "big": 9007199254740992}');
        expect(member(root, 'missing')).toBeUndefined();
        expect(member(member(root, 's'), 'k')).toBeUndefined();
        expect(member(undefined, 'k')).toBeUndefined();
        expect([stringOf(root, 's'), stringOf(root, 'n'), stringOf(root, 'missing')]).toEqual([
            't',
            undefined,
            undefined,
        ]);
        expect(stringOf(objectOf(root, 'o'), 'k')).toBe('v');
        expect(objectOf(root, 's')).toBeUndefined();
        expect(['n', 's', 'f', 'big'].map((key) => count(member(root, key)))).toEqual([
            7,
            undefined,
            undefined,
            undefined,
        ]);
        expect(count(member(read('{"n": 9007199254740991}'), 'n'))).toBe(9007199254740991);
        expect(count(member(read('{"n": -1}'), 'n'))).toBeUndefined();
        expect(optional(root, 'missing', count)).toBeUndefined();
        expect(optional(root, 'n', count)).toBe(7);
        expect(refused(() => optional(root, 's', count))).toEqual(['malformed', 6]);
    });

    test('writes hundredths as JSON writes a number', () => {
        expect([25, 100, 110, 125, 150, 200, 205, 800].map(hundredths)).toEqual([
            '0.25',
            '1',
            '1.1',
            '1.25',
            '1.5',
            '2',
            '2.05',
            '8',
        ]);
    });
});

describe('a command and a message', () => {
    test('of the DevTools Protocol', () => {
        expect(cdp.command(1, undefined, 'Target.createTarget', '{}')).toBe(
            '{"id":1,"method":"Target.createTarget","params":{}}',
        );
        expect(cdp.command(7, 'a"b', 'Page.enable', '{}')).toBe(
            '{"id":7,"method":"Page.enable","params":{},"sessionId":"a\\"b"}',
        );
        const heard = (frame: string) => cdp.message(read(frame));
        expect(heard('{"id":2,"result":{},"sessionId":"S"}')).toMatchObject({
            is: 'reply',
            id: 2,
            session: 'S',
        });
        expect(heard('{"id":2,"error":{"code":-32000},"result":{}}')).toEqual({
            is: 'failure',
            id: 2,
            session: undefined,
            code: '-32000',
        });
        expect(heard('{"id":2,"error":{"code":"x"}}')).toMatchObject({ code: undefined });
        expect(heard('{"method":"Page.x"}')).toEqual({
            is: 'event',
            method: 'Page.x',
            session: undefined,
            params: undefined,
        });
        expect(heard('{"method":"Page.x","params":{"a":1}}').is).toBe('event');
        for (const [frame, at] of [
            ['{"id":"7","result":{}}', 6],
            ['{"id":7}', 0],
            ['{"id":7,"result":[]}', 0],
            ['{"id":7,"error":"no","result":"no"}', 0],
            ['{"params":{}}', 0],
            ['{"method":7}', 0],
            ['{"method":"Page.x","params":[1]}', 28],
            ['{"method":"Page.x","sessionId":7}', 31],
            ['{"id":null,"method":"Page.x"}', 6],
        ] as const) {
            expect(refused(() => heard(frame))).toEqual(['malformed', at]);
        }
    });

    test('of WebDriver BiDi', () => {
        expect(bidi.command(3, 'browsingContext.create', '{"type":"tab"}')).toBe(
            '{"id":3,"method":"browsingContext.create","params":{"type":"tab"}}',
        );
        const heard = (frame: string) => bidi.message(read(frame));
        expect(heard('{"type":"success","id":5,"result":{}}')).toMatchObject({
            is: 'reply',
            id: 5,
            session: undefined,
        });
        const failed = (id: string) => heard(`{"type":"error"${id},"error":"no such frame"}`);
        expect(failed(',"id":1')).toEqual({
            is: 'failure',
            id: 1,
            session: undefined,
            code: 'no such frame',
        });
        for (const id of [',"id":null', '']) {
            const message = failed(id);
            expect(message.is === 'failure' ? message.id : message.is).toBeUndefined();
        }
        expect(heard('{"type":"event","method":"m","params":{}}')).toMatchObject({
            is: 'event',
            method: 'm',
            session: undefined,
        });
        for (const [frame, at] of [
            ['{"type":"reply","id":1,"result":{}}', 0],
            ['{"id":1,"result":{}}', 0],
            ['{"type":"success","result":{}}', 0],
            ['{"type":"success","id":"5","result":{}}', 23],
            ['{"type":"success","id":5,"result":7}', 0],
            ['{"type":"success","id":5}', 0],
            ['{"type":"error","id":"5","error":"e"}', 21],
            ['{"type":"error","id":5}', 0],
            ['{"type":"event","method":"m"}', 0],
            ['{"type":"event","params":{}}', 0],
            ['{"type":"event","method":7,"params":{}}', 0],
        ] as const) {
            expect(refused(() => heard(frame))).toEqual(['malformed', at]);
        }
    });
});

describe('a plan', () => {
    const one = ['https://a.example/'];
    const kind = (urls: readonly string[], options?: Options) =>
        refused(() => new Plan(urls, options));

    test('names one page at least and no more than a run takes', () => {
        expect(kind([])).toEqual(['no_pages', undefined]);
        const many = (pages: number) =>
            Array.from({ length: pages }, (_, page) => `https://a.example/${page}`);
        expect(new Plan(many(MOST_PAGES)).urls).toHaveLength(MOST_PAGES);
        expect(kind(many(MOST_PAGES + 1))).toEqual(['too_many_pages', undefined]);
        expect(kind([...many(MOST_PAGES), 'file:///x'])).toEqual(['too_many_pages', undefined]);
        expect(kind(['file:///x', ...many(MOST_PAGES)])).toEqual(['bad_url', 0]);
    });

    test('takes an http or https address with no login, as a browser reads it', () => {
        const plan = new Plan(['HTTP://A.example', 'https://b.example/x?token=t-1#top']);
        expect(plan.urls.map((url) => url.expose())).toEqual([
            'http://a.example/',
            'https://b.example/x?token=t-1#top',
        ]);
        for (const url of [
            'file:///etc/passwd',
            'wss://a.example/',
            'https://u:p@a.example/',
            '',
        ]) {
            expect(kind([...one, url])).toEqual(['bad_url', 1]);
            expect(Address.read(url)).toBeUndefined();
        }
        const long = (bytes: number) => `https://a.example/${'a'.repeat(bytes - 18)}`;
        expect(Address.read(long(MOST_URL))?.expose()).toHaveLength(MOST_URL);
        expect(Address.read(long(MOST_URL + 1))).toBeUndefined();
        expect(Address.read(`https://a.example/${'é'.repeat(1016)}`)).toBeUndefined();
    });

    test('shows an address without its query and its fragment', () => {
        const [query, fragment, plain] = new Plan([
            'https://a.example/x?token=t-1#top',
            'https://a.example/y#frag-2',
            'https://a.example/z',
        ]).urls;
        expect([query?.shown(), String(fragment), plain?.toJSON()]).toEqual([
            'https://a.example/x',
            'https://a.example/y',
            'https://a.example/z',
        ]);
        expect(JSON.stringify({ query })).toBe('{"query":"https://a.example/x"}');
    });

    test('takes a marker, a viewport and a scale within their bounds', () => {
        for (const marker of ['a', 'data-shot', 'data-shot-2', 'd'.repeat(MOST_MARKER)]) {
            expect(isMarker(marker)).toBe(true);
        }
        for (const marker of [
            '',
            '-a',
            '2a',
            'A',
            'a_b',
            'a b',
            'a]',
            'aé',
            'a\n',
            'xA',
            'd'.repeat(65),
        ]) {
            expect(isMarker(marker)).toBe(false);
        }
        expect(new Plan(one, { marker: 'data-part' }).marker).toBe('data-part');
        expect(kind(one, { marker: 'data-Part' })).toEqual(['bad_marker', undefined]);
        expect(new Plan(one, { viewport: [1, MOST_SIDE] }).viewport).toEqual([1, MOST_SIDE]);
        expect(new Plan(one, { viewport: [MOST_SIDE, 1] }).viewport).toEqual([MOST_SIDE, 1]);
        for (const viewport of [
            [0, 1],
            [1, 0],
            [MOST_SIDE + 1, 1],
            [1, MOST_SIDE + 1],
            [1.5, 1],
        ] as const) {
            expect(kind(one, { viewport })).toEqual(['bad_viewport', undefined]);
        }
        expect([
            new Plan(one, { scale: 25 }).scale,
            new Plan(one, { scale: MOST_SCALE }).scale,
        ]).toEqual([25, 800]);
        for (const scale of [24, MOST_SCALE + 1, 100.5]) {
            expect(kind(one, { scale })).toEqual(['bad_scale', undefined]);
        }
    });

    test('is the defaults where nothing is set, and what is set otherwise', () => {
        const plain = new Plan(one);
        expect([plain.marker, plain.viewport, plain.scale, plain.wait]).toEqual([
            'data-shot',
            [1280, 800],
            100,
            'loaded',
        ]);
        expect([plain.settle, plain.within, plain.mostElements]).toEqual([0, 30_000, 64]);
        expect(plain.limits.mostBytes()).toBe(64 * 1024 * 1024);
        const limits = new Limits().bytes(1024);
        const set = new Plan(one, {
            wait: 'parsed',
            settle: 5,
            within: 9,
            mostElements: 3,
            limits,
        });
        expect([set.wait, set.settle, set.within, set.mostElements, set.limits]).toEqual([
            'parsed',
            5,
            9,
            3,
            limits,
        ]);
    });

    test('takes a name a file may have anywhere', () => {
        for (const name of ['a', 'A-b_c.9', 'a.', 'a..b', '-', '_', '9', 'n'.repeat(MOST_NAME)]) {
            expect(isName(name)).toBe(true);
        }
        for (const name of [
            '',
            '.',
            '..',
            '.a',
            'a/b',
            'a\\b',
            'a b',
            'é',
            'a:b',
            'a\n',
            '/a',
            'n'.repeat(65),
        ]) {
            expect(isName(name)).toBe(false);
        }
    });
});

describe('what a page wrote', () => {
    const url = new Plan(['https://a.example/x?token=t-1']).urls[0];
    const measure = (text: string, most = 64) => {
        if (url === undefined) {
            throw new Error('the plan has a page');
        }
        return measured(3, url, text, most, new Limits());
    };
    const listed = (elements: string, most?: number) =>
        measure(`{"width":1280,"height":800,"elements":${elements}}`, most);

    test('is a capture where it is strict base64 of a PNG', () => {
        const bytes = Uint8Array.from([...SIGNATURE, 7]);
        expect(png(base64(bytes))).toEqual(bytes);
        expect(png(PNG)).toHaveLength(8);
        expect(png(base64(bytes.subarray(0, 7)))).toBeUndefined();
        expect(png(base64(bytes.subarray(1)))).toBeUndefined();
        expect(png(`${PNG}\n`)).toBeUndefined();
        expect(png('')).toBeUndefined();
        for (let at = 0; at < 8; at += 1) {
            const wrong = Uint8Array.from(SIGNATURE);
            wrong[at] = 0;
            expect(png(base64(wrong))).toBeUndefined();
        }
    });

    test('is a page as large as it says, up to what a capture holds', () => {
        const sized = (width: number, height: number) => {
            const page = measure(`{"width":${width},"height":${height},"elements":[]}`, 0);
            return typeof page === 'string' ? page : [page.width, page.height, page.truncated];
        };
        expect(listed('[]')).toEqual({
            index: 3,
            url,
            width: 1280,
            height: 800,
            truncated: false,
            png: new Uint8Array(),
            elements: [],
        });
        expect(sized(MOST_SIDE, MOST_SIDE)).toEqual([MOST_SIDE, MOST_SIDE, false]);
        expect(sized(MOST_SIDE + 1, 1)).toEqual([MOST_SIDE, 1, true]);
        expect(sized(1, MOST_SIDE + 1)).toEqual([1, MOST_SIDE, true]);
        expect(sized(MOST_COORDINATE, 1)).toEqual([MOST_SIDE, 1, true]);
        expect(sized(MOST_COORDINATE + 1, 1)).toBe('bad_rect');
        expect(sized(1, MOST_COORDINATE + 1)).toBe('bad_rect');
        expect([sized(0, 1), sized(1, 0), sized(-1, 1), sized(1.5, 1)]).toEqual([
            'bad_measure',
            'bad_measure',
            'bad_measure',
            'bad_measure',
        ]);
    });

    test('is each element cut to the page, or kept with why it is not shot', () => {
        const page = listed(
            '[["in",10,20,30,40],["zero-wide",10,20,0,40],["zero-high",10,20,30,0],' +
                '["left",-30,0,30,10],["above",0,-10,30,10],["right",1280,0,1,1],["below",0,800,1,1],' +
                '["cut",-5,-6,10,10],["over",1275,795,10,10],["none",-0,-0,0,1]]',
        );
        const rect = (x: number, y: number, width: number, height: number) => ({
            x,
            y,
            width,
            height,
        });
        const shot = (name: string, at: object, skipped?: string) => ({
            name,
            rect: at,
            skipped,
            png: undefined,
        });
        expect(typeof page === 'string' ? page : page.elements).toEqual([
            shot('in', rect(10, 20, 30, 40)),
            shot('zero-wide', rect(10, 20, 0, 40), 'zero_size'),
            shot('zero-high', rect(10, 20, 30, 0), 'zero_size'),
            shot('left', rect(-30, 0, 30, 10), 'off_page'),
            shot('above', rect(0, -10, 30, 10), 'off_page'),
            shot('right', rect(1280, 0, 1, 1), 'off_page'),
            shot('below', rect(0, 800, 1, 1), 'off_page'),
            shot('cut', rect(0, 0, 5, 4)),
            shot('over', rect(1275, 795, 5, 5)),
            shot('none', rect(0, 0, 0, 1), 'zero_size'),
        ]);
        const none = typeof page === 'string' ? undefined : page.elements.at(-1)?.rect;
        expect(Object.is(none?.x, 0) && Object.is(none?.y, 0)).toBe(true);
    });

    test('is held to what the function writes', () => {
        const far = MOST_COORDINATE + 1;
        for (const [elements, reason] of [
            ['7', 'bad_measure'],
            ['[7]', 'bad_measure'],
            ['[{"name":"a","x":0,"y":0,"width":1,"height":1}]', 'bad_measure'],
            ['[["a",0,0,1]]', 'bad_measure'],
            ['[["a",0,0,1,1,1]]', 'bad_measure'],
            ['[[1,0,0,1,1]]', 'bad_measure'],
            ['[["a",0.5,0,1,1]]', 'bad_measure'],
            ['[["a",0,0,-1,1]]', 'bad_measure'],
            ['[["a",0,0,1,-1]]', 'bad_measure'],
            ['[["a",0,"0",1,1]]', 'bad_measure'],
            ['[["a",1e2,0,1,1]]', 'bad_measure'],
            ['[["a/b",0,0,1,1]]', 'bad_name'],
            [`[["a/b",${far},0,1,1]]`, 'bad_name'],
            [`[["a/b",${far},0,1,1.5]]`, 'bad_measure'],
            ['[["a",0,0,1,1],["a",5,5,1,1]]', 'duplicate_name'],
            [`[["a",0,0,1,1],["a",${far},5,1,1]]`, 'bad_rect'],
            ['[["a",0,0,1,1],["b",0,0,1,1],["c",0,0,1,1]]', 'too_many'],
            [`[["a",${far},0,1,1]]`, 'bad_rect'],
            [`[["a",0,-${far},1,1]]`, 'bad_rect'],
            [`[["a",0,0,${far},1]]`, 'bad_rect'],
            [`[["a",0,0,1,${far}]]`, 'bad_rect'],
            ['[["a",0,0,1,99999999999999999999]]', 'bad_rect'],
        ] as const) {
            expect(listed(elements, 2)).toBe(reason);
        }
        const bound = MOST_COORDINATE;
        expect(typeof listed(`[["a",-${bound},${bound},${bound},${bound}]]`)).toBe('object');
        expect(typeof listed('[["a",0,0,1,1],["b",0,0,1,1]]', 2)).toBe('object');
        for (const text of [
            '',
            '[]',
            '{',
            '{"width":1,"height":1}',
            '{"height":1,"elements":[]}',
        ]) {
            expect(measure(text)).toBe('bad_measure');
        }
        expect(measure('{"width":1,"height":1,"elements":{}}')).toBe('bad_measure');
    });
});

/** What a browser answers each command a run sends, but for what a test puts in its place. */
type Instead = (method: string, params: Record<string, unknown>) => string[] | undefined;

/**
 * A run of `urls` against a browser that answers as one does, each effect written short, with the
 * methods of the commands sent.
 */
function run(
    protocol: Protocol,
    urls: readonly string[],
    options: Options = {},
    instead: Instead = () => undefined,
): { readonly events: string[]; readonly sent: string[]; readonly shots: Shots } {
    const shots = new Shots(new Plan(urls, options), protocol);
    const [events, sent]: [string[], string[]] = [[], []];
    let [tabs, navigations] = [0, 0];
    const measure = JSON.stringify({
        width: 10,
        height: 20,
        elements: [
            ['hero', 0, 0, 5, 5],
            ['gone', 0, 0, 0, 1],
            ['foot', 0, 10, 5, 5],
        ],
    });
    const result = (method: string): object => {
        switch (method) {
            case 'Target.createTarget':
                tabs += 1;
                return { targetId: `T${tabs}` };
            case 'Target.attachToTarget':
                return { sessionId: `S${tabs}` };
            case 'Page.navigate':
                navigations += 1;
                return { frameId: 'F' };
            case 'Page.createIsolatedWorld':
                return { executionContextId: 3 };
            case 'Runtime.callFunctionOn':
                return { result: { type: 'string', value: measure } };
            case 'script.callFunction':
                return { type: 'success', result: { type: 'string', value: measure } };
            case 'browsingContext.create':
                tabs += 1;
                return { context: `C${tabs}` };
            case 'browsingContext.navigate':
                navigations += 1;
                return {};
            case 'Page.captureScreenshot':
            case 'browsingContext.captureScreenshot':
                return { data: PNG };
            default:
                return {};
        }
    };
    const queue: Effect[] = shots.start(new Date(0));
    for (let turns = 0; queue.length > 0 && turns < 200; turns += 1) {
        const effect = queue.shift();
        if (effect?.act === 'send') {
            const command = JSON.parse(effect.frame) as {
                readonly id: number;
                readonly method: string;
                readonly params: Record<string, unknown>;
                readonly sessionId?: string;
            };
            sent.push(command.method);
            const reply = { type: 'success', id: command.id, sessionId: command.sessionId };
            const frames = instead(command.method, command.params) ?? [
                JSON.stringify({ ...reply, result: result(command.method) }),
            ];
            for (const frame of frames) {
                const id = String(command.id);
                queue.push(...shots.received(new Date(navigations), frame.replace('"ID"', id)));
            }
        } else if (effect?.act === 'page') {
            const { index, width, height, truncated, png: whole, elements } = effect.page;
            const parts = elements.map(
                (part) => `${part.name}:${part.png?.length ?? part.skipped}`,
            );
            events.push(
                `page ${index} ${width}x${height} ${truncated} ${whole.length} ${parts.join()}`,
            );
        } else if (effect?.act === 'failed') {
            const { index, url, reason } = effect.failed;
            events.push(`failed ${index} ${url.expose()} ${reason}`);
        } else if (effect?.act === 'done') {
            events.push('done');
        }
    }
    return { events, sent, shots };
}

const BOTH: readonly Protocol[] = ['cdp', 'bidi'];
const FIRST = 'https://a.example/?token=t-1';
const ONE = [FIRST];
const TWO = [...ONE, 'https://b.example/'];
const SHOT = 'page 0 10x20 false 8 hero:8,gone:zero_size,foot:8';

describe.each(BOTH)('a run over %s', (protocol) => {
    const cdpOnly = protocol === 'cdp';

    test('shoots each page whole and each element, in a tab of its own', () => {
        const { events, sent, shots } = run(protocol, TWO);
        expect(events).toEqual([SHOT, SHOT.replace('page 0', 'page 1'), 'done']);
        const open = cdpOnly
            ? [
                  'Target.createTarget',
                  'Target.attachToTarget',
                  'Page.enable',
                  'Page.setLifecycleEventsEnabled',
                  'Emulation.setDeviceMetricsOverride',
                  'Page.navigate',
                  'Page.createIsolatedWorld',
                  'Runtime.callFunctionOn',
                  'Page.captureScreenshot',
                  'Page.captureScreenshot',
                  'Page.captureScreenshot',
                  'Target.closeTarget',
              ]
            : [
                  'browsingContext.create',
                  'browsingContext.setViewport',
                  'browsingContext.navigate',
                  'script.callFunction',
                  'browsingContext.captureScreenshot',
                  'browsingContext.captureScreenshot',
                  'browsingContext.captureScreenshot',
                  'browsingContext.close',
              ];
        const begun = cdpOnly ? [] : ['session.new', 'session.subscribe'];
        expect(sent).toEqual([...begun, ...open, ...open]);
        expect(shots.deadline()).toBeUndefined();
        expect(shots.plan.urls).toHaveLength(2);
        expect([shots.start(new Date(5)), shots.tick(new Date(5)), shots.closed()]).toEqual([
            [],
            [],
            [],
        ]);
        expect(shots.received(new Date(5), '{')).toEqual([]);
    });

    test('does nothing before it starts, and waits for its page once it has', () => {
        const shots = new Shots(new Plan(ONE), protocol);
        expect(shots.deadline()).toBeUndefined();
        expect([shots.tick(new Date(5)), shots.received(new Date(5), '{')]).toEqual([[], []]);
        const started = shots.start(new Date(100));
        expect(started.map((effect) => effect.act)).toEqual(['send', 'wait']);
        expect(started.at(-1)).toEqual({ act: 'wait', until: new Date(30_100) });
        expect(shots.deadline()).toEqual(new Date(30_100));
        expect(shots.start(new Date(200))).toEqual([{ act: 'wait', until: new Date(30_100) }]);
        expect(shots.tick(new Date(30_099))).toEqual([{ act: 'wait', until: new Date(30_100) }]);
        const late = shots.tick(new Date(30_100)).map((effect) => effect.act);
        expect(late).toEqual(['failed', 'done']);
        const fresh = new Shots(new Plan(ONE), protocol);
        expect(() => fresh.start(new Date(Number.NaN))).toThrow('the time is not a valid date');
        expect(() => fresh.tick(new Date(Number.NaN))).toThrow(RangeError);
    });

    test('fails a page for its time when a frame comes after it, and goes on', () => {
        const shots = new Shots(new Plan(TWO, { within: 10 }), protocol);
        shots.start(new Date(0));
        const acts = shots.received(new Date(10), '{}').map((effect) => effect.act);
        expect(acts).toEqual(['failed', 'send', 'wait']);
        expect(shots.deadline()).toEqual(new Date(20));
    });

    test('waits no longer than time itself has', () => {
        const shots = new Shots(new Plan(ONE, { within: Number.MAX_SAFE_INTEGER }), protocol);
        shots.start(new Date(8.64e15));
        expect(shots.deadline()?.getTime()).toBeLessThan(8.64e15);
    });

    test('fails every page left where the connection ends', () => {
        const shots = new Shots(new Plan(TWO), protocol);
        expect(shots.closed().map((effect) => effect.act)).toEqual(['failed', 'failed', 'done']);
        let captures = 0;
        const stalled = run(protocol, [...TWO, 'https://c.example/'], {}, (method) => {
            captures += method.endsWith('captureScreenshot') ? 1 : 0;
            return captures === 4 ? [] : undefined;
        });
        expect(stalled.events).toEqual([SHOT]);
        const left = stalled.shots.closed();
        expect(
            left.map((effect) => (effect.act === 'failed' ? effect.failed.index : effect.act)),
        ).toEqual([1, 2, 'done']);
        const begun = run(protocol, TWO).shots;
        expect(begun.closed()).toEqual([]);
    });

    test('lets a page settle, within its time', () => {
        const shots = new Shots(new Plan(ONE, { settle: 500, within: 400 }), protocol);
        let effects = shots.start(new Date(0));
        const answers = cdpOnly
            ? [
                  '{"id":1,"result":{"targetId":"T"}}',
                  '{"id":2,"result":{"sessionId":"S"}}',
                  '{"id":3,"result":{},"sessionId":"S"}',
                  '{"id":4,"result":{},"sessionId":"S"}',
                  '{"id":5,"result":{},"sessionId":"S"}',
                  '{"id":6,"result":{"frameId":"F"},"sessionId":"S"}',
              ]
            : [1, 2]
                  .map((id) => `{"type":"success","id":${id},"result":{}}`)
                  .concat([
                      '{"type":"success","id":3,"result":{"context":"C"}}',
                      '{"type":"success","id":4,"result":{}}',
                      '{"type":"success","id":5,"result":{}}',
                  ]);
        for (const frame of answers) {
            effects = shots.received(new Date(100), frame);
        }
        expect(effects).toEqual([{ act: 'wait', until: new Date(400) }]);
        const long = new Shots(new Plan(ONE, { settle: 500 }), protocol);
        long.start(new Date(0));
        for (const frame of answers) {
            effects = long.received(new Date(100), frame);
        }
        expect(effects).toEqual([{ act: 'wait', until: new Date(600) }]);
        expect(long.tick(new Date(599))).toEqual([{ act: 'wait', until: new Date(600) }]);
        expect(long.tick(new Date(600)).map((effect) => effect.act)).toEqual(['send', 'wait']);
        expect(long.deadline()).toEqual(new Date(30_000));
    });

    test('fails a page with the reason it broke a bound for, and goes on', () => {
        const failing = (instead: Instead) => run(protocol, TWO, {}, instead).events[0];
        const capture = (data: unknown) => (method: string) =>
            method.endsWith('captureScreenshot')
                ? [
                      `{"type":"success","id":"ID","result":${JSON.stringify({ data })},"sessionId":"S1"}`,
                  ]
                : undefined;
        const first = `failed 0 ${FIRST}`;
        expect(failing(capture('aGVsbG8gd29ybGQ='))).toBe(`${first} bad_image`);
        expect(failing(capture(7))).toBe(`${first} bad_image`);
        expect(failing(() => ['{'])).toBe(`${first} unreadable`);
        expect(failing(() => ['[]'])).toBe(`${first} malformed`);
        expect(failing(() => ['{"neither":1}'])).toBe(`${first} malformed`);
        const { events } = run(protocol, TWO, {}, capture(7));
        expect(events).toEqual([
            `${first} bad_image`,
            'failed 1 https://b.example/ bad_image',
            'done',
        ]);
    });

    test('goes to the address as a browser reads it, with the plan’s marker and bounds', () => {
        const seen: Record<string, unknown>[] = [];
        const options: Options = {
            marker: 'data-part',
            mostElements: 3,
            viewport: [390, 844],
            scale: 250,
        };
        run(protocol, ['HTTPS://App.Example/?q=1'], { ...options, wait: 'parsed' }, (_, params) => {
            seen.push(params);
            return undefined;
        });
        const written = JSON.stringify(seen);
        expect(written).toContain('"url":"https://app.example/?q=1"');
        expect(written).toContain(
            cdpOnly ? '{"value":"data-part"},{"value":3}' : '"value":"data-part"',
        );
        expect(written).toContain(cdpOnly ? '"deviceScaleFactor":2.5' : '"devicePixelRatio":2.5');
        expect(written).toContain(cdpOnly ? '"width":390,"height":844' : '"wait":"interactive"');
    });
});

/** Each effect by what it does, a failure by its reason. */
function brief(effects: readonly Effect[]): string {
    return effects
        .map((effect) => (effect.act === 'failed' ? effect.failed.reason : effect.act))
        .join();
}

describe('a run over the DevTools Protocol', () => {
    const OPEN = [
        '{"id":1,"result":{"targetId":"T"}}',
        '{"id":2,"result":{"sessionId":"S"}}',
        '{"id":3,"result":{},"sessionId":"S"}',
        '{"id":4,"result":{},"sessionId":"S"}',
        '{"id":5,"result":{},"sessionId":"S"}',
    ];
    /** A run whose first tab is open and sent to its page, as command 6, after `before`. */
    const sent = (before: readonly string[] = OPEN): Shots => {
        const shots = new Shots(new Plan(TWO), 'cdp');
        shots.start(new Date(0));
        before.forEach((frame) => shots.received(new Date(1), frame));
        return shots;
    };
    const hear = (shots: Shots, frame: string): string => brief(shots.received(new Date(2), frame));
    const event = (name: string, loader = 'L', session = ',"sessionId":"S"'): string =>
        `{"method":"Page.lifecycleEvent","params":{"loaderId":"${loader}","name":"${name}"}${session}}`;
    const navigated = '{"id":6,"result":{"frameId":"F","loaderId":"L"},"sessionId":"S"}';
    const GONE = 'crashed,send,wait';
    const LEFT = ',send,send,wait';

    test('waits for the load of its own navigation, in its own session', () => {
        const shots = sent();
        expect(hear(shots, navigated)).toBe('wait');
        expect(hear(shots, navigated)).toBe('wait');
        expect(hear(shots, event('load', 'L', ',"sessionId":"S9"'))).toBe('wait');
        expect(hear(shots, event('load', 'L', ''))).toBe('wait');
        expect(hear(shots, event('load', 'L9'))).toBe('wait');
        expect(hear(shots, event('DOMContentLoaded'))).toBe('wait');
        expect(
            hear(
                shots,
                '{"method":"Page.lifecycleEvent","params":{"name":"load"},"sessionId":"S"}',
            ),
        ).toBe('wait');
        expect(hear(shots, event('load'))).toBe('send,wait');
        expect(hear(shots, event('load'))).toBe('wait');
    });

    test('remembers a load that came before the reply, the last eight of them', () => {
        const early = sent();
        expect(hear(early, event('load'))).toBe('wait');
        expect(hear(early, navigated)).toBe('send,wait');
        const loads = (others: number): string[] => [
            event('load'),
            ...Array.from({ length: others }, (_, at) => event('load', `X${at}`)),
        ];
        const kept = sent();
        loads(7).forEach((frame) => hear(kept, frame));
        expect(hear(kept, navigated)).toBe('send,wait');
        const flooded = sent();
        loads(8).forEach((frame) => hear(flooded, frame));
        expect(hear(flooded, navigated)).toBe('wait');
        const before = sent([...OPEN.slice(0, 4), event('load'), OPEN[4] ?? '']);
        expect(hear(before, navigated)).toBe('wait');
    });

    test('reads the reply to a navigation', () => {
        expect(hear(sent(), '{"id":6,"result":{"frameId":"F"},"sessionId":"S"}')).toBe('send,wait');
        expect(hear(sent(), '{"id":6,"result":{"frameId":"F","errorText":"net::ERR"}}')).toBe(
            `navigation${LEFT}`,
        );
        expect(
            hear(sent(), '{"id":6,"result":{"frameId":"F","loaderId":"L","errorText":""}}'),
        ).toBe('wait');
        expect(hear(sent(), '{"id":6,"result":{"loaderId":"L"}}')).toBe(`malformed${LEFT}`);
        expect(hear(sent(), '{"id":6,"error":{"code":-32000}}')).toBe(`navigation${LEFT}`);
        expect(hear(sent(), '{"id":99,"result":{}}')).toBe('wait');
        expect(hear(sent(), '{"id":99,"error":{}}')).toBe('wait');
        expect(hear(sent([]), '{"id":1,"error":{"code":-1}}')).toBe('refused,send,wait');
        expect(hear(sent([]), '{"id":1,"result":{}}')).toBe('malformed,send,wait');
        expect(hear(sent(OPEN.slice(0, 1)), '{"id":2,"result":{}}')).toBe(`malformed${LEFT}`);
    });

    test('fails a page whose tab is gone, and no other tab’s', () => {
        expect(hear(sent(), '{"method":"Inspector.targetCrashed","sessionId":"S"}')).toBe(GONE);
        expect(hear(sent(), '{"method":"Inspector.targetCrashed","sessionId":"S9"}')).toBe('wait');
        expect(hear(sent(), '{"method":"Inspector.targetCrashed"}')).toBe('wait');
        expect(hear(sent([]), '{"method":"Inspector.targetCrashed"}')).toBe('wait');
        const target = (method: string, id: string): string =>
            `{"method":"Target.${method}","params":{"targetId":"${id}","sessionId":"${id}"}}`;
        for (const method of ['targetCrashed', 'targetDestroyed']) {
            expect(hear(sent(), target(method, 'T'))).toBe(GONE);
            expect(hear(sent(), target(method, 'T9'))).toBe('wait');
            expect(hear(sent([]), `{"method":"Target.${method}","params":{}}`)).toBe('wait');
        }
        expect(hear(sent(), target('detachedFromTarget', 'S'))).toBe(GONE);
        expect(hear(sent(), target('detachedFromTarget', 'T'))).toBe('wait');
        expect(hear(sent([]), '{"method":"Target.detachedFromTarget","params":{}}')).toBe('wait');
        expect(hear(sent(), target('other', 'T'))).toBe('wait');
        const gone = sent();
        hear(gone, target('targetCrashed', 'T'));
        expect(hear(gone, navigated)).toBe('wait');
    });

    test('measures in a world of its own, and reads what the function wrote', () => {
        const measuring = (): Shots => {
            const shots = sent();
            hear(shots, '{"id":6,"result":{"frameId":"F"},"sessionId":"S"}');
            return shots;
        };
        expect(hear(measuring(), '{"id":7,"result":{"executionContextId":"3"}}')).toBe(
            `malformed${LEFT}`,
        );
        const called = (result: string): string => {
            const shots = measuring();
            hear(shots, '{"id":7,"result":{"executionContextId":3}}');
            return hear(shots, `{"id":8,"result":${result}}`);
        };
        const wrote =
            '{"type":"string","value":"{\\"width\\":1,\\"height\\":1,\\"elements\\":[]}"}';
        expect(called(`{"result":${wrote}}`)).toBe('send,wait');
        expect(called(`{"result":${wrote},"exceptionDetails":{}}`)).toBe(`bad_measure${LEFT}`);
        expect(called(`{"result":${wrote.replace('"string"', '"object"')}}`)).toBe(
            `bad_measure${LEFT}`,
        );
        expect(called('{"result":{"type":"string"}}')).toBe(`bad_measure${LEFT}`);
        expect(called('{}')).toBe(`bad_measure${LEFT}`);
    });
});

describe('a run over WebDriver BiDi', () => {
    const done = (id: number, result = '{}'): string =>
        `{"type":"success","id":${id},"result":${result}}`;
    const OPEN = [done(1), done(2), done(3, '{"context":"C"}'), done(4)];
    /** A run whose first tab is open and sent to its page, as command 5, after `before`. */
    const sent = (before: readonly string[] = OPEN): Shots => {
        const shots = new Shots(new Plan(TWO), 'bidi');
        shots.start(new Date(0));
        before.forEach((frame) => shots.received(new Date(1), frame));
        return shots;
    };
    const hear = (shots: Shots, frame: string): string => brief(shots.received(new Date(2), frame));
    const event = (method: string, context: string): string =>
        `{"type":"event","method":"${method}","params":{"context":"${context}"}}`;
    const failed = (id: string): string => `{"type":"error","id":${id},"error":"unknown error"}`;
    const LEFT = ',send,send,wait';

    test('fails a page whose tab is gone, and no other tab’s', () => {
        expect(hear(sent(), event(bidi.DESTROYED, 'C'))).toBe('crashed,send,wait');
        expect(hear(sent(), event(bidi.DESTROYED, 'C9'))).toBe('wait');
        expect(hear(sent(), event('browsingContext.load', 'C'))).toBe('wait');
        expect(hear(sent([]), `{"type":"event","method":"${bidi.DESTROYED}","params":{}}`)).toBe(
            'wait',
        );
        const gone = sent();
        hear(gone, event(bidi.DESTROYED, 'C'));
        expect(hear(gone, done(5))).toBe('wait');
    });

    test('reads a refusal as the answer to the command it waits for', () => {
        expect(hear(sent(), failed('5'))).toBe(`navigation${LEFT}`);
        expect(hear(sent(), failed('null'))).toBe(`navigation${LEFT}`);
        expect(hear(sent(), failed('99'))).toBe('wait');
        expect(hear(sent(), done(99))).toBe('wait');
        expect(hear(sent([]), failed('1'))).toBe('refused,send,wait');
        expect(hear(sent(OPEN.slice(0, 2)), done(3))).toBe('malformed,send,wait');
        // While a page settles nothing is waited for, and a refusal answers nothing.
        const settling = new Shots(new Plan(ONE, { settle: 5 }), 'bidi');
        settling.start(new Date(0));
        [...OPEN, done(5)].forEach((frame) => settling.received(new Date(1), frame));
        expect(hear(settling, failed('null'))).toBe('wait');
        expect(hear(settling, done(5))).toBe('wait');
    });

    test('begins its session once', () => {
        const shots = sent([failed('1')]);
        const again = shots.received(new Date(2), done(2));
        expect(again.map((effect) => (effect.act === 'send' ? effect.frame : effect.act))).toEqual([
            '{"id":3,"method":"session.subscribe","params":{"events":["browsingContext.contextDestroyed"]}}',
            'wait',
        ]);
        const begun = sent();
        const next = begun.received(new Date(2), failed('5'));
        expect(next.map((effect) => (effect.act === 'send' ? effect.frame : effect.act))).toEqual([
            'failed',
            '{"id":6,"method":"browsingContext.close","params":{"context":"C"}}',
            '{"id":7,"method":"browsingContext.create","params":{"type":"tab"}}',
            'wait',
        ]);
        // The first tab is closed and no second was made, so there is none to close.
        expect(hear(begun, failed('7'))).toBe('refused,done');
    });

    test('reads what the function wrote', () => {
        const called = (result: string): string => {
            const shots = sent();
            hear(shots, done(5));
            return hear(shots, done(6, result));
        };
        const wrote =
            '{"type":"string","value":"{\\"width\\":1,\\"height\\":1,\\"elements\\":[]}"}';
        expect(called(`{"type":"success","result":${wrote}}`)).toBe('send,wait');
        expect(called(`{"type":"exception","result":${wrote}}`)).toBe(`bad_measure${LEFT}`);
        expect(called(`{"type":"success","result":${wrote.replace('"string"', '"object"')}}`)).toBe(
            `bad_measure${LEFT}`,
        );
        expect(called('{"type":"success"}')).toBe(`bad_measure${LEFT}`);
    });
});
