// The Chrome DevTools Protocol, as JSON text frames: a command written with its id and the session
// it is for, and a reply, an error or an event read, as the Rust crate's `cdp` module does.
//
// Chrome, Chromium and Edge speak it at the WebSocket their remote debugging port names. A run is
// attached to the tab it opens with `flatten`, so every command for the tab carries the tab's
// `sessionId` over the one socket, and every reply and event of the tab names it.

import { BrowserError } from './error.ts';
import {
    type Message,
    type Node,
    asString,
    count,
    hundredths,
    listOf,
    member,
    objectOf,
    optional,
    string,
    stringOf,
    value,
    written,
} from './frame.ts';
import type { Wait } from './plan.ts';
import {
    type Ask,
    type Call,
    DONE,
    type Heard,
    NOTHING,
    WORLD,
    type Wire,
    answer,
    refused,
} from './wire.ts';

/**
 * The lifecycle events of how many navigations a run remembers while it waits for the reply that
 * names its own: a page with frames reaches a few of them before its own, and more than this only
 * by flooding.
 */
export const MOST_REACHED = 8;

/** The name the DevTools Protocol's lifecycle event has for each wait. */
export const LIFECYCLE: Readonly<Record<Wait, string>> = {
    loaded: 'load',
    parsed: 'DOMContentLoaded',
};

/**
 * The command `method` with `params`, the JSON text of an object, written with `id`, for the tab
 * attached as `session` or, with none, for the browser.
 */
export function command(
    id: number,
    session: string | undefined,
    method: string,
    params: string,
): string {
    const tab = session === undefined ? '' : `,"sessionId":${string(session)}`;
    return `{"id":${id},"method":${string(method)},"params":${params}${tab}}`;
}

/**
 * What the frame read as `root` is: with an `id`, a reply where it has a `result` and a failure
 * where it has an `error`; with a `method` and no `id`, an event.
 *
 * @throws {BrowserError} `malformed`, at the member that is wrong or at the start of the frame,
 * where it is none of the three: an `id` that is no whole number, an `id` with neither an object as
 * its `result` nor one as its `error`, no `id` and no `method` that is a string, `params` that are
 * no object, or a `sessionId` that is no string.
 */
export function message(root: Node): Message {
    const session = optional(root, 'sessionId', asString);
    const id = optional(root, 'id', count);
    if (id !== undefined) {
        const error = objectOf(root, 'error');
        if (error !== undefined) {
            return { is: 'failure', id, session, code: written(member(error, 'code')) };
        }
        const result = objectOf(root, 'result');
        if (result === undefined) {
            throw new BrowserError('malformed', 0);
        }
        return { is: 'reply', id, session, result };
    }
    const method = stringOf(root, 'method');
    if (method === undefined) {
        throw new BrowserError('malformed', 0);
    }
    const params = optional(root, 'params', (node) => (node.kind === 'object' ? node : undefined));
    return { is: 'event', method, session, params };
}

/** The command a run waits for the reply to, and for a call's world the call itself. */
type Step =
    | 'create'
    | 'attach'
    | 'enable'
    | 'lifecycle'
    | 'metrics'
    | 'navigate'
    | Call
    | 'called'
    | 'closed'
    | 'capture';

/** The protocol as a run speaks it: the tab it holds, and the command it waits for. */
export class CdpWire implements Wire {
    /**
     * The id of the command sent last. Each command takes the next, so a reply to one given up on
     * is the reply to nothing.
     */
    #sent = 0;
    #pending: { readonly id: number; readonly step: Step } | undefined;
    #target: string | undefined;
    #session: string | undefined;
    /** The page's frame, which the reply to its navigation names before anything reads it. */
    #frame!: string;
    /** The navigation whose lifecycle is waited for. */
    #loader: string | undefined;
    /** The navigations that reached what is waited for before the reply named the run's own. */
    #reached: { readonly loader: string }[] = [];
    #view: readonly [number, number, number] = [0, 0, 0];
    #wait: Wait = 'loaded';

    /** `method` sent with the next id, for the tab where the run is attached to one. */
    #send(step: Step, method: string, params: string, out: string[]): void {
        this.#sent += 1;
        out.push(command(this.#sent, this.#session, method, params));
        this.#pending = { id: this.#sent, step };
    }

    /** Nothing held of a tab, and nothing waited for. */
    #clear(): void {
        this.#pending = undefined;
        this.#target = undefined;
        this.#session = undefined;
        this.#loader = undefined;
    }

    ask(ask: Ask, out: string[]): void {
        switch (ask.ask) {
            case 'open':
                this.#view = [ask.width, ask.height, ask.scale];
                this.#send('create', 'Target.createTarget', '{"url":"about:blank"}', out);
                break;
            case 'load':
                this.#wait = ask.wait;
                // A tab says where its blank page got to as soon as it is listened to, and none of
                // that is this navigation's.
                this.#reached = [];
                this.#send('navigate', 'Page.navigate', `{"url":${string(ask.url)}}`, out);
                break;
            case 'call': {
                const params = `{"frameId":${string(this.#frame)},"worldName":${string(WORLD)}}`;
                this.#send(ask, 'Page.createIsolatedWorld', params, out);
                break;
            }
            case 'closed':
                this.#send('closed', 'DOMSnapshot.captureSnapshot', '{"computedStyles":[]}', out);
                break;
            case 'capture': {
                const { x, y, width, height } = ask.rect;
                const clip = `{"x":${x},"y":${y},"width":${width},"height":${height},"scale":1}`;
                const params = `{"format":"png","clip":${clip},"captureBeyondViewport":true}`;
                this.#send('capture', 'Page.captureScreenshot', params, out);
                break;
            }
            case 'close':
                if (this.#target !== undefined) {
                    this.#sent += 1;
                    const params = `{"targetId":${string(this.#target)}}`;
                    out.push(command(this.#sent, undefined, 'Target.closeTarget', params));
                }
                this.#clear();
                break;
        }
    }

    heard(root: Node, out: string[]): Heard {
        const heard = message(root);
        if (heard.is === 'event') {
            return this.#event(heard.method, heard.session, heard.params);
        }
        const pending = this.#pending;
        if (pending === undefined || pending.id !== heard.id) {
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
        if (typeof step !== 'string') {
            return this.#world(step, result, out);
        }
        switch (step) {
            case 'create': {
                const target = stringOf(result, 'targetId');
                if (target === undefined) {
                    return refused('malformed');
                }
                this.#target = target;
                const params = `{"targetId":${string(target)},"flatten":true}`;
                this.#send('attach', 'Target.attachToTarget', params, out);
                return NOTHING;
            }
            case 'attach': {
                const session = stringOf(result, 'sessionId');
                if (session === undefined) {
                    return refused('malformed');
                }
                this.#session = session;
                this.#send('enable', 'Page.enable', '{}', out);
                return NOTHING;
            }
            case 'enable':
                this.#send('lifecycle', 'Page.setLifecycleEventsEnabled', '{"enabled":true}', out);
                return NOTHING;
            case 'lifecycle': {
                const [width, height, scale] = this.#view;
                const params =
                    `{"width":${width},"height":${height},` +
                    `"deviceScaleFactor":${hundredths(scale)},"mobile":false}`;
                this.#send('metrics', 'Emulation.setDeviceMetricsOverride', params, out);
                return NOTHING;
            }
            case 'metrics':
                return DONE;
            case 'navigate':
                return this.#navigated(result);
            case 'called':
                return called(result);
            case 'closed':
                return closed(result);
            case 'capture': {
                const data = stringOf(result, 'data');
                return data === undefined ? refused('bad_image') : answer(data);
            }
        }
    }

    /** The reply to `Page.createIsolatedWorld`: `call` is made in the world it names. */
    #world(call: Call, result: Node, out: string[]): Heard {
        const context = count(member(result, 'executionContextId'));
        if (context === undefined) {
            return refused('malformed');
        }
        const given = call.arguments.map((one) => `{"value":${value(one)}}`).join(',');
        const params =
            `{"functionDeclaration":${string(call.script)},"executionContextId":${context},` +
            `"arguments":[${given}],"returnByValue":true}`;
        this.#send('called', 'Runtime.callFunctionOn', params, out);
        return NOTHING;
    }

    /**
     * The reply to `Page.navigate`: the page is loaded where the browser began no navigation or its
     * navigation reached what is waited for already, and waited for otherwise.
     */
    #navigated(result: Node): Heard {
        const failed = stringOf(result, 'errorText');
        if (failed !== undefined && failed !== '') {
            return refused('navigation');
        }
        const frame = stringOf(result, 'frameId');
        if (frame === undefined) {
            return refused('malformed');
        }
        this.#frame = frame;
        const loader = stringOf(result, 'loaderId');
        if (loader === undefined || this.#reached.some((early) => early.loader === loader)) {
            return DONE;
        }
        this.#loader = loader;
        return NOTHING;
    }

    /** An event: the navigation waited for reaching what is waited for, or the tab gone. */
    #event(method: string, session: string | undefined, params: Node | undefined): Heard {
        const ours = session !== undefined && session === this.#session;
        let gone = false;
        switch (method) {
            case 'Page.lifecycleEvent':
                if (ours && stringOf(params, 'name') === LIFECYCLE[this.#wait]) {
                    return this.#reach(stringOf(params, 'loaderId'));
                }
                // A page whose script goes on before it is loaded never is: the document its frame
                // begins next is waited for instead.
                if (
                    ours &&
                    this.#loader !== undefined &&
                    stringOf(params, 'name') === 'init' &&
                    stringOf(params, 'frameId') === this.#frame
                ) {
                    this.#loader = stringOf(params, 'loaderId') ?? this.#loader;
                }
                break;
            case 'Inspector.targetCrashed':
                gone = ours;
                break;
            case 'Target.targetCrashed':
            case 'Target.targetDestroyed':
                gone = this.#target !== undefined && stringOf(params, 'targetId') === this.#target;
                break;
            case 'Target.detachedFromTarget':
                gone =
                    this.#session !== undefined && stringOf(params, 'sessionId') === this.#session;
                break;
        }
        if (!gone) {
            return NOTHING;
        }
        this.#clear();
        return { heard: 'gone' };
    }

    /** The navigation `loader` reached what is waited for. */
    #reach(loader: string | undefined): Heard {
        if (loader === undefined) {
            return NOTHING;
        }
        if (this.#loader === loader) {
            this.#loader = undefined;
            return DONE;
        }
        if (this.#reached.length >= MOST_REACHED) {
            this.#reached.shift();
        }
        this.#reached.push({ loader });
        return NOTHING;
    }
}

/**
 * The reply to `Runtime.callFunctionOn`: what the function called wrote, where it wrote a string and
 * threw nothing.
 */
function called(result: Node): Heard {
    const wrote = objectOf(result, 'result');
    const text = stringOf(wrote, 'type') === 'string' ? stringOf(wrote, 'value') : undefined;
    return text === undefined || member(result, 'exceptionDetails') !== undefined
        ? refused('bad_measure')
        : answer(text);
}

/**
 * The reply to `DOMSnapshot.captureSnapshot`: how many shadow roots of its documents are closed. The
 * snapshot is flat, each root a number that names its kind in one list of strings, so a page nested
 * deep is read as any other.
 */
function closed(result: Node): Heard {
    const strings = member(result, 'strings');
    const documents = member(result, 'documents');
    if (strings?.kind !== 'array' || documents?.kind !== 'array') {
        return refused('malformed');
    }
    const kinds = documents.children.flatMap((document) => {
        const types = objectOf(objectOf(document, 'nodes'), 'shadowRootType');
        return listOf(member(types, 'value'));
    });
    // Where no string says so, no kind is numbered so either.
    const said = strings.children.findIndex((string) => asString(string) === 'closed');
    return answer(String(kinds.filter((kind) => count(kind) === said).length));
}
