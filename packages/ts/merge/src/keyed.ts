// Two maps merged by their keys, over the map both started from.

import { byBytes, isList } from '@nightworksio/lunarlight-shared';

/** One of the two sides of a merge: the side it is made for, or the side that is merged in. */
export type Side = 'ours' | 'theirs';

/** Both sides, ours first. */
export const SIDES: readonly Side[] = ['ours', 'theirs'];

/**
 * How two sides disagree about a key, by the name each kind has in every language.
 *
 * - `both_edited`: the base holds the key, and each side changed it to another value.
 * - `edited_and_deleted`: the base holds the key, one side changed its value and the other removed
 *   it.
 * - `both_added`: the base does not hold the key, and each side added it with another value.
 */
export type ConflictKind = 'both_edited' | 'edited_and_deleted' | 'both_added';

/** Every kind of conflict, in the order the Rust crate declares them. */
export const CONFLICTS: readonly ConflictKind[] = [
    'both_edited',
    'edited_and_deleted',
    'both_added',
];

/**
 * What tells a merge whether a side changed a key, and whether two sides came to the same value.
 *
 * A merge holds three maps and decides by two questions alone, so what a value is, and what it
 * means for one to have changed, is the caller's: `B` is what the base holds for a key, and `V`
 * what a side holds.
 *
 * The base need not hold values. Where it holds a digest of each value as it was, `B` is the
 * digest, and the caller's judge answers `changed` by the digest of the side's value: a merge then
 * needs no copy of what both sides started from.
 */
export interface Judge<B, V> {
    /**
     * Whether a side changed `key`: `base` is what the base holds for it, and `side` what the side
     * does, each `undefined` where it holds nothing. A merge never asks about a key neither holds:
     * nothing became nothing, which is no change.
     */
    changed(key: string, base: B | undefined, side: V | undefined): boolean;
    /**
     * Whether two sides that both changed a key came to the same value, so that there is nothing
     * to choose between them.
     */
    same(a: V, b: V): boolean;
}

/** An object of JSON, by its keys. */
type Members = Readonly<Record<string, unknown>>;

/**
 * Whether `a` and `b` are the same value of JSON: the same text, number, truth or `null`, lists of
 * the same values in the same order, or objects of the same keys with the same values, in any
 * order.
 */
function alike(a: unknown, b: unknown): boolean {
    if (a === b) {
        return true;
    }
    if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) {
        return false;
    }
    if (isList(a) || isList(b)) {
        return (
            isList(a) &&
            isList(b) &&
            a.length === b.length &&
            a.every((item, at) => alike(item, b[at]))
        );
    }
    const [mine, yours] = [a as Members, b as Members];
    const keys = Object.keys(mine);
    return (
        keys.length === Object.keys(yours).length &&
        keys.every((key) => Object.hasOwn(yours, key) && alike(mine[key], yours[key]))
    );
}

/**
 * The judge of a base that holds values as the sides do, each a value of JSON: a side changed a key
 * where what it holds is not the same value as what the base holds, and two sides came to the same
 * value where theirs are the same.
 */
export const EQUAL: Judge<unknown, unknown> = {
    changed: (_key, base, side) => !alike(base, side),
    same: alike,
};

/**
 * A key both sides changed, to values that are not the same. It holds what each of the three maps
 * holds for the key, each left out where its map holds nothing, so that whoever settles it has
 * everything the merge had.
 */
export interface Conflict<B, V> {
    /** The key. */
    readonly key: string;
    /** How the sides disagree. */
    readonly kind: ConflictKind;
    /** The side that removed the key, where the kind is `edited_and_deleted`. */
    readonly deleted?: Side;
    /** What the base holds for it. */
    readonly base?: B;
    /** What ours holds for it. */
    readonly ours?: V;
    /** What theirs holds for it. */
    readonly theirs?: V;
}

/** Two maps merged: every key the sides agree on, and every key they do not. */
export interface Merged<B, V> {
    /**
     * Every key that is settled, with its value, in the order of the keys' bytes of UTF-8. A key
     * in `conflicts` is not here: no side's value is taken for it until somebody chooses.
     */
    readonly merged: ReadonlyMap<string, V>;
    /** Every key the sides disagree on, in the order of the keys' bytes of UTF-8. */
    readonly conflicts: readonly Conflict<B, V>[];
}

/**
 * `ours` and `theirs` merged over `base`, the map both started from, as `judge` tells a change.
 *
 * For each key any of the three holds:
 *
 * - where neither side changed it, it is as ours holds it;
 * - where one side changed it, it is as that side holds it, so a value one side edited, a key one
 *   side added and a key one side removed each survive;
 * - where both changed it and came to the same, both removing it or both holding values the judge
 *   calls the same, it is as ours holds it;
 * - where both changed it otherwise, it is a {@link Conflict}, and no value is taken for it.
 *
 * A map holds no `undefined`: a key whose value is `undefined` is a key the map does not hold,
 * which is how a judge is told of one.
 */
export function merge<B, V>(
    base: ReadonlyMap<string, B>,
    ours: ReadonlyMap<string, V>,
    theirs: ReadonlyMap<string, V>,
    judge: Judge<B, V>,
): Merged<B, V> {
    const merged = new Map<string, V>();
    const conflicts: Conflict<B, V>[] = [];
    const keys = new Set([...base.keys(), ...ours.keys(), ...theirs.keys()]);
    for (const key of [...keys].sort(byBytes)) {
        const [was, mine, yours] = [base.get(key), ours.get(key), theirs.get(key)];
        // Nothing that became nothing is no change, whatever the judge would say of it: so a key a
        // side is said to have changed is one the base or that side holds.
        const changed = (side: V | undefined): boolean =>
            (was !== undefined || side !== undefined) && judge.changed(key, was, side);
        const [oursChanged, theirsChanged] = [changed(mine), changed(yours)];
        if (!theirsChanged || !oursChanged) {
            const value = theirsChanged ? yours : mine;
            if (value !== undefined) {
                merged.set(key, value);
            }
        } else if (mine !== undefined && yours !== undefined && judge.same(mine, yours)) {
            merged.set(key, mine);
        } else if (mine !== undefined || yours !== undefined) {
            conflicts.push(conflict(key, was, mine, yours));
        }
    }
    return { merged, conflicts };
}

/**
 * The conflict over `key`, which both sides changed to values that are not the same, as each map
 * holds it: at least one side holds it, and the base does where a side holds nothing.
 */
function conflict<B, V>(
    key: string,
    base: B | undefined,
    ours: V | undefined,
    theirs: V | undefined,
): Conflict<B, V> {
    const gone = theirs === undefined ? 'theirs' : undefined;
    const deleted = ours === undefined ? 'ours' : gone;
    const held = base === undefined ? 'both_added' : 'both_edited';
    return {
        key,
        kind: deleted === undefined ? held : 'edited_and_deleted',
        ...(deleted === undefined ? {} : { deleted }),
        ...(base === undefined ? {} : { base }),
        ...(ours === undefined ? {} : { ours }),
        ...(theirs === undefined ? {} : { theirs }),
    };
}
