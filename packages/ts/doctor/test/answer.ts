import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    Evidence,
    Finding,
    Location,
    Report,
    STEP_SUMMARY,
    Secret,
    SecretText,
    shown,
    shownLines,
} from '../src/index.ts';

const CHECKED = ['id', 'title', 'status', 'what', 'means', 'todo', 'location', 'evidence'];

/** `value` as a text, where it is not `null`. */
function given(value: unknown): string | undefined {
    return value === null ? undefined : text(value);
}

/** `value` as a line or a column, where `null` is zero, as a check that does not know it says. */
function counted(value: unknown): number {
    if (value !== null && typeof value !== 'number') {
        throw new TypeError(`${JSON.stringify(value)} is no count`);
    }
    return value ?? 0;
}

/** The evidence a vector describes: segments of plain text and of secrets, or none at all. */
function evidence(seen: Fields): Evidence {
    const { name, value } = fields(seen, ['name', 'value']);
    if (value === null) {
        return Evidence.withheld(text(name));
    }
    const segments = list(value).map((piece) => {
        const { plain, secret, name } = fields(piece, ['plain', 'secret', 'name']);
        return plain === undefined ? new Secret(text(secret), given(name)) : text(plain);
    });
    return Evidence.shown(text(name), new SecretText(segments));
}

/** The finding a check of a vector describes. */
function finding(checked: Fields): Finding {
    const what = text(checked['what']);
    const means = given(checked['means']);
    const todo = given(checked['todo']);
    const status = text(checked['status']);
    let found =
        status === 'ok'
            ? Finding.ok(what)
            : status === 'skip'
              ? Finding.skip(what)
              : status === 'warn'
                ? Finding.warn(what, text(means), text(todo))
                : status === 'fail'
                  ? Finding.fail(what, text(means), text(todo))
                  : undefined;
    if (found === undefined) {
        throw new TypeError(`${status} is no status`);
    }
    if (means !== undefined) {
        found = found.withMeans(means);
    }
    if (todo !== undefined) {
        found = found.withTodo(todo);
    }
    if (checked['location'] !== null) {
        const { file, line, column } = fields(checked['location'], ['file', 'line', 'column']);
        found = found.at(Location.atColumn(text(file), counted(line), counted(column)));
    }
    return list(checked['evidence']).reduce<Finding>(
        (found, seen) => found.with(evidence(fields(seen))),
        found,
    );
}

/** How each text is shown, under the name of what is asked of the texts. */
const SHOWN: Readonly<Record<string, (text: string) => string>> = {
    shown,
    shown_lines: shownLines,
};

/** `value` as the most bytes the Markdown may take, where it was not left out. */
function within(value: unknown): number {
    if (value === undefined) {
        return STEP_SUMMARY;
    }
    if (!Number.isSafeInteger(value) || (value as number) < 0) {
        throw new TypeError(`${JSON.stringify(value)} is no count`);
    }
    return value as number;
}

/**
 * What a vector asks: how each of its texts is shown, under the text, or the six renderings of
 * the report it describes, each under the key it expects.
 */
export function answer(input: Fields): unknown {
    for (const [asked, show] of Object.entries(SHOWN)) {
        if (asked in input) {
            const texts = list(fields(input, [asked])[asked]).map(text);
            return Object.fromEntries(texts.map((one) => [one, show(one)]));
        }
    }
    const { name, checks, unplaced, root } = fields(input, [
        'name',
        'checks',
        'within',
        'unplaced',
        'root',
    ]);
    const file = unplaced === null ? undefined : optional(unplaced);
    const directory = root === null ? undefined : optional(root);
    const report = new Report(text(name));
    for (const one of list(checks)) {
        const checked = fields(one, CHECKED);
        report.push(text(checked['id']), text(checked['title']), finding(checked));
    }
    return {
        text: report.text(),
        json: report.json(),
        github: report.github(),
        markdown: report.markdown(within(input['within'])),
        sarif: report.sarif(file, directory),
        code_quality: report.codeQuality(file),
    };
}
