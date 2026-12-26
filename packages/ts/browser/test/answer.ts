// What this package answers for a vector of `vectors/browser/`, whose shapes are written at the
// head of `crates/lunarlight-browser/tests/vectors.rs`. `cases.ts` hands over the kind of each as
// `kind`: the directories its path begins with.

import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';
import { base64 } from '@nightworksio/lunarlight-encoding';

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    BrowserError,
    type Effect,
    type Element,
    Limits,
    type Message,
    type Node,
    type Page,
    Plan,
    type Protocol,
    Shots,
    WAITS,
    bidi,
    cdp,
    read,
} from '../src/index.ts';

/** What a refusal names beside its kind: the byte, or the page, it is at. */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return error instanceof BrowserError && error.offset !== undefined ? { at: error.offset } : {};
}

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const kind = text(input['kind']);
    switch (kind) {
        case 'cdp/command':
        case 'bidi/command':
            return written(kind === 'cdp/command', input);
        case 'cdp/message':
        case 'bidi/message':
            return message(kind === 'cdp/message', input);
        case 'cdp/press':
            return pressed(input);
        case 'cdp/compose':
            return composed(input);
        case 'cdp/tree':
            return exposed(input);
        case 'shots/cdp':
            return run('cdp', input);
        case 'shots/bidi':
            return run('bidi', input);
        default:
            throw new TypeError(`no kind of case ${kind}`);
    }
}

/** The limits `bounds` name, the defaults where they name none. */
function limited(bounds: unknown): Limits {
    if (bounds === undefined) {
        return new Limits();
    }
    const { bytes, depth } = fields(bounds, ['bytes', 'depth']);
    return new Limits().bytes(number(bytes)).depth(number(depth));
}

function written(devtools: boolean, input: Fields): unknown {
    const { id, session, method, params } = fields(input, [
        'kind',
        'id',
        'session',
        'method',
        'params',
    ]);
    const body = JSON.stringify(fields(params));
    if (devtools) {
        return { frame: cdp.command(number(id), optional(session), text(method), body) };
    }
    if (session !== undefined) {
        throw new TypeError('BiDi names no session');
    }
    return { frame: bidi.command(number(id), text(method), body) };
}

function pressed(input: Fields): unknown {
    const { id, session, key } = fields(input, ['kind', 'id', 'session', 'key']);
    const stroke = cdp.keystroke(text(key));
    return stroke === undefined
        ? null
        : { frames: cdp.press(number(id), optional(session), stroke) };
}

function composed(input: Fields): unknown {
    const { id, session, text: composing } = fields(input, ['kind', 'id', 'session', 'text']);
    const given = [number(id), optional(session), text(composing)] as const;
    return { compose: cdp.compose(...given), insert: cdp.insert(...given) };
}

function exposed(input: Fields): unknown {
    const { frame } = fields(input, ['kind', 'frame']);
    const heard = cdp.message(read(text(frame)));
    if (heard.is !== 'reply') {
        throw new TypeError('the frame is no reply');
    }
    return cdp.exposed(heard.result).map((element) => ({
        ...element,
        states: Object.fromEntries(element.states),
    }));
}

/** The JSON `node` is written as in the frame `frame`. */
function raw(frame: string, node: Node): unknown {
    const [start, end] = node.span;
    return JSON.parse(lossy(utf8(frame).subarray(start, end)));
}

function message(devtools: boolean, input: Fields): unknown {
    const { frame, limits } = fields(input, ['kind', 'frame', 'limits']);
    const root = read(text(frame), limited(limits));
    const heard: Message = devtools ? cdp.message(root) : bidi.message(root);
    const session = heard.session ?? null;
    switch (heard.is) {
        case 'reply':
            return { reply: { id: heard.id, session, result: raw(text(frame), heard.result) } };
        case 'failure':
            return { failure: { id: heard.id ?? null, session, code: heard.code ?? null } };
        case 'event': {
            const params = heard.params === undefined ? null : raw(text(frame), heard.params);
            return { event: { method: heard.method, session, params } };
        }
    }
}

const PLAN = [
    'urls',
    'marker',
    'viewport',
    'scale',
    'wait',
    'settle_ms',
    'within_ms',
    'most_elements',
    'limits',
];

/** `value` as a number, where it was not left out. */
function maybe(value: unknown): number | undefined {
    return value === undefined ? undefined : number(value);
}

/** The plan `planned` names. */
function planOf(planned: Fields): Plan {
    const sides = planned['viewport'] === undefined ? undefined : list(planned['viewport']);
    return new Plan(list(planned['urls']).map(text), {
        marker: optional(planned['marker']),
        viewport: sides === undefined ? undefined : [number(sides[0]), number(sides[1])],
        scale: maybe(planned['scale']),
        wait: WAITS.find((wait) => wait === planned['wait']),
        settle: maybe(planned['settle_ms']),
        within: maybe(planned['within_ms']),
        mostElements: maybe(planned['most_elements']),
        limits: limited(planned['limits']),
    });
}

function element(shot: Element): unknown {
    const named = { name: shot.name, rect: shot.rect };
    return shot.png === undefined
        ? { ...named, skipped: shot.skipped }
        : { ...named, png: base64(shot.png) };
}

function page(shot: Page): unknown {
    return {
        index: shot.index,
        url: shot.url.expose(),
        width: shot.width,
        height: shot.height,
        truncated: shot.truncated,
        png: base64(shot.png),
        elements: shot.elements.map(element),
    };
}

function shown(effect: Effect): unknown {
    switch (effect.act) {
        case 'send':
            return { send: JSON.parse(effect.frame) as unknown };
        case 'wait':
            return { wait: effect.until.getTime() };
        case 'page':
            return { page: page(effect.page) };
        case 'failed': {
            const { index, url, reason } = effect.failed;
            return { failed: { index, url: url.expose(), reason } };
        }
        case 'done':
            return { done: true };
    }
}

function run(protocol: Protocol, input: Fields): unknown {
    const { plan, steps } = fields(input, ['kind', 'plan', 'steps']);
    const shots = new Shots(planOf(fields(plan, PLAN)), protocol);
    return list(steps).map((scripted) => {
        const step = fields(scripted, ['at_ms', 'start', 'tick', 'closed', 'frame']);
        const now = new Date(number(step['at_ms']));
        let effects: Effect[];
        if (step['start'] === true) {
            effects = shots.start(now);
        } else if (step['tick'] === true) {
            effects = shots.tick(now);
        } else if (step['closed'] === true) {
            effects = shots.closed();
        } else if (step['frame'] === undefined) {
            throw new TypeError('a step this runner does not know');
        } else {
            const frame = step['frame'];
            effects = shots.received(
                now,
                typeof frame === 'string' ? frame : JSON.stringify(frame),
            );
        }
        const last = effects.at(-1);
        const waits = last?.act === 'wait' ? last.until.getTime() : undefined;
        if (waits !== shots.deadline()?.getTime()) {
            throw new Error('a call ends with the wait the deadline names');
        }
        return { out: effects.map(shown) };
    });
}
