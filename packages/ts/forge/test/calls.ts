// The calls past those `answer.ts` names, which a package answers: the core's in `extra/core.ts`,
// and each family's in the test of its own package, which hands them to `answerWith`.

import type { Fields } from '../../tools/vectors.ts';
import type { Flow, Repository } from '../src/index.ts';

/** Calls of one package past those `answer.ts` names. */
export interface Calls {
    /** The calls, each by the key of its object. */
    readonly calls: readonly string[];
    /** The flow the call `name`, one of `calls`, makes of `value` on `asked`. */
    readonly flow: (asked: Repository, name: string, value: unknown) => Flow<unknown>;
    /** What a flow of these found, as a vector writes it, or nothing where it is none of theirs. */
    readonly written: (found: unknown) => unknown;
    /**
     * The kinds of case it answers whole, each by its first directory, with what it answers for an
     * input of that kind: a family whose cases are a kind of their own, and make no call.
     */
    readonly kinds?: Readonly<Record<string, (input: Fields) => unknown>>;
}

/** The calls past those `answer.ts` names that a case may make: the core's, and a family's. */
export type Known = readonly Calls[];

/** What the first of the calls `known` that writes `found` writes of it, or nothing. */
export function writtenBy(known: Known, found: unknown): unknown {
    for (const one of known) {
        const theirs = one.written(found);
        if (theirs !== undefined) {
            return theirs;
        }
    }
    return undefined;
}
