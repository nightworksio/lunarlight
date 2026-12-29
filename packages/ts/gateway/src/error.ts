// Why a frame was not read, a frame not sent, or a session stopped, by the same kinds as in Rust.

import { Credential } from '@nightworksio/lunarlight-http';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why a frame was not read, a frame not sent, or a session stopped, by its name in every language. */
export type Kind =
    | 'unreadable'
    | 'too_large'
    | 'too_deep'
    | 'repeated'
    | 'malformed'
    | 'closed'
    | 'disabled'
    | 'refused'
    | 'unreachable'
    | 'outside'
    | 'bad_url'
    | 'bad_token'
    | 'bad_agent'
    | 'not_ready'
    | 'bad_payload'
    | 'oversized'
    | 'reserved'
    | 'limited';

/** What each kind says, as a message without its full stop. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    unreadable: messages.reasonUnreadable,
    too_large: messages.reasonTooLarge,
    too_deep: messages.reasonTooDeep,
    repeated: messages.reasonRepeated,
    malformed: messages.reasonMalformed,
    closed: messages.reasonClosed,
    disabled: messages.reasonDisabled,
    refused: messages.reasonRefused,
    unreachable: messages.reasonUnreachable,
    outside: messages.reasonOutside,
    bad_url: messages.reasonBadUrl,
    bad_token: () => Credential.refused(),
    bad_agent: messages.reasonBadAgent,
    not_ready: messages.reasonNotReady,
    bad_payload: messages.reasonBadPayload,
    oversized: messages.reasonOversized,
    reserved: messages.reasonReserved,
    limited: messages.reasonLimited,
};

/** Every kind, in the order Rust lists them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/** What an error holds beside its kind, each where it is part of it. */
export interface Context {
    /** The byte of the frame where it is wrong, where a frame was read. */
    readonly offset?: number;
    /** The close code the platform ended the connection with, for `closed`. */
    readonly closeCode?: number;
    /** The status the platform answered with, for `refused`. */
    readonly status?: number;
    /**
     * The error code the platform named a refusal by, where it is one of the codes that refuse the
     * token: a short word, which holds nothing of what was sent.
     */
    readonly answered?: string;
    /** How many milliseconds until the rate limit lets one more through, for `limited`. */
    readonly retryAfter?: number;
}

/**
 * Why a frame was not read, a frame not sent, or a session stopped.
 *
 * It holds numbers, and of what the platform said only an error code that is a short word. It never
 * holds a frame, so any of it may be printed.
 */
export class GatewayError extends Error implements Says {
    override readonly name = 'GatewayError';
    /** What it says, in no language: the platform's word is private. */
    readonly said: Said;
    /** Why, by the name it has in every language. */
    readonly kind: Kind;
    /** The byte of the frame where it is wrong, where a frame was read. */
    readonly offset: number | undefined;
    /** The close code the platform ended the connection with, for `closed`. */
    readonly closeCode: number | undefined;
    /** The status the platform answered with, for `refused`. */
    readonly status: number | undefined;
    /**
     * The error code the platform named a refusal by, where it is a short word. It is `answered`
     * in every client, as `said` is what an error says.
     */
    readonly answered: string | undefined;
    /**
     * How many milliseconds until the rate limit lets one more through, for `limited`, rounded up,
     * so a caller that waits as long is let through.
     */
    readonly retryAfter: number | undefined;

    constructor(kind: Kind, context: Context = {}) {
        const message = messageOf(kind, context);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.offset = context.offset;
        this.closeCode = context.closeCode;
        this.status = context.status;
        this.answered = context.answered;
        this.retryAfter =
            context.retryAfter === undefined ? undefined : Math.ceil(context.retryAfter);
    }
}

/** The kind's message, then what the error holds around it, each where it holds it. */
function messageOf(
    kind: Kind,
    { offset, closeCode, status, answered, retryAfter }: Context,
): Message {
    let said = SAID[kind]();
    if (offset !== undefined) {
        said = messages.partAt(said, offset);
    }
    if (closeCode !== undefined) {
        said = messages.partCode(said, closeCode);
    }
    if (status !== undefined) {
        said = messages.partStatus(said, status);
    }
    if (answered !== undefined) {
        said = messages.partSaid(said, answered);
    }
    if (retryAfter !== undefined) {
        said = messages.partWait(said, Math.ceil(retryAfter));
    }
    return said;
}
