// Why the FIDO Metadata Service's metadata was not taken, by the same kinds as in Rust.

import type { x509 } from '@nightworksio/lunarlight-crypto';
import { tooLongClause } from '@nightworksio/lunarlight-http';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

/** What each kind means, word for word what the crate says, in the order metadata is checked in. */
const SAYS = {
    unanswered: 'the metadata service did not answer',
    answered: 'the metadata service answered with a status that is no metadata',
    too_long: 'the metadata is longer than is read',
    unreadable: 'the metadata is not a JWS with the certificates of its key',
    algorithm: 'the metadata is signed under an algorithm that is not taken',
    chain: "the metadata's certificates are not taken",
    signature: "the metadata's signature does not hold",
    signer: 'the metadata is signed by another than the metadata service',
    contents: 'what the metadata says is not written as FIDO writes it',
    older: 'the metadata is older than the metadata held',
    expired: "the metadata's next issue is overdue",
} as const;

/** What was wrong with metadata, by the name it has in every language. */
export type MetadataKind = keyof typeof SAYS;

/** Every kind, in the order metadata is checked in, as Rust declares them. */
export const METADATA_KINDS: readonly MetadataKind[] = Object.keys(SAYS) as MetadataKind[];

/** What metadata that was not taken means. */
const UNTAKEN = 'No list of models was read from it, and the one held stands as it did.';

/** What happened and what to do, for metadata that is not the newest. */
const STALE = [
    'The metadata is not the newest there is.',
    "Fetch it from the service itself rather than from a copy, and see that this machine's clock is right.",
] as const;

/** What happened and what to do, for each kind but those of metadata that does not hold. */
const EXPLAINED: Readonly<Partial<Record<MetadataKind, readonly [string, string]>>> = {
    unanswered: [
        'The metadata service did not answer.',
        'Check that it can be reached from here, then try again.',
    ],
    answered: [
        'The metadata service answered with no metadata.',
        'Check the address metadata is fetched from, and try again later.',
    ],
    too_long: [
        'The metadata is longer than is read.',
        "Check that the address is the metadata service's, which answers with some ten megabytes.",
    ],
    chain: [
        'The certificates of the metadata are not taken.',
        'Give the roots of the service that signs it, and see that the revocation lists of its authorities can be fetched.',
    ],
    signer: [
        'The metadata is signed by another than the metadata service.',
        "Give the name the service's certificate is made out to, and fetch the metadata from that service.",
    ],
    older: STALE,
    expired: STALE,
};

/** What an error holds beside its kind. */
interface Told {
    readonly status?: number | undefined;
    readonly retryAfter?: bigint | undefined;
    readonly mostBytes?: number | undefined;
    readonly chain?: x509.ChainError | undefined;
    readonly cause?: unknown;
}

/** `kind` in words, with what `told` adds, as the Rust crate's error writes it. */
function message(kind: MetadataKind, { status, mostBytes, chain, cause }: Told): string {
    const answered = `${SAYS[kind]}${tooLongClause(mostBytes)}`;
    if (status !== undefined) {
        return `${answered} (${String(status)})`;
    }
    const beneath = chain ?? cause;
    return beneath instanceof Error ? `${answered}: ${beneath.message}` : answered;
}

/**
 * Why metadata was not taken: its kind, with the rule its certificates broke, or what the service
 * answered. It holds nothing of the metadata.
 */
export class MetadataError extends Error implements Explain {
    override readonly name = 'MetadataError';
    /** What went wrong, the same in every language. */
    readonly kind: MetadataKind;
    /** The status the service answered with, where that is why. */
    readonly status: number | undefined;
    /** How long the service asked to be left alone, in nanoseconds, where it asked. */
    readonly retryAfter: bigint | undefined;
    /** The most bytes of an answer too long that were read. */
    readonly mostBytes: number | undefined;
    /**
     * The rule of a chain its certificates broke, where that is why: `revocation_unknown` where a
     * revocation list could not be had.
     */
    readonly chain: x509.ChainError | undefined;

    /** @internal */
    constructor(kind: MetadataKind, told: Told = {}) {
        super(message(kind, told), { cause: told.chain ?? told.cause });
        this.kind = kind;
        this.status = told.status;
        this.retryAfter = told.retryAfter;
        this.mostBytes = told.mostBytes;
        this.chain = told.chain;
    }

    explain(code: Code): Problem {
        const [what, todo] = EXPLAINED[this.kind] ?? [
            'The metadata cannot be read, or its signature does not hold.',
            'Fetch it again, whole, as the service serves it.',
        ];
        return new Problem(code, what, UNTAKEN, todo, this.message);
    }
}
