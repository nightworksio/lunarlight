// What each wildcard of a glob took of a path it matches.
//
// The path is walked once, as matching walks it, keeping every place in the glob the path so far
// can have reached, and each place carries the trail that led there: where the path stood each
// time it came to a place. Of two trails that reach one place,
// the one that gave the wildcards before it the shortest texts, the first from the left, is kept,
// and the other has no future the first has not: what is left of the glob takes what is left of
// the path alike from both. So the walk never backtracks, and the trail that reaches the end is the
// match in which each wildcard, the first first, takes as little as the rest of the glob lets it.
//
// A named slot is the exception: whether it may end where it does depends on where it started,
// which the caller's predicate is asked of, so a slot keeps a place for each place it may have
// started at, up to its bound. A word is not: whether it ends where it does is told by the
// character after it alone, so it keeps two places, one before it has taken a character and one
// after, and costs what a `*` costs.

import { Numbers, widthOf } from '@nightworksio/lunarlight-shared';

import { SLASH, point } from './class.ts';
import { type Read, type Token, inWord } from './tokens.ts';

/**
 * What a wildcard of a glob is: `star` for `*`, a run of stars, and `**` where it is no deep
 * segment; `one` for `?`; `class` for a class such as `[a-z]`; `deep` for a deep segment, `**`
 * alone, whose text for a `**` before more of the glob holds the `/` after each segment it took, so
 * that its text is what stands in its place, none at all among them; and `slot` for a named slot,
 * `{name}`, or a word, `{name:word}`.
 */
export type Wildcard = 'star' | 'one' | 'class' | 'deep' | 'slot';

/**
 * What a named slot would take of a path, which the predicate of {@link Glob.capturesWith} is asked
 * of: the slot's name, the text, where in the path it is, in UTF-16 code units, and what of the
 * path follows it, so that a caller may hold a slot to what stands after it as well as to what it
 * takes.
 */
export interface Candidate {
    /** The name of the slot. */
    readonly name: string;
    /** What the slot would take, which may be nothing. */
    readonly text: string;
    /** Where in the path the text starts. */
    readonly start: number;
    /** Where in the path the text ends: `path.slice(start, end)`. */
    readonly end: number;
    /** The rest of the path after it, which the rest of the glob is to take. */
    readonly after: string;
}

/** Whether a slot may take what `candidate` says. */
export type Accepts = (candidate: Candidate) => boolean;

/** What one wildcard of a glob took of a path. */
export class Capture {
    /** The wildcard that took it. */
    readonly wildcard: Wildcard;
    /** The name of the slot that took it, or `undefined` where another wildcard did. */
    readonly name: string | undefined;
    /** What it took, which may be nothing. */
    readonly text: string;
    /** Where in the path what it took starts, in UTF-16 code units, as `slice` counts them. */
    readonly start: number;

    /** @internal */
    constructor(wildcard: Wildcard, name: string | undefined, text: string, start: number) {
        this.wildcard = wildcard;
        this.name = name;
        this.text = text;
        this.start = start;
    }

    /** Where in the path what it took ends, in UTF-16 code units: `path.slice(start, end)`. */
    get end(): number {
        return this.start + this.text.length;
    }
}

/**
 * What each wildcard of a glob took of a path it matches, in the order the glob writes them:
 * {@link Glob.captures}. A glob and a path name files, never a secret, so it shows what it holds.
 */
export class Captures {
    readonly #taken: readonly Capture[];

    /** @internal */
    constructor(taken: readonly Capture[]) {
        this.#taken = taken;
    }

    /** How many wildcards the glob has. */
    get length(): number {
        return this.#taken.length;
    }

    /** What the wildcard at `at` took, the first at `0`. */
    get(at: number): Capture | undefined {
        return this.#taken[at];
    }

    /** What each wildcard took, the first first. */
    [Symbol.iterator](): Iterator<Capture> {
        return this.#taken[Symbol.iterator]();
    }

    /** What the first slot named `name` took. */
    named(name: string): string | undefined {
        // Only a slot has a name.
        return this.#taken.find((capture) => capture.name === name)?.text;
    }
}

/** A wildcard, with the place it starts at and the place past it: a `**` before more spans its leap, its run and its `/`. */
interface Span {
    readonly wildcard: Wildcard;
    readonly name: string | undefined;
    readonly first: number;
    readonly past: number;
}

/** The wildcard each token but a character is. */
const WILDCARDS: Readonly<Record<Exclude<Token['kind'], 'char'>, Wildcard>> = {
    one: 'one',
    star: 'star',
    class: 'class',
    rest: 'deep',
    skip: 'deep',
    slot: 'slot',
    word: 'slot',
};

/** Each wildcard of `tokens`, in order. */
function spans(tokens: readonly Token[]): Span[] {
    const found: Span[] = [];
    let at = 0;
    for (let token = tokens[at]; token !== undefined; token = tokens[at]) {
        if (token.kind === 'char') {
            at += 1;
            continue;
        }
        const past = token.kind === 'skip' ? token.past : at + 1;
        const name = token.kind === 'slot' || token.kind === 'word' ? token.name : undefined;
        found.push({ wildcard: WILDCARDS[token.kind], name, first: at, past });
        at = past;
    }
    return found;
}

/**
 * Where the path stood when it came to a place, and where it stood at each place it came to before:
 * the latest first, `undefined` before the first.
 */
interface Trail {
    readonly at: number;
    readonly place: number;
    readonly before: Trail | undefined;
}

/** The trail of a walk before it comes to any place: it stands at the path's start, and the glob's. */
const START: Trail = { at: 0, place: 0, before: undefined };

/** A place reached, with its trail. */
type Reached = readonly [number, Trail];

/**
 * One step of the closure of a place: a place reached, which is followed past whatever it may take
 * nothing of, whether the path comes to it here; or a place kept as it is, where a run stays to
 * take the next character.
 */
type Next =
    | {
          readonly keep: false;
          readonly place: number;
          readonly trail: Trail;
          readonly arrives: boolean;
      }
    | { readonly keep: true; readonly place: number; readonly trail: Trail };

/**
 * @internal Whether the whole of `path` matches `read`, every slot's text accepted, and how many
 * steps the walk took: each character it read, and each place it reached, as many times as it was.
 */
export function walked(read: Read, path: string): readonly [boolean, number] {
    const walk = new Walk(read, path, () => true);
    return [walk.walk() !== undefined, walk.steps];
}

/** @internal What each wildcard of `read` took of `path`, where the whole of it matches. */
export function captured(read: Read, path: string, accepts: Accepts): Captures | undefined {
    const end = new Walk(read, path, accepts).walk();
    if (end === undefined) {
        return undefined;
    }
    // The trail holds where the path stood at each place it came to, which it comes to once each.
    const where = new Numbers(read.tokens.length + 1);
    for (let on = end[1]; on.before !== undefined; on = on.before) {
        where.set(on.place, on.at);
    }
    const at = (place: number) => where.at(place);
    return new Captures(
        spans(read.tokens).map(
            ({ wildcard, name, first, past }) =>
                new Capture(wildcard, name, path.slice(at(first), at(past)), at(first)),
        ),
    );
}

/** The walk of a path through a glob. */
class Walk {
    readonly #read: Read;
    readonly #path: string;
    readonly #accepts: Accepts;
    /**
     * The step at which each place was last reached, so that a place is reached once in a step, by
     * the trail that reached it first.
     */
    readonly #seen: Float64Array;
    /**
     * Each slot reached in this step, with each place it started at: a slot is reached once in a
     * step for each place it started at.
     */
    readonly #slots = new Map<number, Set<number>>();
    /** The bytes of UTF-8 of the path before each place a character of it starts at. */
    readonly #bytes: Numbers;
    /** The step, which counts from one, so that no place was seen in it before it starts. */
    #step = 1;
    /** How many characters the walk read and places it reached, each as many times as it was. */
    steps = 0;

    constructor(read: Read, path: string, accepts: Accepts) {
        this.#read = read;
        this.#path = path;
        this.#accepts = accepts;
        this.#bytes = new Numbers(path.length + 1);
        this.#seen = new Float64Array(read.tokens.length + 1);
    }

    /** The end of the glob with the trail of the match, where the whole path matches. */
    walk(): Reached | undefined {
        let reached: Reached[] = [];
        this.#reach(reached, 0, START, 0, true);
        let at = 0;
        for (const character of this.#path) {
            const after = at + character.length;
            this.#bytes.set(after, this.#bytes.at(at) + widthOf(point(character)));
            this.#step += 1;
            this.steps += 1;
            this.#slots.clear();
            const next: Reached[] = [];
            for (const [place, trail] of reached) {
                const to = this.#taken(place, trail, character, after);
                if (to !== undefined) {
                    // A run that takes the character stays where it is; the path comes to any
                    // other place.
                    this.#reach(next, to, trail, after, to !== place);
                }
            }
            // A path that leaves the glob reaches nothing more, and the rest of it is not read.
            if (next.length === 0) {
                return undefined;
            }
            reached = next;
            at = after;
        }
        return reached.find(([place]) => place === this.#read.tokens.length);
    }

    /**
     * Where a path at `place`, by `trail`, goes once it takes `character`, which ends at `after`:
     * the place itself for a run, which stays to take more; `undefined` where the token there does
     * not take it.
     */
    #taken(place: number, trail: Trail, character: string, after: number): number | undefined {
        const { tokens, segments, slot } = this.#read;
        const within = !segments || character !== SLASH;
        const token = tokens[place];
        switch (token?.kind) {
            case 'char':
                return token.character === character ? place + 1 : undefined;
            case 'one':
                return within ? place + 1 : undefined;
            case 'class':
                return token.class.takes(character, segments) ? place + 1 : undefined;
            case 'star':
                return within ? place : undefined;
            case 'rest':
                return place;
            case 'slot': {
                const long = this.#bytes.at(after) - this.#bytes.at(trail.at);
                return within && long <= slot ? place : undefined;
            }
            case 'word':
                return inWord(character, segments) ? place : undefined;
            default:
                return undefined;
        }
    }

    /**
     * Adds to `reached` every place the path reaches from `place` at `at` without taking a
     * character, each with its trail, in the order of how little each wildcard before it took.
     * `arrives` is whether the path comes to `place` here, rather than staying in a run there.
     */
    #reach(reached: Reached[], place: number, trail: Trail, at: number, arrives: boolean): void {
        const ahead: Next[] = [{ keep: false, place, trail, arrives }];
        for (let next = ahead.pop(); next !== undefined; next = ahead.pop()) {
            this.steps += 1;
            if (next.keep) {
                reached.push([next.place, next.trail]);
            } else {
                this.#follow(next, at, ahead, reached);
            }
        }
    }

    /**
     * Follows the place `next` names at `at` past what its token may take nothing of: adds to
     * `ahead` each place the path comes to from it without taking a character, each pushed after
     * what it gives way to, so that the less a wildcard takes, the sooner its places are reached;
     * and to `reached` the place itself where it waits for a character. A place met before in this
     * step is not followed again.
     */
    #follow(
        next: Next & { readonly keep: false },
        at: number,
        ahead: Next[],
        reached: Reached[],
    ): void {
        const here = next.place;
        const token = this.#read.tokens[here];
        // Where a slot here started: where the path comes to it, or where its trail says it came.
        const started = next.arrives ? at : next.trail.at;
        if (!this.#first(here, token, started, next.arrives)) {
            return;
        }
        const kept = next.arrives ? { at, place: here, before: next.trail } : next.trail;
        // The path comes to `place` from here without taking a character.
        const onward = (place: number): Next => ({
            keep: false,
            place,
            trail: kept,
            arrives: true,
        });
        switch (token?.kind) {
            case 'star':
            case 'rest':
                ahead.push({ keep: true, place: here, trail: kept }, onward(here + 1));
                break;
            case 'skip':
                ahead.push(onward(here + 1), onward(token.past));
                break;
            case 'slot': {
                ahead.push({ keep: true, place: here, trail: kept });
                const candidate: Candidate = {
                    name: token.name,
                    text: this.#path.slice(started, at),
                    start: started,
                    end: at,
                    after: this.#path.slice(at),
                };
                if (this.#accepts(candidate)) {
                    ahead.push(onward(here + 1));
                }
                break;
            }
            case 'word': {
                // A word takes a character at least, and then every one it can: the character
                // after it alone says whether it ends here. Each that ends a word is one code
                // unit, so the one at `at` says.
                const following = this.#path[at];
                const more = following !== undefined && inWord(following, this.#read.segments);
                if (next.arrives || more) {
                    reached.push([here, kept]);
                } else {
                    ahead.push(onward(here + 1));
                }
                break;
            }
            default:
                reached.push([here, kept]);
        }
    }

    /**
     * Whether `place`, holding `token`, is reached for the first time in this step: for a slot,
     * from `started`, and for a word, as the path `arrives` at it or has taken a character of it.
     */
    #first(place: number, token: Token | undefined, started: number, arrives: boolean): boolean {
        if (token?.kind === 'slot' || token?.kind === 'word') {
            const key = token.kind === 'word' ? Number(arrives) : started;
            const starts = this.#slots.get(place) ?? new Set<number>();
            this.#slots.set(place, starts);
            const fresh = !starts.has(key);
            starts.add(key);
            return fresh;
        }
        const fresh = this.#seen[place] !== this.#step;
        this.#seen[place] = this.#step;
        return fresh;
    }
}
