// What IDNA2008 and UTS #46 ask of each character a label may hold, read once from the files the
// Rust crate reads, as it reads them.

import { IDNA, UTS46 } from './data.ts';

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
            const ends = word.split('-');
            const from = point(String(ends[0]));
            const to = point(String(ends.at(-1)));
            if (ends.length <= 2 && from !== undefined && to !== undefined) {
                runs.push([from, to]);
            }
        }
        return new Runs(runs);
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
        let low = 0;
        let high = this.#runs.length;
        while (low < high) {
            const middle = Math.floor((low + high) / 2);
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

/**
 * The classes of RFC 5893's Bidi rule, by their names in the file, and `other` for every class the
 * file names that the rule takes in no label.
 */
export type Bidi =
    'L' | 'R' | 'AL' | 'AN' | 'EN' | 'ES' | 'CS' | 'ET' | 'ON' | 'BN' | 'NSM' | 'other';

/** Every class the rule names but `L`, which is that of every character the file leaves out. */
const BIDI: readonly Bidi[] = ['R', 'AL', 'AN', 'EN', 'ES', 'CS', 'ET', 'ON', 'BN', 'NSM'];

/** The joining types the rule of ZERO WIDTH NON-JOINER reads; every other character's is `U`. */
export type Joining = 'D' | 'L' | 'R' | 'T' | 'U';

const JOINING: readonly Joining[] = ['D', 'L', 'R', 'T'];

/** The tables once they are read, which `Tables.get` reads the first time it is asked. */
const READ: { tables?: Tables } = {};

/** What the files say. */
export class Tables {
    /** The characters RFC 5892 derives as PVALID. */
    pvalid: Runs = Runs.none();
    /** The characters UTS #46's mapping keeps. */
    valid: Runs = Runs.none();
    /** The characters IDNA2003 and IDNA2008 read apart, which nontransitional processing keeps. */
    deviations: Runs = Runs.none();
    /** The combining marks a U-label may hold, which none begins with. */
    marks: Runs = Runs.none();
    readonly bidis: [Bidi, Runs][] = [];
    readonly joinings: [Joining, Runs][] = [];
    readonly scripts: [string, Runs][] = [];
    readonly classes: [number, Runs][] = [];
    /** Each canonical composition, by its two characters' code points. */
    readonly #composed = new Map<string, number>();
    /** The two code points each composite is written as. */
    readonly #decomposed = new Map<number, readonly [number, number]>();

    /** The tables, read the first time they are asked for. */
    static get(): Tables {
        READ.tables ??= Tables.read(IDNA + UTS46);
        return READ.tables;
    }

    /** The tables `written` holds. */
    static read(written: string): Tables {
        const tables = new Tables();
        for (const line of written.split('\n')) {
            const [name, ...words] = line.split(' ');
            tables.#line(String(name), words);
        }
        return tables;
    }

    /** What the line named `name` says, its words after its name. */
    #line(name: string, words: readonly string[]): void {
        const [first = '', ...rest] = words;
        switch (name) {
            case 'pvalid':
                this.pvalid = Runs.read(words);
                break;
            case 'mark':
                this.marks = Runs.read(words);
                break;
            case 'valid':
                this.valid = Runs.read(words);
                break;
            case 'deviation':
                // Each is written `first[-last]=target`, and the target is the mapping's.
                this.deviations = Runs.read(words.map((word) => String(word.split('=')[0])));
                break;
            case 'bidi':
                this.bidis.push([BIDI.find((each) => each === first) ?? 'other', Runs.read(rest)]);
                break;
            case 'joining': {
                const kind = JOINING.find((each) => each === first);
                if (kind !== undefined) {
                    this.joinings.push([kind, Runs.read(rest)]);
                }
                break;
            }
            case 'script':
                this.scripts.push([first, Runs.read(rest)]);
                break;
            case 'ccc':
                if (/^\d+$/u.test(first)) {
                    this.classes.push([Number(first), Runs.read(rest)]);
                }
                break;
            case 'compose':
                this.#compose(words);
                break;
            default:
            // A line this reader has no use for.
        }
    }

    /** Each composition the words of a `compose` line write: `first+second=composite`. */
    #compose(words: readonly string[]): void {
        for (const word of words) {
            const read = /^([0-9a-f]+)\+([0-9a-f]+)=([0-9a-f]+)$/iu.exec(word);
            if (read !== null) {
                const [one, two, composite] = read
                    .slice(1)
                    .map((each) => Number.parseInt(each, 16)) as [number, number, number];
                this.#composed.set(`${one} ${two}`, composite);
                this.#decomposed.set(composite, [one, two]);
            }
        }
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
