// What a sending came to, as the senders of this package read it.

import type { Timer } from '@nightworksio/lunarlight-clock';
import {
    HttpError,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Sending,
} from '@nightworksio/lunarlight-http';

import type { Answer } from './retry.ts';

/**
 * What sending `request` through `send` with `sending` came to: its answer, or the `HttpError` it
 * went unanswered with. Anything else thrown is no answer of the service, the reason of an aborted
 * signal among them, and is thrown on as it came.
 */
export async function answerOf(
    send: Send,
    request: HttpRequest,
    sending?: Sending,
): Promise<Answer> {
    try {
        return await send(request, sending);
    } catch (error) {
        if (error instanceof HttpError) {
            return error;
        }
        throw error;
    }
}

/**
 * Waits `milliseconds` through `timer`, or until `signal` is aborted, and then throws its reason. A
 * timer's wait cannot be called off, so it runs out unheeded; the signal is read once more after
 * the wait, so a request given up while its wait ran out is not sent either.
 */
export async function waited(
    timer: Timer,
    milliseconds: number,
    signal: AbortSignal | undefined,
): Promise<void> {
    const sleeping = timer.sleep(milliseconds);
    if (signal === undefined) {
        return sleeping;
    }
    // The listener that settles the wait for the abort, kept to be taken off once the wait is over.
    const listening: (() => void)[] = [];
    const aborted = new Promise<void>((resolve) => {
        const stop = (): void => {
            resolve();
        };
        listening.push(stop);
        signal.addEventListener('abort', stop, { once: true });
        if (signal.aborted) {
            stop();
        }
    });
    try {
        await Promise.race([aborted, sleeping]);
    } finally {
        for (const stop of listening) {
            signal.removeEventListener('abort', stop);
        }
    }
    signal.throwIfAborted();
}

/** `answer` handed back as a sender hands it: the response, or the error thrown. */
export function handedBack(answer: Answer): HttpResponse {
    if (answer instanceof HttpError) {
        throw answer;
    }
    return answer;
}
