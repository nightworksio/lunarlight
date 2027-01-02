// Resend's read-back: the request asking Resend for a message it sent, and its answer read as the
// `Message-ID` field Resend wrote into it, as the Rust crate's `vendors` module asks and reads. A
// refusal is read as every other answer's is.

import { percentEncode } from '@nightworksio/lunarlight-encoding';
import { type HttpResponse, isSegmentValue, succeeded } from '@nightworksio/lunarlight-http';

import { MessageId } from '../address.ts';
import { MOST_ANSWER_BYTES, documentOf, keptId, refusal } from './answer.ts';
import { type Provider, VendorError } from './error.ts';

/**
 * The path below the base of Resend's `GET /emails/{id}` for the message `provider` sent as `id`.
 * It throws a `readBack` {@link VendorError}: `unsupported` where the provider is not Resend, and
 * `bad_id` where `id` is not one it gives. An id that is kept and that a path segment holds is
 * written percent-encoded, so no id reaches another path.
 */
export function messageIdPath(provider: Provider, id: string): string {
    if (provider !== 'resend') {
        throw new VendorError('unsupported', provider, { readBack: true });
    }
    if (!keptId(id) || !isSegmentValue(id)) {
        throw new VendorError('bad_id', provider, { readBack: true });
    }
    return `/emails/${percentEncode(id)}`;
}

/**
 * The most bytes of the answer to a message id request that are read: the answer repeats the
 * message's HTML and text, so it may be as long as a message, `most`, and `MOST_ANSWER_BYTES` more.
 */
export function mostReadBack(most: number): number {
    return most + MOST_ANSWER_BYTES;
}

/**
 * What `response` from `provider`, the answer to `Api.messageIdRequest`, says: the `Message-ID`
 * field Resend wrote into the message it sent, its `message_id`, read as {@link MessageId.parse}
 * reads one, or `undefined` where the answer names none, its `message_id` `null` or left out. Its
 * body is read up to `most` bytes. Each {@link VendorError} it throws is `readBack`: `unsupported`
 * where the provider is not Resend; `bad_answer` where a success is no JSON object, is longer than
 * is read, names a member twice, or has a `message_id` that is neither `null` nor a message id; and
 * for any other status the refusal `read` names.
 */
export function readMessageId(
    provider: Provider,
    most: number,
    response: HttpResponse,
): MessageId | undefined {
    if (provider !== 'resend') {
        throw new VendorError('unsupported', provider, { readBack: true });
    }
    const document = documentOf(response, most);
    if (!succeeded(response)) {
        throw refusal(provider, document, response, true);
    }
    const unread = (): VendorError =>
        new VendorError('bad_answer', provider, { status: response.status, readBack: true });
    if (document === undefined) {
        throw unread();
    }
    // A member that is `null` is read as none, as one left out is.
    const id = document.member('message_id');
    if (id === undefined) {
        return undefined;
    }
    if (typeof id !== 'string') {
        throw unread();
    }
    try {
        return MessageId.parse(id);
    } catch {
        // A text that is no message id is refused with a `MailError`, and nothing else.
        throw unread();
    }
}
