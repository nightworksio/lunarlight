// Why a document, a delivery or an answer was refused.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** A reason that says nothing beside itself. */
type Plain =
    | 'too_large'
    | 'too_deep'
    | 'not_json'
    | 'repeated'
    | 'not_object'
    | 'context'
    | 'missing'
    | 'shape'
    | 'bad_id'
    | 'misnamed'
    | 'not_actor'
    | 'no_key'
    | 'bad_key'
    | 'unconfirmed'
    | 'no_inbox'
    | 'not_activity_json'
    | 'status'
    | 'misdirected'
    | 'algorithm'
    | 'forged'
    | 'keyless'
    | 'impersonated'
    | 'signature'
    | 'bad_resource'
    | 'no_actor'
    | 'no_schema';

/** What each of them says. */
const SAID: Readonly<Record<Plain, () => Message>> = {
    too_large: messages.kindTooLarge,
    too_deep: messages.kindTooDeep,
    not_json: messages.kindNotJson,
    repeated: messages.kindRepeated,
    not_object: messages.kindNotObject,
    context: messages.kindContext,
    missing: messages.kindMissing,
    shape: messages.kindShape,
    bad_id: messages.kindBadId,
    misnamed: messages.kindMisnamed,
    not_actor: messages.kindNotActor,
    no_key: messages.kindNoKey,
    bad_key: messages.kindBadKey,
    unconfirmed: messages.kindUnconfirmed,
    no_inbox: messages.kindNoInbox,
    not_activity_json: messages.kindNotActivityJson,
    status: messages.kindStatus,
    misdirected: messages.kindMisdirected,
    algorithm: messages.kindAlgorithm,
    forged: messages.kindForged,
    keyless: messages.kindKeyless,
    impersonated: messages.kindImpersonated,
    signature: messages.kindSignature,
    bad_resource: messages.kindBadResource,
    no_actor: messages.kindNoActor,
    no_schema: messages.kindNoSchema,
};

/** Why a digest does not name a body: the reason, and what `lunarlight-signature` says of it. */
export interface Unnamed {
    readonly reason: 'digest_mismatch' | 'digest_unknown' | 'digest_too_long' | 'digest_malformed';
    readonly message: Message;
}

/** What went wrong: the name the reason has in every language. */
export type Reason = Plain | Unnamed['reason'];

/** What was refused by a signature's or a digest's own refusal, which is part of what it says. */
interface Refusal {
    readonly reason: Reason;
    readonly kind: string;
    readonly message: Message;
}

/**
 * Why something was refused: its {@link Reason}, with the status a server answered or the kind the
 * signature's own refusal names, where either is the reason.
 *
 * None of them holds what was refused. A document holds whatever its server wrote, and a
 * delivery's headers may carry a credential, so an error says what kind of thing was wrong.
 */
export class ActivityPubError extends Error implements Says {
    override readonly name = 'ActivityPubError';
    /** What it says, in no language. */
    readonly said: Said;
    /** What went wrong. */
    readonly reason: Reason;
    /**
     * What went wrong, the same in every language: the reason, and for a signature that is
     * refused, the kind its own refusal names, such as `stale`, `uncovered` or `unsigned`.
     */
    readonly kind: string;
    /** The status the server answered, where that is the reason. */
    readonly status: number | undefined;
    /**
     * The most bytes of a server's answer that were read, where it was longer and the answer named
     * them: the limit that held, which may be less than the request asked for.
     */
    readonly mostBytes: number | undefined;

    constructor(why: Plain | Refusal, status?: number, mostBytes?: number) {
        const refused =
            typeof why === 'string' ? { reason: why, kind: why, message: SAID[why]() } : why;
        const message = saying(refused.message, status, mostBytes);
        super(message.english);
        this.said = message.said;
        this.reason = refused.reason;
        this.kind = refused.kind;
        this.status = status;
        this.mostBytes = mostBytes;
    }

    /** Why the signature was refused, or could not be made or checked: its kind, and what it says. */
    static signature(kind: string, reason: Message): ActivityPubError {
        const message = messages.partSignature(messages.kindSignature(), reason);
        return new ActivityPubError({ reason: 'signature', kind, message });
    }

    /** Why a delivery's digest does not name its body. */
    static digest({ reason, message }: Unnamed): ActivityPubError {
        return new ActivityPubError({
            reason,
            kind: reason,
            message: messages.kindDigest(message),
        });
    }
}

/** `said`, with the most bytes read of an answer too long and the status the server answered, where there are any. */
function saying(said: Message, status?: number, mostBytes?: number): Message {
    const read = mostBytes === undefined ? said : messages.partLimit(said, mostBytes);
    return status === undefined ? read : messages.partStatus(read, status);
}

/** An error of `reason`, to be thrown. */
export function refused(reason: Plain): ActivityPubError {
    return new ActivityPubError(reason);
}
