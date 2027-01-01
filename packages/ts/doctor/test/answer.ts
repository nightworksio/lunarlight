import { Message, Said, type Given, privately, publicly } from '@nightworksio/lunarlight-said';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    Evidence,
    Finding,
    Location,
    Report,
    STATUSES,
    STEP_SUMMARY,
    Secret,
    type Status,
    SecretText,
    type Words,
} from '../src/index.ts';

const CHECKED = ['id', 'title', 'status', 'what', 'means', 'todo', 'location', 'evidence', 'said'];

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

/** The arguments `written` holds as JSON writes them, a private one as the `null` it is there. */
function argumentsOf(written: unknown): Given[] {
    return Object.entries(fields(written)).map(([name, value]) => {
        if (value === null) {
            return privately(name, { kind: 'text', value: 'kept back' });
        }
        if (typeof value === 'number') {
            return publicly(name, { kind: 'whole', value: BigInt(value) });
        }
        if (Array.isArray(value)) {
            return publicly(name, { kind: 'list', value: value.map(text) });
        }
        if (typeof value === 'object') {
            return publicly(name, { kind: 'said', value: saidOf(value) });
        }
        return publicly(name, { kind: 'text', value: text(value) });
    });
}

/** What `written`, a message as JSON writes it, says. */
function saidOf(written: unknown): Said {
    const { id, arguments: given } = fields(written, ['id', 'arguments']);
    return new Said(text(id), argumentsOf(given));
}

/** The sentence `english`, said by the message of `name` among `said`, where it holds one. */
function worded(english: string, said: Fields, name: string): Words {
    const written = said[name];
    if (written === undefined) {
        return english;
    }
    const { id, given } = saidOf(written);
    return new Message(id, english, given);
}

/** The messages a check of a vector is said by, by the name of each sentence. */
function messagesOf(checked: Fields): Fields {
    const said = optional(checked['said']);
    return said === undefined ? {} : fields(JSON.parse(said), ['title', 'what', 'means', 'todo']);
}

/**
 * The finding a check of a vector describes: made with its status and its `what`, and told its
 * `means` and its `todo` where it has them, so one said in one sentence and one said in three are
 * both made as a caller makes them.
 */
function finding(checked: Fields): Finding {
    const what = text(checked['what']);
    const means = given(checked['means']);
    const todo = given(checked['todo']);
    const status = text(checked['status']);
    if (!STATUSES.includes(status as Status)) {
        throw new TypeError(`${status} is no status`);
    }
    const said = messagesOf(checked);
    let found = Finding.said(status as Status, worded(what, said, 'what'));
    if (means !== undefined) {
        found = found.withMeans(worded(means, said, 'means'));
    }
    if (todo !== undefined) {
        found = found.withTodo(worded(todo, said, 'todo'));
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
 * What a vector asks: the seven renderings of the report it describes, each under the key it
 * expects.
 */
export function answer(input: Fields): unknown {
    const { name, checks, extension, unplaced, root } = fields(input, [
        'name',
        'checks',
        'extension',
        'within',
        'unplaced',
        'root',
    ]);
    const file = unplaced === null ? undefined : optional(unplaced);
    const directory = root === null ? undefined : optional(root);
    const report = new Report(text(name));
    for (const one of list(checks)) {
        const checked = fields(one, CHECKED);
        const title = worded(text(checked['title']), messagesOf(checked), 'title');
        report.push(text(checked['id']), title, finding(checked));
    }
    if (extension !== undefined && extension !== null) {
        report.setExtension(text(extension));
    }
    return {
        annotations: report.annotations(file),
        text: report.text(),
        json: report.json(),
        github: report.github(),
        markdown: report.markdown(within(input['within'])),
        sarif: report.sarif(file, directory),
        code_quality: report.codeQuality(file),
    };
}
