// Why a provider's request was not written, or its answer says the message was not taken, the same
// kinds in every language.

import { Credential } from '@nightworksio/lunarlight-http';
import { writeSeconds } from '@nightworksio/lunarlight-units';

/** A mail provider whose HTTP API a message is sent through, by the name a vector writes it with. */
export type Provider = 'postmark' | 'resend' | 'mailgun' | 'graph' | 'gmail' | 'ses';

/** Each provider as its own documentation names it. */
export const PROVIDERS: Readonly<Record<Provider, string>> = {
    postmark: 'Postmark',
    resend: 'Resend',
    mailgun: 'Mailgun',
    graph: 'Microsoft Graph',
    gmail: 'Gmail',
    ses: 'Amazon SES',
};

/** What went wrong, before the request was sent or in what the provider answered. */
export type VendorKind =
    | 'bad_url'
    | 'bad_domain'
    | 'bad_user'
    | 'bad_credentials'
    | 'ascii_only'
    | 'blind_unwritten'
    | 'too_many_recipients'
    | 'too_large'
    | 'inline_without_html'
    | 'bad_tag'
    | 'holds_boundary'
    | 'unsupported'
    | 'rejected_recipient'
    | 'rate_limited'
    | 'auth_failed'
    | 'provider_down'
    | 'transient'
    | 'refused';

/**
 * What each kind says, by the name it has in every language. None of them holds what was refused:
 * an address, a tag and a provider's words are the caller's or the provider's.
 */
const SENTENCES: Readonly<Record<VendorKind, string>> = {
    bad_url: 'the base URL is not https, or plain http to this machine',
    bad_domain:
        'the sending domain is not labels of ASCII letters, digits and hyphens joined by single dots',
    bad_user: 'the sending user is empty, . or ..',
    bad_credentials: Credential.REFUSED,
    ascii_only: 'the provider takes addresses of ASCII alone',
    blind_unwritten:
        "the provider reads the recipients from the message's fields alone, and the message has blind copies and no Bcc field: write it with its Bcc field, or send each blind copy a message of its own",
    too_many_recipients: 'the message names more recipients than the provider takes',
    too_large: 'the message is larger than the provider takes',
    inline_without_html: 'the message carries an inline part and no HTML to show it',
    bad_tag:
        'a tag or a metadata entry holds characters the provider does not take, is longer than it takes or names a key twice, or there are more of them than it takes',
    holds_boundary: 'the message holds the boundary of the form it is sent in',
    unsupported: 'the provider takes nothing of what is asked',
    rejected_recipient: 'the provider refused a recipient',
    rate_limited: 'the provider refused for its rate limit or its quota',
    auth_failed: 'the provider did not take the credential, or it may not send',
    provider_down: 'the provider failed on its side',
    transient: 'the provider asked to be asked again later',
    refused: 'the provider refused the request',
};

/** Every kind of a provider's error. */
export const VENDOR_KINDS: readonly VendorKind[] = Object.keys(SENTENCES) as VendorKind[];

/** What of a provider's answer, or of the message, is part of an error's reason. */
export interface Answered {
    /** The status the provider answered with. */
    readonly status?: number;
    /** The provider's own code for the refusal, a word of ASCII letters, digits and `_`. */
    readonly code?: string;
    /**
     * How long its `Retry-After` asked to wait, in nanoseconds, as http's `retryAfterOf` reads it,
     * where the refusal is one to send again.
     */
    readonly retryAfter?: bigint;
    /** What its answer said, withheld and cut short; never part of the message. */
    readonly said?: string;
    /** How many recipients or bytes the message is, and how many it may be. */
    readonly sizes?: readonly [number, number] | undefined;
}

/**
 * Why a provider's request was not written, or its answer did not take the message: the kind, the
 * provider, the status, the provider's own code, the wait it asked for and the sizes that did not
 * fit; and what it said as an excerpt with every credential withheld, which the message leaves out.
 */
export class VendorError extends Error {
    override readonly name = 'VendorError';
    /** What went wrong, by the name it has in every language. */
    readonly kind: VendorKind;
    /** The provider it was written for, or that answered. */
    readonly provider: Provider;
    /** What of the answer, or of the message, is part of the reason. */
    readonly answered: Answered;

    constructor(kind: VendorKind, provider: Provider, answered: Answered = {}) {
        super(sentence(kind, provider, answered));
        this.kind = kind;
        this.provider = provider;
        this.answered = answered;
    }

    /**
     * Whether the same request may pass if it is sent again later: the provider refused for its
     * rate limit, failed on its side, or asked to be asked again.
     */
    get transient(): boolean {
        return (
            this.kind === 'rate_limited' ||
            this.kind === 'provider_down' ||
            this.kind === 'transient'
        );
    }
}

/** The provider, the reason, then the status and the code, the wait and the sizes, where there are any. */
function sentence(
    kind: VendorKind,
    provider: Provider,
    { status, code, retryAfter, sizes }: Answered,
): string {
    let said = `${PROVIDERS[provider]}: ${SENTENCES[kind]}`;
    if (status !== undefined) {
        said += code === undefined ? ` (${status})` : ` (${status} ${code})`;
    }
    if (retryAfter !== undefined) {
        // In seconds, as Rust's `as_secs_f64` makes them and Rust writes them.
        said += `, and asked to wait ${writeSeconds(retryAfter)} s`;
    }
    if (sizes !== undefined) {
        const what = kind === 'too_many_recipients' ? 'recipients' : 'bytes';
        said += `: it is ${sizes[0]} ${what}, and may be ${sizes[1]}`;
    }
    return said;
}
