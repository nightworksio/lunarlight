// Which package answers each vector of `vectors/forge/`: this one, the core, or the package of one
// family of calls, `forge-pulls`, `forge-ci`, `forge-contents`, `forge-admin` or `forge-graphql`, or
// `forge-events`, the webhook deliveries, each through the core's runner. A family names in its package's `test/family.ts` the calls it
// answers, the words the names of its vectors hold, and whether it is done.
//
// A case of a kind a family answers whole is that family's. Else a case that makes no call, or one
// of the core's, is the core's. One whose call a family names is that family's. One whose call
// nobody names is the family's whose words its name holds, the first of them where it holds several
// families' words, and the core's where it holds none: the core then refuses it, as no package
// names its call. A family that is done answers each case that is its own, and fails on one whose
// call it does not name; one that is not done passes over such a case, and so does every other
// package, until it names that call. So no case is answered twice, and none is passed over by every
// package once each family is done.

import { admin } from '../../forge-admin/test/family.ts';
import { ci } from '../../forge-ci/test/family.ts';
import { contents } from '../../forge-contents/test/family.ts';
import { events } from '../../forge-events/test/family.ts';
import { graphql } from '../../forge-graphql/test/family.ts';
import { pulls } from '../../forge-pulls/test/family.ts';
import { vectorsOf } from '../../tools/files.ts';
import { type Fields, type Vector, kinded } from '../../tools/vectors.ts';
import { CORE_CALLS } from './answer.ts';

/** A family of calls a package of its own answers. */
export interface Family {
    /** Its name, its package's after `forge-`. */
    readonly name: string;
    /** The words the names of its vectors hold, each between dashes as a name writes it. */
    readonly words: readonly string[];
    /** The calls it answers, each by the key of its object. */
    readonly calls: readonly string[];
    /** Whether it is done, and answers every case that is its own. */
    readonly done: boolean;
    /** The kinds of case it answers whole, each by its first directory: cases that make no call. */
    readonly kinds?: readonly string[];
}

/** Every family, in the order a case's name is held to their words. */
export const FAMILIES: readonly Family[] = [pulls, ci, contents, admin, graphql, events];

/** The call `vector` makes, by the key of its object, where it makes one. */
function callOf(vector: Vector): string | undefined {
    const call = vector.input['call'];
    return typeof call === 'object' && call !== null ? Object.keys(call)[0] : undefined;
}

/** The family `vector` is the case of, or nothing where it is the core's. */
function familyOf(vector: Vector): Family | undefined {
    const whole = FAMILIES.find((family) =>
        family.kinds?.some((kind) => vector.path.startsWith(`${kind}/`)),
    );
    if (whole !== undefined) {
        return whole;
    }
    const call = callOf(vector);
    if (call === undefined || CORE_CALLS.includes(call)) {
        return undefined;
    }
    return (
        FAMILIES.find((family) => family.calls.includes(call)) ??
        FAMILIES.find((family) => family.words.some((word) => vector.path.includes(word)))
    );
}

/**
 * `vector`, and where it is a flow's, the place of each request it writes with its headers, as
 * `headed`, which the runner writes so and no other: the runner is handed its input alone.
 */
function headed(vector: Vector): Vector {
    const { ok } = (vector.expect ?? {}) as Fields;
    const { asked } = (ok ?? {}) as Fields;
    if (!Array.isArray(asked)) {
        return vector;
    }
    const places = asked.flatMap((request: unknown, at) =>
        typeof request === 'object' && request !== null && 'headers' in request ? [at] : [],
    );
    return { ...vector, input: { ...vector.input, headed: places } };
}

/**
 * `vector`, and where it names the member an answer did not read for, that it does, as `detailed`: a
 * refusal is held to it there alone, as every language tells it of no other case.
 */
function detailed(vector: Vector): Vector {
    return 'detail' in ((vector.expect ?? {}) as Fields)
        ? { ...vector, input: { ...vector.input, detailed: true } }
        : vector;
}

/** Every vector, its input holding what it does: a GitHub App's, below `app/`, by its first two. */
export function allCases(): Vector[] {
    return kinded(vectorsOf('forge'), (path) => (path.startsWith('app/') ? 2 : 1))
        .map(headed)
        .map(detailed);
}

/** The vectors the core answers. */
export function coreCases(): Vector[] {
    return allCases().filter((vector) => familyOf(vector) === undefined);
}

/** The vectors `family`'s package answers: those whose call it names, and once it is done, its own. */
export function familyCases(family: Family): Vector[] {
    return allCases().filter((vector) => {
        const call = callOf(vector);
        return (
            familyOf(vector) === family &&
            (family.done || (call !== undefined && family.calls.includes(call)))
        );
    });
}
