// Why the FIDO Metadata Service's metadata was not taken, by the same kinds as in Rust.

import type { x509 } from '@nightworksio/lunarlight-crypto';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import {
    type Message,
    type Said,
    type Says,
    type Sentence,
    messageOf,
} from '@nightworksio/lunarlight-said';

import * as explained from './explained.ts';
import * as messages from './messages.ts';

/** What each kind says, in the order metadata is checked in. */
const SAID = {
    unanswered: (): Message => messages.metadataUnanswered(),
    answered: (): Message => messages.metadataAnswered(),
    too_long: (): Message => messages.metadataTooLong(),
    unreadable: (): Message => messages.metadataUnreadable(),
    algorithm: (): Message => messages.metadataAlgorithm(),
    chain: (): Message => messages.metadataChain(),
    signature: (): Message => messages.metadataSignature(),
    signer: (): Message => messages.metadataSigner(),
    contents: (): Message => messages.metadataContents(),
    older: (): Message => messages.metadataOlder(),
    expired: (): Message => messages.metadataExpired(),
} as const;

/** What was wrong with metadata, by the name it has in every language. */
export type MetadataKind = keyof typeof SAID;

/** Every kind, in the order metadata is checked in, as Rust declares them. */
export const METADATA_KINDS: readonly MetadataKind[] = Object.keys(SAID) as MetadataKind[];

/** What happened and what to do. */
type Explained = readonly [what: Sentence, todo: Sentence];

/** What happened and what to do, for metadata that is not the newest. */
function stale(): Explained {
    return [explained.explainedMetadataStaleWhat(), explained.explainedMetadataStaleTodo()];
}

/** What happened and what to do, for each kind but those of metadata that does not hold. */
const EXPLAINED: Readonly<Partial<Record<MetadataKind, () => Explained>>> = {
    unanswered: () => [
        explained.explainedMetadataUnansweredWhat(),
        explained.explainedMetadataUnansweredTodo(),
    ],
    answered: () => [
        explained.explainedMetadataAnsweredWhat(),
        explained.explainedMetadataAnsweredTodo(),
    ],
    too_long: () => [
        explained.explainedMetadataTooLongWhat(),
        explained.explainedMetadataTooLongTodo(),
    ],
    chain: () => [explained.explainedMetadataChainWhat(), explained.explainedMetadataChainTodo()],
    signer: () => [
        explained.explainedMetadataSignerWhat(),
        explained.explainedMetadataSignerTodo(),
    ],
    older: stale,
    expired: stale,
};

/** What an error holds beside its kind. */
interface Told {
    readonly status?: number | undefined;
    readonly retryAfter?: bigint | undefined;
    readonly mostBytes?: number | undefined;
    readonly chain?: x509.ChainError | undefined;
    readonly cause?: unknown;
}

/** What `kind` says, with what `told` adds, as the Rust crate's error says it. */
function saying(kind: MetadataKind, { status, mostBytes, chain, cause }: Told): Message {
    const reason = SAID[kind]();
    const answered = mostBytes === undefined ? reason : messages.partLimit(reason, mostBytes);
    if (status !== undefined) {
        return messages.partStatus(answered, status);
    }
    if (chain !== undefined) {
        return messages.because(answered, messageOf(chain));
    }
    return cause instanceof Error ? messages.becauseUnanswered(answered, cause.message) : answered;
}

/**
 * Why metadata was not taken: its kind, with the rule its certificates broke, or what the service
 * answered. It holds nothing of the metadata.
 */
export class MetadataError extends Error implements Explain, Says {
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
    /** What it says in no language, the refusal it passes on private in it. */
    readonly said: Said;
    readonly #message: Message;

    /** @internal */
    constructor(kind: MetadataKind, told: Told = {}) {
        const message = saying(kind, told);
        super(message.english, { cause: told.chain ?? told.cause });
        this.kind = kind;
        this.status = told.status;
        this.retryAfter = told.retryAfter;
        this.mostBytes = told.mostBytes;
        this.chain = told.chain;
        this.said = message.said;
        this.#message = message;
    }

    explain(code: Code): Problem {
        const [what, todo] = EXPLAINED[this.kind]?.() ?? [
            explained.explainedMetadataUnreadWhat(),
            explained.explainedMetadataUnreadTodo(),
        ];
        const means = explained.explainedMetadataUntaken();
        return Problem.saying(code, what, means, todo).withDetail(this.#message);
    }
}
