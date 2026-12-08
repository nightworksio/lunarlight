/**
 * The ids a recording renumbers.
 *
 * A service numbers what it makes, so a recording made again has other ids everywhere. Here each
 * run of as many digits as an id has becomes the next of a count, and the same id is the same
 * number throughout the cassette, in a URL, a header or a body: a request for what an earlier
 * response named still asks for it.
 */
export class Ids {
    /** The fewest digits an id has. */
    readonly shortest: number;
    /** The most digits an id has. */
    readonly longest: number;
    /** The number the first id becomes, which should have as many digits. */
    readonly first: number;

    /** The ids of `shortest` to `longest` digits, counted from `first`. */
    constructor(shortest: number, longest: number, first: number) {
        this.shortest = shortest;
        this.longest = longest;
        this.first = first;
    }
}

/** The ids of one cassette, and the number each was given. */
export class Given {
    readonly #ids: Ids;
    /** The numbers the caller chose, which are no ids of the service. */
    readonly #kept: readonly string[];
    readonly #numbers = new Map<string, number>();

    constructor(ids: Ids, kept: readonly string[]) {
        this.#ids = ids;
        this.#kept = kept;
    }

    /** `text` with each id renumbered. */
    renumbered(text: string): string {
        let written = '';
        let rest = text;
        for (let at = rest.search(/\d/u); at >= 0; at = rest.search(/\d/u)) {
            const before = rest.slice(0, at);
            let from = rest.slice(at);
            // `%20` before an id is a space, and no part of it.
            const space = encoded(before, from);
            from = from.slice(space.length);
            const run = from.slice(0, from.search(/\D|$/u));
            written += before + space + this.#number(run);
            rest = from.slice(run.length);
        }
        return written + rest;
    }

    #number(run: string): string {
        const { shortest, longest, first } = this.#ids;
        if (run.length < shortest || run.length > longest || this.#kept.includes(run)) {
            return run;
        }
        const number = this.#numbers.get(run) ?? first + this.#numbers.size;
        this.#numbers.set(run, number);
        return String(number);
    }
}

/**
 * What of `from`, which starts with a digit and follows `before`, belongs to a byte that is written
 * as `%20` or `%e5`. The part is taken only where it is whole characters of ASCII.
 */
function encoded(before: string, from: string): string {
    let length = 0;
    if (before.endsWith('%')) {
        length = 2;
    } else if (/%[0-9A-Fa-f]$/u.test(before)) {
        length = 1;
    }
    const part = from.slice(0, length);
    return part.length === length && /^[\0-\x7f]*$/u.test(part) ? part : '';
}
