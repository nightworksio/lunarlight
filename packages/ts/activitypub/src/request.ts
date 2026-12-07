// A request to send through whatever client the caller holds, and its answer to be read.
//
// Nothing here sends a request. A request reaches a host a stranger named, so send it through a
// client that reaches only public addresses.

import { type Bytes, lower } from '@nightworksio/lunarlight-bytes';

/** Headers, each a name and a value, in the order they are sent or were received. */
export type Headers = readonly (readonly [string, string])[];

/** Every value of the header `name`, in any case, in the order they were sent. */
export function all(headers: Headers, name: string): string[] {
    const wanted = lower(name);
    return headers.filter(([held]) => lower(held) === wanted).map(([, value]) => value);
}

/** A request, to be sent as it is: its method, its URL, its headers, its body, and the most bytes of its answer's body to read. */
export class Request {
    readonly method: string;
    readonly url: string;
    readonly headers: Headers;
    readonly body: Bytes;
    readonly most: number;

    constructor(method: string, url: string, headers: Headers, body: Bytes, most: number) {
        this.method = method;
        this.url = url;
        this.headers = headers;
        this.body = body;
        this.most = most;
    }

    /** The request with the header `name` set to `value` alone, after the headers it keeps. */
    replacing(name: string, value: string): Request {
        const wanted = lower(name);
        const kept = this.headers.filter(([held]) => lower(held) !== wanted);
        return new Request(this.method, this.url, [...kept, [name, value]], this.body, this.most);
    }

    /** The first value of the header `name`, where it has one. */
    header(name: string): string | undefined {
        return all(this.headers, name)[0];
    }
}

/**
 * An answer: its status, its headers, and its body, or nothing where it was longer than its
 * request read.
 */
export interface Response {
    readonly status: number;
    readonly headers: Headers;
    readonly body: Bytes | undefined;
}

/** Whether `status` is a success, `2xx`. */
export function succeeded(status: number): boolean {
    return status >= 200 && status < 300;
}

/**
 * `text` without the white space around it, as Unicode's `White_Space` names it: what Rust's
 * `trim` takes away, which is not what JavaScript's does.
 */
export function trim(text: string): string {
    return text.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '');
}
