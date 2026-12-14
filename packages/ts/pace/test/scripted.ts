// What the tests share: a request of the notes, its answers, a sender that answers with statuses in
// turn, the tools' `Scripted`, and a clock with a timer that moves it.

import { StoppedClock, StoppedTimer } from '@nightworksio/lunarlight-clock';
import type { HttpRequest, HttpResponse } from '@nightworksio/lunarlight-http';
import { HttpError, httpRequest } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { Scripted } from '../../tools/flows.ts';

/** A clock at 1970 and a timer whose waits move it. */
export function time(): [StoppedClock, StoppedTimer] {
    const clock = new StoppedClock(new Date(0));
    return [clock, new StoppedTimer(clock)];
}

/** Where the requests of the tests go. */
export const NOTES = 'https://api.example/notes';

/** A request of `method` for `url`, the notes where it is left out. */
export function request(method = 'GET', url: string | SecretText = NOTES): HttpRequest {
    return httpRequest({ method, url: SecretText.of(url) });
}

/** An answer of `status`, with `headers` and `body`, none where left out. */
export function answer(
    status: number,
    headers: readonly (readonly [string, string])[] = [],
    body: string | Uint8Array | null = '',
): HttpResponse {
    return { status, headers, body };
}

/** A sender that answers with each of `statuses` in turn. */
export function answering(...statuses: number[]): Scripted {
    return new Scripted(...statuses.map((status) => answer(status)));
}

/** The status a request through `send` was answered with, or the error it was refused with. */
export async function heard(
    send: (request: HttpRequest) => Promise<HttpResponse>,
    sending: HttpRequest = request(),
): Promise<number | HttpError> {
    try {
        return (await send(sending)).status;
    } catch (error) {
        if (error instanceof HttpError) {
            return error;
        }
        throw error;
    }
}
