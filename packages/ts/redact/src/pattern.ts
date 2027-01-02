// Patterns that are searched for in time that grows with the text and no faster.
//
// A `RegExp` goes back and tries again, and a line that is written for it makes it do so for
// minutes. A log line is written by whoever sends the request. So a pattern is made into steps,
// and every way it can still match is followed at once, one byte at a time. One search reads no
// byte twice.

import { type Like, members } from './bytes.ts';
import { type Matches, type Reads, type Step, read } from './syntax.ts';

/** Where a pattern was found, and its first group, where that took part. */
export interface Found {
    readonly start: number;
    readonly end: number;
    readonly group?: readonly [number, number] | undefined;
}

/** What a match takes: its first group, where that took part, and the whole match where none did. */
export function taken(found: Found): readonly [number, number] {
    return found.group ?? [found.start, found.end];
}

/** Where a way began, and where its first group opened and what it took. */
interface Place {
    readonly start: number;
    readonly opened: number;
    readonly group: readonly [number, number] | undefined;
}

/** One way in which a pattern can still match: the step that reads its next byte, or its match. */
interface Way extends Place {
    readonly step: Reads | Matches;
}

export class Pattern {
    readonly first: Step;
    /** The bytes a match can begin with. Any, where it can begin with none. */
    readonly #begins: Like;
    /** Whether a match can begin at the start of a text and nowhere after it, as `^` says. */
    readonly #isAnchored: boolean;
    /** A number for each place of each search, by which a step is followed once at each. */
    #places = 0;

    /** @throws {SyntaxError} where `source` cannot be read. */
    constructor(source: string) {
        this.first = read(source);
        const ways: Way[] = [];
        this.#begin(ways, 0, 0);
        const after: Way[] = [];
        // At the end of a text, where all but `^` can begin.
        this.#begin(after, 1, 1);
        this.#isAnchored = after.length === 0;
        this.#places = 2;
        this.#begins = members((byte) =>
            ways.some(({ step }) => step.is === 'match' || step.like(byte)),
        );
    }

    test(text: Uint8Array): boolean {
        return this.search(text) !== undefined;
    }

    /** Where the match that starts at the start of `text` ends, or `0` where none starts there. */
    reach(text: Uint8Array): number {
        const found = this.search(text);
        return found?.start === 0 ? found.end : 0;
    }

    /** The first match that starts at `from` or after it, as a backtracking search finds it. */
    search(text: Uint8Array, from = 0): Found | undefined {
        let ways: Way[] = [];
        let found: Found | undefined;
        let at = from;
        // A text is not looked along for a match that can begin at its start alone: a caller asks it
        // of the rest of a line, for each key in it.
        const last = this.#isAnchored ? 0 : text.length;
        while (ways.length > 0 || (!found && at <= last)) {
            if (!found) {
                at = this.#start(ways, text, at, last);
            }
            [ways, found] = this.#read(ways, text, at, found);
            at++;
        }
        this.#places += text.length + 2;
        return found;
    }

    /**
     * Where a match may begin from `at` on and at `last` at the latest, with the ways that begin there
     * added to `ways`.
     */
    #start(ways: Way[], text: Uint8Array, at: number, last: number): number {
        let start = at;
        while (ways.length === 0 && start < last && !this.#begins(text[start])) {
            start++;
        }
        this.#begin(ways, start, text.length);
        return start;
    }

    /** The ways that go on past the byte at `at`, and the match one of them ends there, or `found`. */
    #read(
        ways: readonly Way[],
        text: Uint8Array,
        at: number,
        found: Found | undefined,
    ): [Way[], Found | undefined] {
        const next: Way[] = [];
        for (const way of ways) {
            if (way.step.is === 'match') {
                // The ways after this one are those a backtracking search would not try.
                return [next, { start: way.start, end: at, group: way.group }];
            }
            if (way.step.like(text[at])) {
                this.#follow(next, way.step.next, way, at + 1, text.length);
            }
        }
        return [next, found];
    }

    #begin(ways: Way[], at: number, end: number): void {
        this.#follow(ways, [this.first], { start: at, opened: at, group: undefined }, at, end);
    }

    /** Adds to `ways` each of `steps` that reads a byte, and those that follow the others. */
    #follow(ways: Way[], steps: readonly Step[], way: Place, at: number, end: number): void {
        for (const step of steps) {
            if (step.followed === this.#places + at) {
                continue;
            }
            step.followed = this.#places + at;
            const { start, opened, group } = way;
            switch (step.is) {
                case 'byte':
                case 'match':
                    ways.push({ step, start, opened, group });
                    break;
                case 'start':
                case 'end':
                    if (at === (step.is === 'start' ? 0 : end)) {
                        this.#follow(ways, step.next, way, at, end);
                    }
                    break;
                case 'open':
                    this.#follow(ways, step.next, { start, opened: at, group }, at, end);
                    break;
                case 'close':
                    this.#follow(ways, step.next, { start, opened, group: [opened, at] }, at, end);
                    break;
                case 'either':
                    this.#follow(ways, step.next, way, at, end);
                    break;
            }
        }
    }
}
