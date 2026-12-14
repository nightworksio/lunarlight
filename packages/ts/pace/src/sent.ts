// What a sending came to, as the senders of this package read it.

import {
    HttpError,
    type HttpRequest,
    type HttpResponse,
    type Send,
} from '@nightworksio/lunarlight-http';

import type { Answer } from './retry.ts';

/**
 * What sending `request` through `send` came to: its answer, or the `HttpError` it went unanswered
 * with. Anything else thrown is no answer of the service, and is thrown on as it came.
 */
export async function answerOf(send: Send, request: HttpRequest): Promise<Answer> {
    try {
        return await send(request);
    } catch (error) {
        if (error instanceof HttpError) {
            return error;
        }
        throw error;
    }
}

/** `answer` handed back as a sender hands it: the response, or the error thrown. */
export function handedBack(answer: Answer): HttpResponse {
    if (answer instanceof HttpError) {
        throw answer;
    }
    return answer;
}
