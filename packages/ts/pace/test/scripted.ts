// What the tests share: a sender that answers as it is told, in turn, and a request of the notes.

import type { HttpRequest, HttpResponse, Send } from '@nightworksio/lunarlight-http';
import { HttpError, httpRequest } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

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

/**
 * A sender that answers each request with the next of what it was told, a response, or an error it
 * throws, and refuses a request it was told nothing for: every request a test sends is one it said
 * would be sent, and {@link Scripted.finish} says every answer it told was asked for.
 */
export class Scripted {
    readonly sent: HttpRequest[] = [];
    readonly #answers: (HttpResponse | HttpError | Error)[];

    constructor(...answers: (HttpResponse | HttpError | Error)[]) {
        this.#answers = answers;
    }

    readonly send: Send = (request) => {
        this.sent.push(request);
        const next = this.#answers.shift();
        if (next === undefined) {
            return Promise.reject(
                new Error(`a request nobody told an answer for: ${request.method}`),
            );
        }
        return next instanceof Error ? Promise.reject(next) : Promise.resolve(next);
    };

    /** Throws where an answer it was told was never asked for. */
    finish(): void {
        if (this.#answers.length > 0) {
            throw new Error(`${this.#answers.length} answers were never asked for`);
        }
    }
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
