import { MOST_STEP_SUMMARY_BYTES as STEP_SUMMARY } from '@nightworksio/lunarlight-ci';
import { utf8 } from '@nightworksio/lunarlight-shared';
import { parseObject } from '@nightworksio/lunarlight-json';
import type { Said } from '@nightworksio/lunarlight-said';

import { type Annotated, annotated, annotations } from './annotated.ts';
import { Finding, type Status, type Words, sentenceOf, worst } from './finding.ts';
import { codeQuality, markdown, sarif, unplacedChecks } from './ci.ts';
import * as messages from './messages.ts';
import { github, text } from './render.ts';
import type { Say } from './words.ts';

/**
 * One thing a doctor checks: where it reaches whatever the project wants looked at. Most of what
 * is worth looking at is waited for, so a check answers with a promise.
 */
export interface Check {
    /** What names the check, the same in every run. */
    readonly id: string;
    /** What is checked, in a few words a person reads. */
    readonly title: string;
    /** Looks, and says what it found. */
    run(): Promise<Finding>;
}

/**
 * What looks for an application's secrets in a text before a report keeps it: the `Gate` of
 * `@nightworksio/lunarlight-redact` is one, and this package needs nothing else of it.
 */
export interface SecretGate {
    /** Answers where `text` holds none of the secrets it looks for, and throws where it holds one. */
    check(text: string): unknown;
}

/**
 * What waits for a while: the `Timer` of `@nightworksio/lunarlight-clock` is one, its
 * `systemTimer` and its `StoppedTimer` for a test, and this package needs nothing else of it.
 */
export interface Timer {
    /** Answers once `milliseconds` have passed. */
    sleep(milliseconds: number): Promise<void>;
}

/** The finding of a check that gave no answer within `milliseconds`. */
function late(milliseconds: number): Finding {
    // A message holds a whole number that a number writes exactly.
    const whole = Math.min(Math.max(Math.trunc(milliseconds) || 0, 0), Number.MAX_SAFE_INTEGER);
    return Finding.fail(messages.lateWhat(whole), messages.lateMeans(), messages.lateTodo());
}

/** One line of a report: a check, named, and what it found. */
export interface Checked {
    /** What names the check. A check that looks at several things answers once for each. */
    readonly id: string;
    readonly title: string;
    /** What the title says in no language, where a message says it. */
    readonly titleSaid?: Said | undefined;
    readonly finding: Finding;
}

/** The message each sentence of `checked` is said by, or nothing where each is words alone. */
function saidBy({ titleSaid, finding }: Checked): { readonly said?: object } {
    const { whatSaid, meansSaid, todoSaid } = finding;
    const said = Object.entries({
        title: titleSaid,
        what: whatSaid,
        means: meansSaid,
        todo: todoSaid,
    }).filter(([, one]) => one !== undefined);
    return said.length === 0 ? {} : { said: Object.fromEntries(said) };
}

/**
 * The exit code a doctor ends its process with, for each status a report can have. Doctors do not
 * agree on this, so it is the caller's to say. A report that holds, or was skipped, is 0.
 */
export interface ExitCodes {
    /** The code of a report with a warning and no failure. */
    readonly warn: number;
    /** The code of a report with a failure. */
    readonly fail: number;
}

/** 1 on a failure and 0 otherwise: a warning is read, and does not stop a pipeline. */
export const FAILURES: ExitCodes = Object.freeze({ warn: 0, fail: 1 });

/** 1 on a warning and 2 on a failure: a pipeline tells the two apart, and stops on either. */
export const GRADED: ExitCodes = Object.freeze({ warn: 1, fail: 2 });

/** The version of the report format this package writes, which every report carries. */
export const VERSION = 1;

/**
 * What a doctor found: every check it ran, in the order it ran them, under the doctor's name.
 *
 * It renders as lines for a person ({@link Report.text}), as JSON for a program
 * ({@link Report.json}), and for a CI: as annotations on a GitHub Actions run
 * ({@link Report.github}), as the Markdown of a step's summary ({@link Report.markdown}), as SARIF
 * for code scanning ({@link Report.sarif}) and as GitLab's Code Quality report
 * ({@link Report.codeQuality}). None of them prints: where the output goes is the application's
 * choice.
 *
 * An application keeps a section of its own in the one report, such as the state of a federation
 * it belongs to, as a JSON object beside the checks ({@link Report.setExtension}). The JSON report
 * carries it as `extension`, and the SARIF log as its run's `properties.extension`. The text, the
 * annotations and the step's summary are for a person, who reads the checks, and the Code Quality
 * report is a list of issues with no place for anything beside them, so none of those writes it.
 */
export class Report {
    /** The doctor's name, such as `acme doctor`, which a reader of several reports tells apart. */
    readonly name: string;
    readonly #checks: Checked[] = [];
    #extension: string | undefined;

    constructor(name: string) {
        this.name = name;
    }

    /**
     * Runs each of `checks` and reports what they found, in their order, one after another: a
     * check that changes what the next one sees then behaves the same on every run.
     */
    static async run(name: string, checks: Iterable<Check>): Promise<Report> {
        const report = new Report(name);
        for (const check of checks) {
            report.push(check.id, check.title, await check.run());
        }
        return report;
    }

    /**
     * Runs each of `checks` as {@link Report.run} does, and gives each `milliseconds` to answer, as
     * `timer` counts them.
     *
     * A doctor is run when something is wrong, which is when a service does not answer, so a check
     * that waits on one must not hang the doctor. A check that has not answered once the time has
     * passed is reported as failed, saying it gave no answer within that many milliseconds, and the
     * next check runs; what it answers later is not read. A promise cannot be called off, so the
     * check and the timer's wait run on until they end, which a doctor that ends its process with
     * its report's exit code does not wait for.
     */
    static async runWithin(
        name: string,
        checks: Iterable<Check>,
        timer: Timer,
        milliseconds: number,
    ): Promise<Report> {
        const report = new Report(name);
        for (const check of checks) {
            const passed = timer.sleep(milliseconds).then(() => undefined);
            const finding = await Promise.race([check.run(), passed]);
            report.push(check.id, check.title, finding ?? late(milliseconds));
        }
        return report;
    }

    /** Adds what was found under the check `id`, titled `title`, after everything in the report. */
    push(id: string, title: Words, finding: Finding): void {
        const { text, said } = sentenceOf(title);
        this.#checks.push(Object.freeze({ id, title: text, titleSaid: said, finding }));
    }

    /**
     * The same report, each sentence a message says in the language `say` puts it into: a check's
     * title, and what a finding says. One that is words alone, or that `say` has no words for, stays
     * as it is.
     *
     * Every renderer of the report it answers says the findings so. What a program reads is the same
     * in both: an id, a status, the message in the JSON report, and a finding's fingerprint, which is
     * made of its English. What a renderer says around the findings is put in a language by the
     * `say` of {@link Report.text} and {@link Report.markdown}, which put the findings in it too.
     */
    translated(say: Say): Report {
        const told = new Report(this.name);
        told.#extension = this.#extension;
        for (const { id, title, titleSaid, finding } of this.#checks) {
            const words = titleSaid === undefined ? undefined : say(titleSaid);
            told.#checks.push(
                Object.freeze({
                    id,
                    title: words ?? title,
                    titleSaid,
                    finding: finding.translated(say),
                }),
            );
        }
        return told;
    }

    /**
     * Keeps `object`, the JSON text of an application's own object, as the report's extension, in
     * place of any it held.
     *
     * The object is written as the application wrote it, with the space between its tokens taken
     * out: its keys in their order, each number and each escape as it is spelt, which
     * `JSON.stringify` of what `JSON.parse` read would not keep, so every language writes the same
     * bytes. It is read as `lunarlight-json` reads a stranger's object, within its default limits
     * and with each key once, since a reader that meets a key twice may take either value. A byte
     * order mark before it is passed over, as that reader passes over one, and is not written.
     *
     * Nothing in it is redacted, so an application writes no credential into it. The JSON report
     * and the SARIF log write it, and a SARIF log is uploaded to code scanning, so an application
     * that writes what it was configured with there keeps it with
     * {@link Report.setExtensionChecked}, which refuses an object that holds one of its secrets.
     *
     * @throws {JsonError} where the text is not one JSON object, has a key twice in an object, or
     *   is larger or deeper than the default limits. The report is then as it was.
     */
    setExtension(object: string): void {
        parseObject(utf8(object));
        this.#extension = compacted(object.startsWith('\uFEFF') ? object.slice(1) : object);
    }

    /**
     * Keeps `object` as {@link Report.setExtension} does, once `gate` finds none of the secrets it
     * holds in it, however it is written there: as it is, escaped as JSON escapes it,
     * percent-encoded, in Base64 or in hexadecimal. The object is published with the JSON report
     * and the SARIF log, so an object that would publish a credential is never kept.
     *
     * @throws what `gate` throws where it finds a secret in the text, such as the redact package's
     *   `Leak`, which says nothing of which or where; and what {@link Report.setExtension} throws.
     *   The report is then as it was.
     */
    setExtensionChecked(gate: SecretGate, object: string): void {
        // Within the limits first, as the gate bounds no text itself.
        parseObject(utf8(object));
        gate.check(object);
        this.setExtension(object);
    }

    /** The application's own object, as the reports write it, where it keeps one. */
    get extension(): string | undefined {
        return this.#extension;
    }

    /** Every check and what it found, in the order they were added. */
    get checks(): readonly Checked[] {
        return [...this.#checks];
    }

    /**
     * The worst of its checks' statuses. A report with no check, or with every check skipped, is
     * `skip` and not `ok`: nothing was found wrong because nothing was looked at.
     */
    get status(): Status {
        return this.#checks.reduce<Status>(
            (status, { finding }) => worst(status, finding.status),
            'skip',
        );
    }

    /** How many checks came out as `status`. */
    count(status: Status): number {
        return this.#checks.filter(({ finding }) => finding.status === status).length;
    }

    /** The exit code the report calls for, as `codes` gives one to a warning and a failure. */
    exitCode(codes: ExitCodes): number {
        switch (this.status) {
            case 'warn':
                return codes.warn;
            case 'fail':
                return codes.fail;
            default:
                return 0;
        }
    }

    /**
     * The report as lines for a person to read. The words around the findings, the name of each
     * part of one and the count, are as `say` puts each message of the crate's catalog, and in
     * English where it is left out or has no words for one. What a check found is said in it too, as
     * {@link Report.translated} says it.
     */
    text(say?: Say): string {
        return text(this.#in(say), say);
    }

    /**
     * The report as one JSON document: one line, or indented where `indented` is asked. The
     * application's own object is its last key, written on one line as the application wrote it,
     * and a report without one has no `extension`.
     */
    json(indented = false): string {
        const written = indented
            ? JSON.stringify(this.#document(), null, 2)
            : JSON.stringify(this.#document());
        return this.#extension === undefined ? written : withExtension(written, this.#extension);
    }

    /** The report as GitHub Actions workflow commands, one for each check that did not hold. */
    github(): string {
        return github(this);
    }

    /**
     * The report as GitHub Flavored Markdown, for the summary of a CI step: its name, status and
     * count, then a section for each check, failures first, then warnings, skipped checks and
     * checks that hold.
     *
     * It is never longer than `within` bytes of UTF-8, by default what GitHub Actions takes for one
     * step: it keeps as many sections as fit and says in its last line how many it left out, and is
     * empty where not even its head fits. Every text of the report is made inert: each character
     * Markdown or HTML reads as syntax is written as its character reference, the dot of `www.`
     * too, every control and invisible character as its escape, and the lines of a value are
     * joined by `<br>`, so no text adds markup, HTML, a link or a mention. What `say` answers is
     * made inert too: it puts the words around the findings as {@link Report.text} has it do.
     */
    markdown(within: number = STEP_SUMMARY, say?: Say): string {
        return markdown(this.#in(say), within, say);
    }

    /**
     * The report as one SARIF 2.1.0 log, for code scanning: a rule for each check's id, and a
     * result for each check that did not simply hold, with the finding's fingerprint. A finding
     * that points at no file is located at the whole of `unplacedAt` where it is given, and
     * nowhere otherwise, which GitHub's code scanning refuses. A log kept on this machine for an
     * editor names `rootedAt`, the absolute directory every file is written from, written with `/`
     * or `\`, as the `file://` URI of `%SRCROOT%`; a log that is uploaded names none.
     */
    sarif(unplacedAt?: string, rootedAt?: string, indented = false): string {
        return sarif(this, unplacedAt, rootedAt, indented);
    }

    /**
     * The report as GitLab's Code Quality report: an issue for each check that did not simply
     * hold, at the line its finding points at or at line 1 of its file, with the finding's
     * fingerprint. A finding that points at no file is at line 1 of `unplacedAt` where it is
     * given, and is left out otherwise, since GitLab takes no issue without a file.
     */
    codeQuality(unplacedAt?: string, indented = false): string {
        return codeQuality(this, unplacedAt, indented);
    }

    /**
     * Each check that did not simply hold and that {@link Report.codeQuality} makes no issue of, as
     * it points at no file and `unplacedAt` names none, in the order of the report: the checks
     * {@link Report.annotated} leaves unplaced, for the caller to say elsewhere, such as in the
     * job's log, so that none is left out unsaid.
     */
    codeQualityUnplaced(unplacedAt?: string): readonly Checked[] {
        return unplacedChecks(this, unplacedAt);
    }

    /**
     * The report as the annotations of a check run on a forge: one for each check that did not
     * simply hold, at the line its finding points at or at line 1 of its file. A finding that
     * points at no file is at line 1 of `unplacedAt` where it is given, and is listed apart
     * otherwise, since a check run takes no annotation without a file.
     */
    annotated(unplacedAt?: string): Annotated {
        return annotated(this, unplacedAt);
    }

    /**
     * The report as the annotations of a check run, written as JSON: what {@link Report.annotated}
     * places, each as its `path`, `line`, `column`, `level`, `title` and `message`, and the id of
     * each check it leaves unplaced. One line, or indented where `indented` is asked.
     */
    annotations(unplacedAt?: string, indented = false): string {
        return annotations(this, unplacedAt, indented);
    }

    /**
     * The document of the report format. The application's own object is given as `JSON.parse`
     * reads it, so a document a caller writes holds what it says, if not as it was spelt:
     * {@link Report.json} writes it as it was.
     */
    toJSON(): object {
        const document = this.#document();
        return this.#extension === undefined
            ? document
            : { ...document, extension: JSON.parse(this.#extension) as unknown };
    }

    /** The document of the report format but its extension, every key there. */
    #document(): object {
        return {
            version: VERSION,
            name: this.name,
            status: this.status,
            checks: this.#checks.map((checked) => ({
                id: checked.id,
                title: checked.title,
                ...checked.finding.toJSON(),
                ...saidBy(checked),
            })),
        };
    }

    /** The report as `say` puts it, where there is one. */
    #in(say: Say | undefined): Report {
        return say === undefined ? this : this.translated(say);
    }
}

/**
 * `written`, a document whose last value is the closing brace of its object, with `extension` added
 * as its last key, as the Rust crate's serde writes the raw text of one: on one line in an indented
 * document too.
 */
export function withExtension(written: string, extension: string): string {
    const indented = written.endsWith('\n}');
    const end = indented ? written.length - 2 : written.length - 1;
    const key = indented ? ',\n  "extension": ' : ',"extension":';
    return `${written.slice(0, end)}${key}${extension}${written.slice(end)}`;
}

/**
 * `json`, which is JSON, with the space between its tokens taken out and every other character
 * kept: inside a string a space is part of the value, and a quote a backslash escapes does not end
 * it.
 */
function compacted(json: string): string {
    let out = '';
    let quoted = false;
    let escaped = false;
    for (const character of json) {
        if (quoted) {
            if (escaped) {
                escaped = false;
            } else if (character === '\\') {
                escaped = true;
            } else if (character === '"') {
                quoted = false;
            }
            out += character;
        } else if (
            character !== ' ' &&
            character !== '\t' &&
            character !== '\n' &&
            character !== '\r'
        ) {
            quoted = character === '"';
            out += character;
        }
    }
    return out;
}
