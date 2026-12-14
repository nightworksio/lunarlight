// What each wildcard of a glob took of a path it matches.
//
// The path is walked once, as matching walks it, keeping every place in the glob the path so far
// can have reached, and each place carries the trail that led there: where the path stood each
// time it reached a place at which a wildcard starts or ends. Of two trails that reach one place,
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

import { widthOf } from '@nightworksio/lunarlight-bytes';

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
        return this.#taken.find((capture) => capture.wildcard === 'slot' && capture.name === name)
            ?.text;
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
 * Where the path stood when it reached a place at which a wildcard starts or ends, and where it
 * stood at each such place before: the latest first, `undefined` before the first.
 */
interface Trail {
    readonly at: number;
    readonly before: Trail | undefined;
}

/** Where the path stood at the place its trail reached last, or at its start. */
function last(trail: Trail | undefined): number {
    return trail?.at ?? 0;
}

/** Where the path stood at each place its trail reached, the first first. */
function positions(trail: Trail | undefined): number[] {
    const found: number[] = [];
    for (let on = trail; on !== undefined; on = on.before) {
        found.push(on.at);
    }
    return found.reverse();
}

/** A place reached, with its trail. */
type Reached = readonly [number, Trail | undefined];

/**
 * One step of the closure of a place: a place reached, which is followed past whatever it may take
 * nothing of, whether the path comes to it here; or a place kept as it is, where a run stays to
 * take the next character.
 */
type Next =
    | {
          readonly keep: false;
          readonly place: number;
          readonly trail: Trail | undefined;
          readonly arrives: boolean;
      }
    | { readonly keep: true; readonly place: number; readonly trail: Trail | undefined };

/** Whether a wildcard of `found` starts or ends at each place of `read`. */
function marks(read: Read, found: readonly Span[]): Uint8Array {
    const marked = new Uint8Array(read.tokens.length + 1);
    for (const { first, past } of found) {
        marked[first] = 1;
        marked[past] = 1;
    }
    return marked;
}

/**
 * @internal How many places the walk of `path` through `read` reached, each as many times as it
 * was, every slot's text accepted.
 */
export function stepsOf(read: Read, path: string): number {
    const walk = new Walk(read, path, () => true, marks(read, spans(read.tokens)));
    walk.walk();
    return walk.steps;
}

/** @internal What each wildcard of `read` took of `path`, where the whole of it matches. */
export function captured(read: Read, path: string, accepts: Accepts): Captures | undefined {
    const found = spans(read.tokens);
    const marked = marks(read, found);
    const end = new Walk(read, path, accepts, marked).walk();
    if (end === undefined) {
        return undefined;
    }
    // The trail holds where the path stood at each place marked, in order: the place's count among
    // the marked ones is where in the trail it is.
    const counted = new Map<number, number>();
    for (const [place, mark] of marked.entries()) {
        if (mark === 1) {
            counted.set(place, counted.size);
        }
    }
    const reached = positions(end[1]);
    const at = (place: number) => reached[counted.get(place) ?? 0] ?? 0;
    return new Captures(
        found.map(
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
    /** Whether a wildcard starts or ends at each place. */
    readonly #marked: Uint8Array;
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
    readonly #bytes: number[] = [0];
    /** The step, which counts from one, so that no place was seen in it before it starts. */
    #step = 1;
    /** How many places the walk reached, each as many times as it was. */
    steps = 0;

    constructor(read: Read, path: string, accepts: Accepts, marked: Uint8Array) {
        this.#read = read;
        this.#path = path;
        this.#accepts = accepts;
        this.#marked = marked;
        this.#seen = new Float64Array(read.tokens.length + 1);
    }

    /** The end of the glob with the trail of the match, where the whole path matches. */
    walk(): Reached | undefined {
        let reached: Reached[] = [];
        this.#reach(reached, 0, undefined, 0, true);
        let at = 0;
        for (const character of this.#path) {
            const after = at + character.length;
            this.#bytes[after] = (this.#bytes[at] ?? 0) + widthOf(point(character));
            this.#step += 1;
            this.#slots.clear();
            const next: Reached[] = [];
            for (const [place, trail] of reached) {
                const to = this.#taken(place, trail, character, after);
                if (to !== undefined) {
                    this.#reach(next, to[0], trail, after, to[1]);
                }
            }
            if (next.length === 0) {
                return undefined;
            }
            reached = next;
            at = after;
        }
        return reached.find(([place]) => place === this.#read.tokens.length);
    }

    /**
     * Where a path at `place`, by `trail`, goes once it takes `character`, which ends at `after`,
     * and whether it reaches that place or stays in a run; `undefined` where the token there does
     * not take it.
     */
    #taken(
        place: number,
        trail: Trail | undefined,
        character: string,
        after: number,
    ): readonly [number, boolean] | undefined {
        const { tokens, segments, slot } = this.#read;
        const within = !segments || character !== SLASH;
        const token = tokens[place];
        switch (token?.kind) {
            case 'char':
                return token.character === character ? [place + 1, true] : undefined;
            case 'one':
                return within ? [place + 1, true] : undefined;
            case 'class':
                return token.class.takes(character, segments) ? [place + 1, true] : undefined;
            case 'star':
                return within ? [place, false] : undefined;
            case 'rest':
                return [place, false];
            case 'slot': {
                const long = (this.#bytes[after] ?? 0) - (this.#bytes[last(trail)] ?? 0);
                return within && long <= slot ? [place, false] : undefined;
            }
            case 'word':
                return inWord(character, segments) ? [place, false] : undefined;
            default:
                return undefined;
        }
    }

    /**
     * Adds to `reached` every place the path reaches from `place` at `at` without taking a
     * character, each with its trail, in the order of how little each wildcard before it took.
     * `arrives` is whether the path comes to `place` here, rather than staying in a run there.
     */
    #reach(
        reached: Reached[],
        place: number,
        trail: Trail | undefined,
        at: number,
        arrives: boolean,
    ): void {
        const ahead: Next[] = [{ keep: false, place, trail, arrives }];
        for (let next = ahead.pop(); next !== undefined; next = ahead.pop()) {
            this.steps += 1;
            if (next.keep) {
                reached.push([next.place, next.trail]);
                continue;
            }
            const here = next.place;
            const token = this.#read.tokens[here];
            // Where a slot here started: where the path comes to it, or where its trail says it came.
            const started = next.arrives ? at : last(next.trail);
            if (!this.#first(here, token, started, next.arrives)) {
                continue;
            }
            const kept =
                next.arrives && this.#marked[here] === 1 ? { at, before: next.trail } : next.trail;
            // Each is pushed after what it gives way to, so that the less a wildcard takes, the
            // sooner its places are reached.
            switch (token?.kind) {
                case 'star':
                case 'rest':
                    ahead.push({ keep: true, place: here, trail: kept });
                    ahead.push({ keep: false, place: here + 1, trail: kept, arrives: true });
                    break;
                case 'skip':
                    ahead.push({ keep: false, place: here + 1, trail: kept, arrives: true });
                    ahead.push({ keep: false, place: token.past, trail: kept, arrives: true });
                    break;
                case 'slot':
                    ahead.push({ keep: true, place: here, trail: kept });
                    const candidate: Candidate = {
                        name: token.name,
                        text: this.#path.slice(started, at),
                        start: started,
                        end: at,
                        after: this.#path.slice(at),
                    };
                    if (this.#accepts(candidate)) {
                        ahead.push({ keep: false, place: here + 1, trail: kept, arrives: true });
                    }
                    break;
                case 'word': {
                    // A word takes a character at least, and then every one it can: the character
                    // after it alone says whether it ends here. Each that ends a word is one code
                    // unit, so the one at `at` says.
                    const following = this.#path[at];
                    const more = following !== undefined && inWord(following, this.#read.segments);
                    if (next.arrives || more) {
                        reached.push([here, kept]);
                    } else {
                        ahead.push({ keep: false, place: here + 1, trail: kept, arrives: true });
                    }
                    break;
                }
                default:
                    reached.push([here, kept]);
            }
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
