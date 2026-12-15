// Why a document, a delivery or an answer was refused.

import { tooLongClause } from '@nightworksio/lunarlight-http';

const SENTENCES = {
    too_large: 'the document is longer than is read',
    too_deep: 'the document nests deeper than is read',
    not_json: 'the document is not JSON',
    repeated: 'the document has an object with a key more than once',
    not_object: 'the document is not a JSON object',
    context: 'the document does not name the Activity Streams context',
    missing: 'the document lacks a member that is read',
    shape: 'the document has a member that is not of the type it must be',
    bad_id: 'the id is not an HTTPS URL naming a host, written as a URL parser writes it',
    misnamed:
        "the document is not the one it was fetched as, or names another actor as the key's owner",
    not_actor: "the document is not an actor's",
    no_key: 'the document holds no key under the id asked for',
    bad_key: "the key's PEM is not a public key that is read",
    unconfirmed: 'the actor the key names as its owner does not list the key',
    no_inbox: 'the actor names no inbox on its own origin',
    not_activity_json: 'the server did not answer the document as ActivityPub JSON',
    status: 'the server did not answer with a success',
    misdirected: 'the delivery was signed for another host',
    algorithm:
        "the signature names an algorithm no actor's key is used with, or the key is of a kind no delivery is signed with",
    digest_mismatch: "the delivery's digest does not name its body: a digest is not the body's",
    digest_unknown:
        "the delivery's digest does not name its body: it names no algorithm that is checked",
    digest_too_long: "the delivery's digest does not name its body: it is longer than is read",
    digest_malformed: "the delivery's digest does not name its body: it is not in its form",
    forged: "the delivery's signature is not the key's",
    impersonated:
        'the activity names an actor other than the owner of the key that signed it, or has its id on another origin',
    signature: "the delivery's signature is refused",
    bad_resource: 'the resource is neither an account nor a URL that is read',
    no_actor: 'the WebFinger answer names no ActivityPub actor',
    no_schema: 'the NodeInfo discovery lists no schema that is read',
} as const;

/** What went wrong: the name the reason has in every language. */
export type Reason = keyof typeof SENTENCES;

/**
 * Why something was refused: its {@link Reason}, with the status a server answered or the kind the
 * signature's own refusal names, where either is the reason.
 *
 * None of them holds what was refused. A document holds whatever its server wrote, and a
 * delivery's headers may carry a credential, so an error says what kind of thing was wrong.
 */
export class ActivityPubError extends Error {
    override readonly name = 'ActivityPubError';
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

    constructor(reason: Reason, status?: number, refused?: Refusal, mostBytes?: number) {
        super(said(SENTENCES[reason], status, refused, mostBytes));
        this.reason = reason;
        this.kind = refused?.kind ?? reason;
        this.status = status;
        this.mostBytes = mostBytes;
    }

    /** Why the signature was refused, or could not be made or checked. */
    static signature(kind: string, sentence: string): ActivityPubError {
        return new ActivityPubError('signature', undefined, { kind, sentence });
    }
}

/** A signature's own refusal: its kind, and what it says. */
interface Refusal {
    readonly kind: string;
    readonly sentence: string;
}

/**
 * The message of an error whose reason says `sentence`: with the signature's own refusal where
 * there is one, or else with the most bytes read of an answer too long and the status the server
 * answered, where there are any.
 */
function said(sentence: string, status?: number, refused?: Refusal, mostBytes?: number): string {
    if (refused !== undefined) {
        return `${sentence}: ${refused.sentence}`;
    }
    const read = `${sentence}${tooLongClause(mostBytes)}`;
    return status === undefined ? read : `${read} (${status})`;
}

/** An error of `reason`, to be thrown. */
export function refused(reason: Reason): ActivityPubError {
    return new ActivityPubError(reason);
}
