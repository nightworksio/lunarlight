// What IDNA2008 asks of each character a U-label may hold, read once from the file the Rust crate
// reads, as it reads it.

import { IDNA } from './data.ts';

/** A set of code points, as runs in order that do not overlap. */
export class Runs {
    readonly #runs: readonly (readonly [number, number])[];

    private constructor(runs: readonly (readonly [number, number])[]) {
        this.#runs = runs;
    }

    /**
     * The runs of `words`, each `first-last` or one code point alone. The file is the crate's own,
     * and a word that is no run is left out, which the tests of the tables would show.
     */
    static read(words: readonly string[]): Runs {
        const runs: [number, number][] = [];
        for (const word of words) {
            const dash = word.indexOf('-');
            const from = point(dash < 0 ? word : word.slice(0, dash));
            const to = point(dash < 0 ? word : word.slice(dash + 1));
            if (from !== undefined && to !== undefined) {
                runs.push([from, to]);
            }
        }
        return new Runs(runs);
    }

    /** The runs it holds, for its tests. */
    runs(): readonly (readonly [number, number])[] {
        return this.#runs;
    }

    /** Whether it holds the code point `code`. */
    has(code: number): boolean {
        let low = 0;
        let high = this.#runs.length;
        while (low < high) {
            const middle = (low + high) >>> 1;
            if (Number(this.#runs[middle]?.[1]) < code) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        return Number(this.#runs[low]?.[0]) <= code;
    }
}

/** A code point written in hexadecimal. */
function point(word: string): number | undefined {
    return /^[0-9a-f]+$/iu.test(word) ? Number.parseInt(word, 16) : undefined;
}

/** The classes of RFC 5893's Bidi rule, by their names in the file. */
export type Bidi = 'L' | 'R' | 'AL' | 'AN' | 'EN' | 'ES' | 'CS' | 'ET' | 'ON' | 'BN' | 'NSM';

/** Every class but `L`, which is every other character's. */
const BIDI: readonly Bidi[] = ['R', 'AL', 'AN', 'EN', 'ES', 'CS', 'ET', 'ON', 'BN', 'NSM'];

/** The joining types the rule of ZERO WIDTH NON-JOINER reads; every other character's is `U`. */
export type Joining = 'D' | 'L' | 'R' | 'T' | 'U';

const JOINING: readonly Joining[] = ['D', 'L', 'R', 'T'];

/** What the file says. */
export class Tables {
    /** The characters RFC 5892 derives as PVALID. */
    pvalid: Runs = Runs.read([]);
    /** The combining marks a U-label may hold, which none begins with. */
    marks: Runs = Runs.read([]);
    readonly bidis: [Bidi, Runs][] = [];
    readonly joinings: [Joining, Runs][] = [];
    readonly scripts: [string, Runs][] = [];
    readonly classes: [number, Runs][] = [];
    /** Each canonical composition, by its two characters' code points. */
    readonly #composed = new Map<string, number>();
    /** The two code points each composite is written as. */
    readonly #decomposed = new Map<number, readonly [number, number]>();

    static #read: Tables | undefined;

    /** The tables, read the first time they are asked for. */
    static get(): Tables {
        Tables.#read ??= Tables.read(IDNA);
        return Tables.#read;
    }

    /** The tables `written` holds. */
    static read(written: string): Tables {
        const tables = new Tables();
        for (const line of written.split('\n')) {
            const [name = '', ...words] = line.split(' ');
            const [first = '', ...rest] = words;
            if (name === 'pvalid') {
                tables.pvalid = Runs.read(words);
            } else if (name === 'mark') {
                tables.marks = Runs.read(words);
            } else if (name === 'bidi') {
                const class_ = BIDI.find((each) => each === first);
                if (class_ !== undefined) {
                    tables.bidis.push([class_, Runs.read(rest)]);
                }
            } else if (name === 'joining') {
                const kind = JOINING.find((each) => each === first);
                if (kind !== undefined) {
                    tables.joinings.push([kind, Runs.read(rest)]);
                }
            } else if (name === 'script') {
                tables.scripts.push([first, Runs.read(rest)]);
            } else if (name === 'ccc') {
                if (/^[0-9]+$/u.test(first)) {
                    tables.classes.push([Number(first), Runs.read(rest)]);
                }
            } else if (name === 'compose') {
                for (const word of words) {
                    const read = /^([0-9a-f]+)\+([0-9a-f]+)=([0-9a-f]+)$/iu.exec(word);
                    if (read !== null) {
                        const [one, two, composite] = read
                            .slice(1)
                            .map((each) => Number.parseInt(each, 16)) as [number, number, number];
                        tables.#composed.set(`${one} ${two}`, composite);
                        tables.#decomposed.set(composite, [one, two]);
                    }
                }
            }
        }
        return tables;
    }

    /** The Bidi class of `code`. */
    bidi(code: number): Bidi {
        return this.bidis.find(([, runs]) => runs.has(code))?.[0] ?? 'L';
    }

    /** The joining type of `code`. */
    joining(code: number): Joining {
        return this.joinings.find(([, runs]) => runs.has(code))?.[0] ?? 'U';
    }

    /** Whether `code` is of the script `name`. */
    script(code: number, name: string): boolean {
        return this.scripts.some(([script, runs]) => script === name && runs.has(code));
    }

    /** The composite `first` and `second` are put together as, where they are. */
    composite(first: number, second: number): number | undefined {
        return this.#composed.get(`${first} ${second}`);
    }

    /** The two code points the composite `code` is written as, where it is one. */
    parts(code: number): readonly [number, number] | undefined {
        return this.#decomposed.get(code);
    }

    /** How many compositions it holds, for its tests. */
    compositions(): number {
        return this.#composed.size;
    }

    /** The canonical combining class of `code`. */
    class(code: number): number {
        return this.classes.find(([, runs]) => runs.has(code))?.[0] ?? 0;
    }
}
