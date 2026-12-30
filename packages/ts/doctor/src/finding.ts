import { REDACTED, SecretText, type SecretTextLike } from '@nightworksio/lunarlight-secret';

/**
 * How a check came out, in the four words every renderer and every language spells the same way: a
 * reader decides one of four things, nothing to do, something worth doing, something that must be
 * done, or nothing is known.
 */
export type Status = 'ok' | 'warn' | 'fail' | 'skip';

/** Every status, in the order a summary counts them. */
export const STATUSES: readonly Status[] = Object.freeze(['fail', 'warn', 'ok', 'skip']);

/**
 * The worse of two statuses, which is how a report's own status is made from its checks'. A
 * skipped check ranks below one that holds: it found nothing wrong, and it also found nothing.
 */
export function worst(one: Status, other: Status): Status {
    return WORSE[one].includes(other) ? other : one;
}

/** The statuses worse than each, so two of them are told apart by asking, with no rank to tie. */
const WORSE: Readonly<Record<Status, readonly Status[]>> = {
    fail: [],
    warn: ['fail'],
    ok: ['fail', 'warn'],
    skip: ['fail', 'warn', 'ok'],
};

const LARGEST = 0xff_ff_ff_ff;

/** `count` as a line or a column, where zero is none. */
function counted(count: number, what: string): number | undefined {
    if (!Number.isInteger(count) || count < 0 || count > LARGEST) {
        throw new RangeError(`a ${what} is a whole number from 0 to ${LARGEST}`);
    }
    return count === 0 ? undefined : count;
}

/**
 * Where in a file a finding points: the file, and the line and column where the check knows them.
 *
 * The file is written from the root of what the doctor looks at, with `/` between its parts, and
 * never as an absolute path, which names a machine and often a person. Every constructor writes a
 * `\` of the file as `/`. A file that is still not written from the root
 * ({@link Location.isWithinRoot}) is kept as it is in the text and the JSON report, and the
 * renderings for a CI place its finding as one that points at no file. Lines and columns count
 * from one, as an editor shows them; zero is taken to mean that it is not known, and a column is
 * only given with its line.
 */
export class Location {
    readonly file: string;
    readonly line: number | undefined;
    readonly column: number | undefined;

    private constructor(file: string, line: number, column: number) {
        this.file = file.replaceAll('\\', '/');
        this.line = counted(line, 'line');
        const at = counted(column, 'column');
        this.column = this.line === undefined ? undefined : at;
    }

    /** The file as a whole. */
    static inFile(file: string): Location {
        return new Location(file, 0, 0);
    }

    /** The line `line` of the file; with a line of zero, the file as a whole. */
    static atLine(file: string, line: number): Location {
        return new Location(file, line, 0);
    }

    /**
     * The column `column` of the line `line`; with a column of zero the whole line, and with a line
     * of zero the file as a whole, whatever the column.
     *
     * @throws RangeError where either is not a whole number that fits in 32 bits.
     */
    static atColumn(file: string, line: number, column: number): Location {
        return new Location(file, line, column);
    }

    /**
     * Whether the file is written from the root: it starts with no `/` and no drive, such as `C:`,
     * and has no `..` part that climbs out of it. The renderings for a CI place a finding at a
     * file only where it is.
     */
    isWithinRoot(): boolean {
        return (
            !this.file.startsWith('/') &&
            !/^[A-Za-z]:/.test(this.file) &&
            !this.file.split('/').includes('..')
        );
    }

    /** The location as a compiler writes one: `app.toml`, `app.toml:3` or `app.toml:3:7`. */
    toString(): string {
        return [this.file, this.line, this.column].filter((part) => part !== undefined).join(':');
    }

    /** Every key, with `null` for what is not known. */
    toJSON(): { file: string; line: number | null; column: number | null } {
        return { file: this.file, line: this.line ?? null, column: this.column ?? null };
    }
}

/**
 * One thing a check saw that led to its finding: a setting and its value, a version, a path.
 *
 * A doctor prints configuration, which is where credentials live, so the value is a
 * {@link SecretText} that keeps each secret apart from the plain text around it, and nothing here
 * asks it for its values.
 */
export class Evidence {
    /** What was looked at, such as a setting's key. */
    readonly name: string;
    /** What it held, or nothing where no value was ever handed over. */
    readonly value: SecretText | undefined;

    private constructor(name: string, value: SecretText | undefined) {
        this.name = name;
        this.value = value;
    }

    /** Evidence whose value a report prints, less the secrets in it. */
    static shown(name: string, value: SecretTextLike): Evidence {
        return new Evidence(name, SecretText.of(value));
    }

    /** Evidence whose value is what its `toString` writes: a count, a path, a version. */
    static displayed(name: string, value: { toString(): string }): Evidence {
        return Evidence.shown(name, String(value));
    }

    /** Evidence that a value is there, without the value: a credential that is set. */
    static withheld(name: string): Evidence {
        return new Evidence(name, undefined);
    }

    /**
     * Whether the whole value is withheld: none was handed over, or what was is made of secrets
     * and no plain text. The JSON report writes `null` for it.
     */
    get isWithheld(): boolean {
        const value = this.value;
        return (
            value === undefined ||
            (value.holdsSecret() &&
                !value.segments.some((segment) => typeof segment === 'string' && segment !== ''))
        );
    }

    /** What a renderer for people prints as the value. */
    printed(): string {
        return this.value?.redacted() ?? REDACTED;
    }

    /** The name, and the printed value or `null` where the whole of it is withheld. */
    toJSON(): { name: string; value: string | null } {
        return { name: this.name, value: this.isWithheld ? null : this.printed() };
    }
}

/** What a finding may tell beside what was found, each given where it is known. */
type Told = 'means' | 'todo' | 'location' | 'evidence';

/**
 * What one check found: how it came out, what was found, what that means and what to do about it.
 *
 * The three sentences are separate because their readers are: `what` is the fact, `means` the
 * consequence, `todo` the repair. A finding that warns or fails is made with all three, since a
 * problem that does not say what to do is a dead end; a check that already says each finding in
 * one sentence, the fact with its consequence and its repair, makes it with {@link Finding.said}.
 * A finding is never changed: each `with…` gives a new one.
 */
export class Finding {
    readonly status: Status;
    readonly what: string;
    readonly means: string | undefined;
    readonly todo: string | undefined;
    readonly location: Location | undefined;
    readonly evidence: readonly Evidence[];

    private constructor(status: Status, what: string, more: Partial<Pick<Finding, Told>> = {}) {
        this.status = status;
        this.what = what;
        this.means = more.means;
        this.todo = more.todo;
        this.location = more.location;
        this.evidence = Object.freeze([...(more.evidence ?? [])]);
    }

    /** What was checked holds, and `what` says what that was. */
    static ok(what: string): Finding {
        return new Finding('ok', what);
    }

    /** The check did not run, and `what` says why, so its silence is not taken for a pass. */
    static skip(what: string): Finding {
        return new Finding('skip', what);
    }

    /**
     * A finding of `status` said in the one `sentence`, with no `means` and no `todo`. For a
     * warning or a failure the sentence carries all three, as in "`render.fuel` is set above its
     * default, so a template may run longer; set it back where nothing needs it.", and every
     * renderer writes it as the finding's `what`. It is for checks written as sentences and for a
     * status the caller works out; `said('ok', what)` is `ok(what)`, and so for a skip.
     */
    static said(status: Status, sentence: string): Finding {
        return new Finding(status, sentence);
    }

    /** It holds, at a cost or a risk worth knowing. */
    static warn(what: string, means: string, todo: string): Finding {
        return new Finding('warn', what, { means, todo });
    }

    /** It does not hold, and something will not work until `todo` is done. */
    static fail(what: string, means: string, todo: string): Finding {
        return new Finding('fail', what, { means, todo });
    }

    #with(more: Partial<Pick<Finding, 'means' | 'todo' | 'location' | 'evidence'>>): Finding {
        return new Finding(this.status, this.what, { ...this.#more(), ...more });
    }

    #more(): Pick<Finding, 'means' | 'todo' | 'location' | 'evidence'> {
        const { means, todo, location, evidence } = this;
        return { means, todo, location, evidence };
    }

    /** The finding, saying also what it means. */
    withMeans(means: string): Finding {
        return this.#with({ means });
    }

    /** The finding, saying also what to do: what would let a skipped check run, for one. */
    withTodo(todo: string): Finding {
        return this.#with({ todo });
    }

    /** The finding, pointing at `location`, where the repair is made. */
    at(location: Location): Finding {
        return this.#with({ location });
    }

    /** The finding with one more piece of evidence, after what it has. */
    with(evidence: Evidence): Finding {
        return this.#with({ evidence: [...this.evidence, evidence] });
    }

    /** The finding with one more value a report may print, as {@link Evidence.shown} records it. */
    shown(name: string, value: SecretTextLike): Finding {
        return this.with(Evidence.shown(name, value));
    }

    /** The finding with one more value, as {@link Evidence.displayed} records it. */
    displayed(name: string, value: { toString(): string }): Finding {
        return this.with(Evidence.displayed(name, value));
    }

    /** The finding with the evidence that a value is there and is not printed. */
    withheld(name: string): Finding {
        return this.with(Evidence.withheld(name));
    }

    /** Every key, in the order of the format, with `null` for what is not known. */
    toJSON(): object {
        return {
            status: this.status,
            what: this.what,
            means: this.means ?? null,
            todo: this.todo ?? null,
            location: this.location ?? null,
            evidence: this.evidence,
        };
    }
}
