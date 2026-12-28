// WebDriver BiDi, as JSON text frames: a command written with its id, and a success, an error or an
// event read, as the Rust crate's `bidi` module does.
//
// Firefox speaks it at the WebSocket its remote debugging port names, and a driver of any browser
// at the address its session names. A run begins a session of its own with `session.new`, so the
// endpoint it is given is one that has none yet.

import { BrowserError } from './error.ts';
import {
    type Message,
    type Node,
    count,
    hundredths,
    listOf,
    member,
    objectOf,
    optional,
    string,
    stringOf,
    value,
} from './frame.ts';
import type { Wait } from './plan.ts';
import { HOSTS } from './scripts.ts';
import { type Ask, DONE, type Heard, NOTHING, WORLD, type Wire, answer, refused } from './wire.ts';

/** The event a tab that is gone is told by. */
export const DESTROYED = 'browsingContext.contextDestroyed';

/** The readiness state BiDi's navigation waits for, for each wait. */
export const READINESS: Readonly<Record<Wait, string>> = {
    loaded: 'complete',
    parsed: 'interactive',
};

/** The command `method` with `params`, the JSON text of an object, written with `id`. */
export function command(id: number, method: string, params: string): string {
    return `{"id":${id},"method":${string(method)},"params":${params}}`;
}

/** An id that is `null`, which an error has where the browser could not tell the command. */
const UNTOLD = -1;

/**
 * What the frame read as `root` is, by its `type`: `success`, a reply; `error`, a failure, whose
 * `id` is `null` where the browser could not tell which command it answers; or `event`.
 *
 * @throws {BrowserError} `malformed`, at the member that is wrong or at the start of the frame,
 * where it is none of the three: a `type` that is none of them, a success with no whole number as
 * its `id` or no object as its `result`, an error with an `id` that is neither a whole number nor
 * `null` or no string as its `error`, or an event with no string as its `method` or no object as
 * its `params`.
 */
export function message(root: Node): Message {
    const malformed = (): BrowserError => new BrowserError('malformed', 0);
    switch (stringOf(root, 'type')) {
        case 'success': {
            const id = optional(root, 'id', count);
            const result = objectOf(root, 'result');
            if (id === undefined || result === undefined) {
                throw malformed();
            }
            return { is: 'reply', id, session: undefined, result };
        }
        case 'error': {
            const id = optional(root, 'id', (node) =>
                node.kind === 'null' ? UNTOLD : count(node),
            );
            const code = stringOf(root, 'error');
            if (code === undefined) {
                throw malformed();
            }
            return { is: 'failure', id: id === UNTOLD ? undefined : id, session: undefined, code };
        }
        case 'event': {
            const method = stringOf(root, 'method');
            const params = objectOf(root, 'params');
            if (method === undefined || params === undefined) {
                throw malformed();
            }
            return { is: 'event', method, session: undefined, params };
        }
        default:
            throw malformed();
    }
}

/** The command a run waits for the reply to. */
type Step =
    'new' | 'subscribe' | 'create' | 'viewport' | 'navigate' | 'call' | 'closed' | 'capture';

/**
 * The protocol as a run speaks it: whether its session is begun, the tab it holds, and the command
 * it waits for.
 */
export class BidiWire implements Wire {
    /**
     * The id of the command sent last. Each command takes the next, so a reply to one given up on
     * is the reply to nothing.
     */
    #sent = 0;
    #pending: { readonly id: number; readonly step: Step } | undefined;
    #begun = false;
    /** The tab's context as JSON writes it, quotes included, and no text where no tab is held. */
    #context = '';
    #view: readonly [number, number, number] = [0, 0, 0];

    /** `method` sent with the next id, and its reply waited for as `step`. */
    #send(step: Step, method: string, params: string, out: string[]): void {
        this.#sent += 1;
        out.push(command(this.#sent, method, params));
        this.#pending = { id: this.#sent, step };
    }

    /** A tab asked for. */
    #create(out: string[]): void {
        this.#send('create', 'browsingContext.create', '{"type":"tab"}', out);
    }

    /** `script` called with the arguments `given` writes, in a world of its own. */
    #call(step: Step, script: string, given: string, more: string, out: string[]): void {
        const params =
            `{"functionDeclaration":${string(script)},"awaitPromise":false,` +
            `"target":{"context":${this.#context},"sandbox":${string(WORLD)}},` +
            `"arguments":[${given}],"resultOwnership":"none"${more}}`;
        this.#send(step, 'script.callFunction', params, out);
    }

    ask(ask: Ask, out: string[]): void {
        switch (ask.ask) {
            case 'open':
                this.#view = [ask.width, ask.height, ask.scale];
                if (this.#begun) {
                    this.#create(out);
                } else {
                    this.#send('new', 'session.new', '{"capabilities":{}}', out);
                }
                break;
            case 'load': {
                const params =
                    `{"context":${this.#context},"url":${string(ask.url)},` +
                    `"wait":${string(READINESS[ask.wait])}}`;
                this.#send('navigate', 'browsingContext.navigate', params, out);
                break;
            }
            case 'call': {
                const given = ask.arguments
                    .map((one) => `{"type":"${typeof one}","value":${value(one)}}`)
                    .join(',');
                this.#call('call', ask.script, given, '', out);
                break;
            }
            case 'closed': {
                // An element is written with its shadow root and whether that is closed, and with
                // none of what is in either.
                this.#call('closed', HOSTS, '', ',"serializationOptions":{"maxDomDepth":0}', out);
                break;
            }
            case 'capture': {
                const { x, y, width, height } = ask.rect;
                const params =
                    `{"context":${this.#context},"origin":"document","format":{"type":"image/png"},` +
                    `"clip":{"type":"box","x":${x},"y":${y},"width":${width},"height":${height}}}`;
                this.#send('capture', 'browsingContext.captureScreenshot', params, out);
                break;
            }
            case 'close':
                if (this.#context !== '') {
                    this.#sent += 1;
                    const params = `{"context":${this.#context}}`;
                    out.push(command(this.#sent, 'browsingContext.close', params));
                    this.#context = '';
                }
                this.#pending = undefined;
                break;
        }
    }

    heard(root: Node, out: string[]): Heard {
        const heard = message(root);
        if (heard.is === 'event') {
            const destroyed = stringOf(heard.params, 'context');
            if (
                heard.method !== DESTROYED ||
                destroyed === undefined ||
                string(destroyed) !== this.#context
            ) {
                return NOTHING;
            }
            this.#context = '';
            this.#pending = undefined;
            return { heard: 'gone' };
        }
        const pending = this.#pending;
        // An error with no id answers a command the browser could not read, which can only be the
        // one waited for.
        // A reply always says which command it answers; only a refusal may not.
        const untold = heard.id === undefined;
        if (pending === undefined || (!untold && pending.id !== heard.id)) {
            return NOTHING;
        }
        this.#pending = undefined;
        if (heard.is === 'failure') {
            return refused(pending.step === 'navigate' ? 'navigation' : 'refused');
        }
        return this.#replied(pending.step, heard.result, out);
    }

    /** The reply to `step`, and the command that follows it. */
    #replied(step: Step, result: Node, out: string[]): Heard {
        switch (step) {
            case 'new':
                this.#send(
                    'subscribe',
                    'session.subscribe',
                    `{"events":[${string(DESTROYED)}]}`,
                    out,
                );
                return NOTHING;
            case 'subscribe':
                this.#begun = true;
                this.#create(out);
                return NOTHING;
            case 'create': {
                const context = stringOf(result, 'context');
                if (context === undefined) {
                    return refused('malformed');
                }
                this.#context = string(context);
                const [width, height, scale] = this.#view;
                const params =
                    `{"context":${this.#context},"viewport":{"width":${width},"height":${height}},` +
                    `"devicePixelRatio":${hundredths(scale)}}`;
                this.#send('viewport', 'browsingContext.setViewport', params, out);
                return NOTHING;
            }
            case 'viewport':
            case 'navigate':
                return DONE;
            case 'call': {
                const wrote = answered(result);
                const text =
                    stringOf(wrote, 'type') === 'string' ? stringOf(wrote, 'value') : undefined;
                return text === undefined ? refused('bad_measure') : answer(text);
            }
            case 'closed':
                return closed(result);
            case 'capture': {
                const data = stringOf(result, 'data');
                return data === undefined ? refused('bad_image') : answer(data);
            }
        }
    }
}

/** What a function that was called answered with, where it threw nothing. */
function answered(result: Node): Node | undefined {
    return stringOf(result, 'type') === 'success' ? objectOf(result, 'result') : undefined;
}

/** How many of the elements a page answered with have a closed shadow root. */
function closed(result: Node): Heard {
    const hosts = member(answered(result), 'value');
    if (hosts?.kind !== 'array') {
        return refused('malformed');
    }
    const mode = (host: Node) =>
        stringOf(objectOf(objectOf(objectOf(host, 'value'), 'shadowRoot'), 'value'), 'mode');
    const closed = listOf(hosts).filter((host) => mode(host) === 'closed');
    return answer(String(closed.length));
}
