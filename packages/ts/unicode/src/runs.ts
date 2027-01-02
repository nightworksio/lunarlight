// A set of code points as a table writes it, and what each character is where a table holds a
// few kinds of them: runs in order, each `first-last` in hexadecimal or one code point alone, read
// as the Rust crate reads them.

/** A run of code points, its first and its last, and anything a table says beside it. */
type Run = readonly [number, number, ...unknown[]];

/**
 * Where the first run of `runs`, which are in order and do not overlap, that ends at `code` or
 * after it stands: the one that holds `code` where any does. One search answers for a character
 * whatever the length of the table.
 */
export function after(runs: readonly Run[], code: number): number {
    let low = 0;
    let high = runs.length;
    while (low < high) {
        const middle = Math.floor((low + high) / 2);
        if (Number(runs[middle]?.[1]) < code) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return low;
}

/** A code point written in hexadecimal, or nothing where `word` is none. */
export function pointOf(word: string): number | undefined {
    return /^[0-9a-f]+$/iu.test(word) ? Number.parseInt(word, 16) : undefined;
}

/** The run `word` writes, `first-last` or one code point alone, or nothing where it is none. */
export function runOf(word: string): readonly [number, number] | undefined {
    const ends = word.split('-');
    const from = pointOf(String(ends[0]));
    const to = pointOf(String(ends.at(-1)));
    return ends.length <= 2 && from !== undefined && to !== undefined ? [from, to] : undefined;
}

/**
 * The words of each line of `written` that `name` opens, after the name. A table's first line
 * names the table and its version, in a word no line of it is named.
 */
export function wordsOf(written: string, name: string): string[] {
    const opened = `${name} `;
    return written
        .split('\n')
        .filter((line) => line.startsWith(opened))
        .flatMap((line) => line.slice(opened.length).split(' '));
}

/** A set of code points, as runs in order that do not overlap. */
export class Runs {
    readonly #runs: readonly (readonly [number, number])[];

    private constructor(runs: readonly (readonly [number, number])[]) {
        this.#runs = runs;
    }

    /**
     * The runs of `words`, each `first-last` or one code point alone. The tables are the crate's
     * own, and a word that is no run is left out, which the tests of the tables would show.
     */
    static read(words: readonly string[]): Runs {
        // Each run is kept whole: `flatMap` flattens what a word answers by one level, so a run
        // is handed to it inside a list of its own, and a word that is none as the empty list.
        return new Runs(
            words.flatMap((word) => {
                const run = runOf(word);
                return run === undefined ? [] : [run];
            }),
        );
    }

    /** The runs of the line of `written`, a table, that `name` opens. */
    static line(written: string, name: string): Runs {
        return Runs.read(wordsOf(written, name));
    }

    /** The set that holds nothing. */
    static none(): Runs {
        return new Runs([]);
    }

    /** The runs it holds, for its tests. */
    runs(): readonly (readonly [number, number])[] {
        return this.#runs;
    }

    /** Whether it holds the code point `code`. */
    has(code: number): boolean {
        return Number(this.#runs[after(this.#runs, code)]?.[0]) <= code;
    }
}

/**
 * What each character is, where every character is one of a few kinds: the sets a table holds a
 * line for each of, each with the kind of its line.
 */
export class Kinds<T> {
    readonly #runs: readonly (readonly [number, number, T])[];

    private constructor(runs: readonly (readonly [number, number, T])[]) {
        this.#runs = runs;
    }

    /**
     * The runs of each line of `written` that a name of `lines` opens, each as the kind beside the
     * name. No two lines of a table hold one character, which the tests of the tables show.
     */
    static lines<T>(written: string, lines: readonly (readonly [string, T])[]): Kinds<T> {
        const runs = lines.flatMap(([name, kind]) =>
            Runs.line(written, name)
                .runs()
                .map(([first, last]): readonly [number, number, T] => [first, last, kind]),
        );
        return new Kinds(runs.toSorted(([one], [other]) => one - other));
    }

    /** The kind of `code`, or nothing where no line holds it. */
    of(code: number): T | undefined {
        const run = this.#runs[after(this.#runs, code)];
        return run !== undefined && run[0] <= code ? run[2] : undefined;
    }
}
