// A report for a CI: the Markdown of a step's summary, a SARIF log and GitLab's Code Quality
// report. What a report says is the same as in its text and its JSON: only who reads it differs.
import { hex, sha256 } from '@nightworksio/lunarlight-bytes';
import { shownLines } from '@nightworksio/lunarlight-shown';

import type { Status } from './finding.ts';
import type { Checked, Report } from './report.ts';
import { message } from './render.ts';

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

const encoder = new TextEncoder();

/** How many bytes of UTF-8 `text` is. */
function bytes(text: string): number {
    return encoder.encode(text).length;
}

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
    let size = bytes(head);
    const sizes = [size];
    for (const one of sections) {
        size += bytes(one);
        sizes.push(size);
    }
    for (const [kept, upTo] of [...sizes.entries()].reverse()) {
        const left = sections.length - kept;
        const omitted =
            left === 0
                ? ''
                : `\nLeft out to fit in ${within} bytes: ${left} of ${sections.length} checks.\n`;
        if (upTo + bytes(omitted) <= within) {
            return head + sections.slice(0, kept).join('') + omitted;
        }
    }
    return '';
}

/** What the parts of a fingerprint begin with. */
const TAG = 'lunarlight-doctor/fingerprint/1';

/**
 * The fingerprint of each check of `report`: the SHA-256 of the doctor's name, the check's id, its
 * file, what it found and how many checks before it said the same with that id about that file,
 * each written as a netstring, so that it stays while lines are added above the finding.
 */
export function fingerprints(report: Report): string[] {
    const seen = new Map<string, number>();
    return report.checks.map(({ id, finding }) => {
        const file = finding.location?.file ?? '';
        const key = JSON.stringify([id, file, finding.what]);
        const occurrence = seen.get(key) ?? 0;
        seen.set(key, occurrence + 1);
        const parts = [TAG, report.name, id, file, finding.what, String(occurrence)];
        return hex(sha256(encoder.encode(parts.map((part) => `${bytes(part)}:${part},`).join(''))));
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
    const path = withoutSlashes(directory.replaceAll('\\', '/'));
    return path === '' ? 'file:///' : `file:///${uri(path).replaceAll('%3A', ':')}/`;
}

/**
 * `path` without the slashes at either end, each end read a character at a time, where a pattern
 * anchored at the end would be tried again from every slash of a long run.
 */
function withoutSlashes(path: string): string {
    let start = 0;
    while (path.charAt(start) === '/') {
        start += 1;
    }
    let end = path.length;
    while (path.charAt(end - 1) === '/') {
        end -= 1;
    }
    return path.slice(start, end);
}

/** `file` as a URI reference: every byte outside RFC 3986's unreserved characters and `/` as `%XX`. */
function uri(file: string): string {
    let uri = '';
    for (const byte of encoder.encode(file)) {
        const character = String.fromCodePoint(byte);
        uri += /[\w\-.~/]/.test(character)
            ? character
            : `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
    }
    return uri;
}

/** Where the result or the issue of `checked` is: its finding's file, or `unplaced`. */
function fileOf({ finding }: Checked, unplaced: string | undefined): string | undefined {
    return finding.location?.file ?? unplaced;
}

/**
 * A report as one SARIF 2.1.0 log: a rule for each check's id, and a result for each check that
 * did not simply hold, located where its finding points, or at the whole of `unplaced`.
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
        const line = finding.location?.line;
        const column = finding.location?.column;
        const region =
            line === undefined
                ? {}
                : {
                      region: {
                          startLine: line,
                          ...(column === undefined ? {} : { startColumn: column }),
                      },
                  };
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
            },
        ],
    };
    return indented ? JSON.stringify(log, null, 2) : JSON.stringify(log);
}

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
                      location: { path, lines: { begin: checked.finding.location?.line ?? 1 } },
                  },
              ];
    });
    return indented ? JSON.stringify(issues, null, 2) : JSON.stringify(issues);
}
