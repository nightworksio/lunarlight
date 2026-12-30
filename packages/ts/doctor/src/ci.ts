// A report for a CI: the Markdown of a step's summary, a SARIF log and GitLab's Code Quality
// report. What a report says is the same as in its text and its JSON: only who reads it differs.
import { byteLength, trimmed } from '@nightworksio/lunarlight-shared';
import { Parts } from '@nightworksio/lunarlight-crypto';
import { percentEncode } from '@nightworksio/lunarlight-http';
import { shownLines } from '@nightworksio/lunarlight-shown';

import type { Status } from './finding.ts';
import type { Checked, Report } from './report.ts';
import { message, placed } from './render.ts';

/** The most bytes one step's summary may hold on GitHub Actions. */
export const STEP_SUMMARY = 1_048_576;

/** Each character Markdown or HTML would read as syntax. */
const SYNTAX = /[&<>!#$*:@[\\\]_`|~]/g;

/** The characters of {@link SYNTAX} HTML names; every other is shown by its number. */
const NAMED: ReadonlyMap<string, string> = new Map([
    ['&', '&amp;'],
    ['<', '&lt;'],
    ['>', '&gt;'],
]);

/**
 * `text` as Markdown that shows it and does nothing else: its lines joined by `<br>`, each as
 * {@link shownLines} writes it, with every character Markdown or HTML would read as syntax written
 * as its reference, and the dot of `www.` too, which GitHub makes a link of.
 */
export function inert(text: string): string {
    return shownLines(text)
        .split('\n')
        .map((line) =>
            line
                .replace(SYNTAX, (one) => NAMED.get(one) ?? `&#${Number(one.codePointAt(0))};`)
                .replace(/(?<=www)\./gi, '&#46;'),
        )
        .join('<br>');
}

/** The section of one check of the summary: its status and title, then what it found. */
function section({ id, title, finding }: Checked): string {
    let section = `\n### ${finding.status}: ${inert(title)}\n\n- id: <code>${inert(id)}</code>\n- what: ${inert(finding.what)}\n`;
    if (finding.means !== undefined) {
        section += `- means: ${inert(finding.means)}\n`;
    }
    if (finding.todo !== undefined) {
        section += `- todo: ${inert(finding.todo)}\n`;
    }
    if (finding.location !== undefined) {
        section += `- at: <code>${inert(finding.location.toString())}</code>\n`;
    }
    if (finding.evidence.length > 0) {
        section += '- evidence:\n';
    }
    for (const evidence of finding.evidence) {
        section += `  - <code>${inert(evidence.name)}</code>: ${inert(evidence.printed())}\n`;
    }
    return section;
}

/** The order the summary lists checks in: what needs a person first, what holds last. */
const ORDER: readonly Status[] = ['fail', 'warn', 'skip', 'ok'];

/**
 * A report as GitHub Flavored Markdown, for the summary of a CI step, never longer than `within`
 * bytes: as many sections as fit, and a last line that says how many were left out; nothing where
 * not even the head fits.
 */
export function markdown(report: Report, within: number): string {
    const head = `## ${inert(report.name)}: ${report.status}\n\n${report.count('fail')} failed, ${report.count('warn')} warned, ${report.count('ok')} ok, ${report.count('skip')} skipped\n`;
    const sections = ORDER.flatMap((status) =>
        report.checks.filter(({ finding }) => finding.status === status).map(section),
    );
    // How many bytes the head and the first `kept` sections are, for each `kept` from none.
    let size = byteLength(head);
    const sizes = [size];
    for (const one of sections) {
        size += byteLength(one);
        sizes.push(size);
    }
    for (const [kept, upTo] of [...sizes.entries()].reverse()) {
        const left = sections.length - kept;
        const omitted =
            left === 0
                ? ''
                : `\nLeft out to fit in ${within} bytes: ${left} of ${sections.length} checks.\n`;
        if (upTo + byteLength(omitted) <= within) {
            return head + sections.slice(0, kept).join('') + omitted;
        }
    }
    return '';
}

/** What the parts of a fingerprint are framed under. */
const TAG = 'lunarlight-doctor/fingerprint/1';

/**
 * The fingerprint of each check of `report`: the crypto package's digest of the doctor's name, the
 * check's id, its file, what it found and how many checks before it said the same with that id
 * about that file, framed as netstrings under the tag, so that it stays while lines are added above
 * the finding. A service keeps the fingerprints it has seen, so the framing and the tag stay as
 * they are.
 */
export function fingerprints(report: Report): string[] {
    const seen = new Map<string, number>();
    return report.checks.map(({ id, finding }) => {
        const file = finding.location?.file ?? '';
        const key = JSON.stringify([id, file, finding.what]);
        const occurrence = seen.get(key) ?? 0;
        seen.set(key, occurrence + 1);
        return new Parts('netstring', TAG)
            .part(report.name)
            .part(id)
            .part(file)
            .part(finding.what)
            .part(String(occurrence))
            .digest()
            .hex();
    });
}

/** The kind and level of the SARIF result of a check of each status, where it is one. */
const GRADES: Readonly<Record<Status, readonly [string, string] | undefined>> = {
    fail: ['fail', 'error'],
    warn: ['fail', 'warning'],
    skip: ['open', 'none'],
    ok: undefined,
};

/** The schema a log names, the one OASIS publishes for SARIF 2.1.0. */
const SCHEMA =
    'https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json';

/** The base every file of a log is written from: the root of what the doctor looks at. */
const ROOT = '%SRCROOT%';

/**
 * The absolute `directory`, written with `/` or `\`, as the `file://` URI a file is resolved
 * against: each part as a file is written, with a drive's `:` kept, and a `/` at the end.
 */
function rooted(directory: string): string {
    const path = trimmed(directory.replaceAll('\\', '/'), '/');
    return path === '' ? 'file:///' : `file:///${percentEncode(path, '/:')}/`;
}

/** `file` as a URI reference: every byte outside RFC 3986's unreserved characters and `/` as `%XX`. */
function uri(file: string): string {
    return percentEncode(file, '/');
}

/**
 * Each check of `report` that did not simply hold and that a rendering for a CI places at no file,
 * as it points at none written from the root and `unplaced` names none, in the order of the
 * report: the checks no Code Quality issue and no annotation of a check run is of.
 */
export function unplacedChecks(report: Report, unplaced: string | undefined): Checked[] {
    return unplaced === undefined
        ? report.checks.filter(
              (checked) => checked.finding.status !== 'ok' && placed(checked) === undefined,
          )
        : [];
}

/** Where the result or the issue of `checked` is: its finding's file, or `unplaced`. */
function fileOf(checked: Checked, unplaced: string | undefined): string | undefined {
    return placed(checked)?.file ?? unplaced;
}

/**
 * A report as one SARIF 2.1.0 log: a rule for each check's id, and a result for each check that
 * did not simply hold, located where its finding points, or at the whole of `unplaced`. The
 * application's own object is a member of the run's property bag, `properties.extension`, so none
 * of its keys can be read as the bag's own `tags`.
 */
export function sarif(
    report: Report,
    unplaced: string | undefined,
    root: string | undefined,
    indented: boolean,
): string {
    const rules: { id: string; shortDescription: { text: string } }[] = [];
    const indexes = new Map<string, number>();
    const printed = fingerprints(report);
    const results = report.checks.flatMap((checked, at) => {
        const { id, title, finding } = checked;
        const ruleIndex = indexes.get(id) ?? rules.length;
        if (ruleIndex === rules.length) {
            indexes.set(id, ruleIndex);
            rules.push({ id, shortDescription: { text: title } });
        }
        const grade = GRADES[finding.status];
        if (grade === undefined) {
            return [];
        }
        const file = fileOf(checked, unplaced);
        const location = placed(checked);
        const line = location?.line;
        // A column of none is left out, as JSON leaves out what is undefined.
        const region =
            line === undefined
                ? {}
                : { region: { startLine: line, startColumn: location?.column } };
        const locations =
            file === undefined
                ? {}
                : {
                      locations: [
                          {
                              physicalLocation: {
                                  artifactLocation: { uri: uri(file), uriBaseId: ROOT },
                                  ...region,
                              },
                          },
                      ],
                  };
        return [
            {
                ruleId: id,
                ruleIndex,
                kind: grade[0],
                level: grade[1],
                message: { text: message(checked).replace(/[\\[\]]/g, String.raw`\$&`) },
                ...locations,
                partialFingerprints: { primaryLocationLineHash: printed[at] },
            },
        ];
    });
    const log = {
        $schema: SCHEMA,
        version: '2.1.0',
        runs: [
            {
                tool: { driver: { name: report.name, rules } },
                originalUriBaseIds: {
                    [ROOT]: {
                        ...(root === undefined ? {} : { uri: rooted(root) }),
                        description: {
                            text: 'The root of what the doctor looks at, which every file is written from.',
                        },
                    },
                },
                columnKind: 'unicodeCodePoints',
                results,
                ...(report.extension === undefined ? {} : { properties: { extension: EXTENSION } }),
            },
        ],
    };
    const written = indented ? JSON.stringify(log, null, 2) : JSON.stringify(log);
    if (report.extension === undefined) {
        return written;
    }
    // The application's own object is the last value of the log, so the last place its stand-in
    // is written is its own, whatever a check's text says.
    const at = written.lastIndexOf(JSON.stringify(EXTENSION));
    return `${written.slice(0, at)}${report.extension}${written.slice(at + JSON.stringify(EXTENSION).length)}`;
}

/**
 * What stands in the log for the application's own object until the object is written there as the
 * text it is: `JSON.stringify` would write it as what `JSON.parse` read, not as it was spelt. It is
 * `null`, which no text of a check is written as, and any value would do as well: it is the last
 * value of the log, and it is found as the last.
 */
const EXTENSION = null;

/** The severity of the Code Quality issue of a check of each status, where it is one. */
const SEVERITIES: Readonly<Record<Status, string | undefined>> = {
    fail: 'major',
    warn: 'minor',
    skip: 'info',
    ok: undefined,
};

/**
 * A report as GitLab's Code Quality report: an issue for each check that did not simply hold and
 * points at a file, or at `unplaced`, at its line or at line 1.
 */
export function codeQuality(
    report: Report,
    unplaced: string | undefined,
    indented: boolean,
): string {
    const printed = fingerprints(report);
    const issues = report.checks.flatMap((checked, at) => {
        const severity = SEVERITIES[checked.finding.status];
        const path = fileOf(checked, unplaced);
        return severity === undefined || path === undefined
            ? []
            : [
                  {
                      description: message(checked),
                      check_name: checked.id,
                      fingerprint: printed[at],
                      severity,
                      location: { path, lines: { begin: placed(checked)?.line ?? 1 } },
                  },
              ];
    });
    return indented ? JSON.stringify(issues, null, 2) : JSON.stringify(issues);
}
