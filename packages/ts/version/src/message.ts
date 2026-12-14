// What a dependency bot's commit message proposes, read as the Rust crate `lunarlight-version`
// reads it, whose `message` module says why each rule is as it is: the packages in the text of the
// body and in the `updated-dependencies:` block Dependabot appends, and which of the two says it.

import {
    longerThan,
    trimmedWhite,
    trimmedWhiteEnd,
    trimmedWhiteStart,
} from '@nightworksio/lunarlight-bytes';

import { type Bump, collapsed, find, opened, readBump, starts, version } from './bump.ts';

/**
 * The most bytes of a message that are read, in UTF-8. A bigger text is no commit of a bot's.
 */
export const MOST_MESSAGE_BYTES = 262_144;

/** The most packages kept from one message. */
export const MOST_UPDATES = 256;

/**
 * The most bytes of a package's name, or of a value of the metadata block, that are kept; a longer
 * one is no registry's, and its line is not read.
 */
export const MOST_FIELD_BYTES = 256;

/** The most a group's title may declare: what a `u32` holds, as the crate reads it. */
const MOST_DECLARED = 4_294_967_295;

/** Which part of a message says a package moves. */
export type Evidence = 'text' | 'metadata' | 'both' | 'text_over_metadata';

/** One package a message bumps. */
export interface Update {
    /** The package and its versions; `from` is undefined where only the block names the package. */
    readonly bump: Bump;
    /** The block's `dependency-type`. */
    readonly dependencyType: string | undefined;
    /** The block's `update-type`. */
    readonly updateType: string | undefined;
    /** The block's `dependency-group`. */
    readonly group: string | undefined;
    /** Which part of the message says it. */
    readonly evidence: Evidence;
}

/** What a dependency bot's commit message proposes. */
export interface Bumps {
    /** The group the subject names. */
    readonly group: string | undefined;
    /** The number of updates the subject says there are, where it says. */
    readonly declared: number | undefined;
    /** The packages the text names, then those only the block names. */
    readonly updates: readonly Update[];
}

/** What the block says of one package. */
interface Entry {
    name: string;
    version: string | undefined;
    dependencyType: string | undefined;
    updateType: string | undefined;
    group: string | undefined;
    used: boolean;
}

/** What the subject of a message is. */
type Subject =
    | { readonly kind: 'single'; readonly bump: Bump }
    | { readonly kind: 'group'; readonly group: string; readonly declared: number | undefined }
    | { readonly kind: 'list' };

/**
 * The lines the Rust crate's `str::lines` reads: a `\r` goes only before the `\n` that ends one.
 * The empty line after a last `\n`, which `lines` does not give, is one no rule reads: no subject,
 * no sentence and no field of the block.
 */
function linesOf(message: string): [string, ...string[]] {
    return message.split(/\r?\n/) as [string, ...string[]];
}

/**
 * `text` before the first `separator` and after it, as Rust's `split_once` cuts it; where there is
 * none, `text` and the empty text, which no rule reads as what follows a name or a version.
 */
function cut(text: string, separator: string): [string, string] {
    const [before, ...after] = text.split(separator) as [string, ...string[]];
    return [before, after.join(separator)];
}

/**
 * The packages `message` bumps, where it is a dependency bot's: Dependabot's text and metadata
 * block, each update saying which of the two says it, the text's versions standing where they
 * differ. `undefined` for any other message, and for one longer than {@link MOST_MESSAGE_BYTES};
 * never an error.
 */
export function readBumps(message: string): Bumps | undefined {
    if (longerThan(message, MOST_MESSAGE_BYTES)) {
        return undefined;
    }
    const [subject, ...body] = linesOf(message);
    const { texts, entries } = bodyOf(body);
    const read = subjectOf(subject, texts, entries);
    if (read === undefined) {
        return undefined;
    }
    if (read.kind === 'single' && texts.length === 0) {
        texts.push(read.bump);
    }
    const updates = texts.map((bump) => merged(bump, entries));
    for (const entry of entries.filter((left) => !left.used)) {
        const to = entry.version === undefined ? undefined : version(entry.version, false);
        if (to !== undefined && updates.length < MOST_UPDATES) {
            updates.push({
                bump: { package: entry.name, from: undefined, to },
                dependencyType: entry.dependencyType,
                updateType: entry.updateType,
                group: entry.group,
                evidence: 'metadata',
            });
        }
    }
    if (updates.length === 0) {
        return undefined;
    }
    return {
        group: read.kind === 'group' ? read.group : undefined,
        declared: read.kind === 'group' ? read.declared : undefined,
        updates,
    };
}

/** The bumps of the lines after the subject, each once, and the block's entries. */
function bodyOf(lines: readonly string[]): { texts: Bump[]; entries: Entry[] } {
    const texts: Bump[] = [];
    let entries: Entry[] = [];
    let at = 0;
    const next = (): string | undefined => lines[at++];
    for (let line = next(); line !== undefined; line = next()) {
        const after = lines[at];
        if (
            line === '---' &&
            after !== undefined &&
            trimmedWhiteEnd(after) === 'updated-dependencies:'
        ) {
            at += 1;
            entries = block(next);
            continue;
        }
        const bump = sentence(line);
        if (
            bump !== undefined &&
            !texts.some((text) => sameBump(text, bump)) &&
            texts.length < MOST_UPDATES
        ) {
            texts.push(bump);
        }
    }
    return { texts, entries };
}

/** Whether two bumps are the same package between the same versions. */
function sameBump(one: Bump, two: Bump): boolean {
    return one.package === two.package && one.from === two.from && one.to === two.to;
}

/**
 * `bump` with what the block says of it, taking the block's entry for the package: the first that
 * agrees on the version, else the first with no version that reads, else the first.
 */
function merged(bump: Bump, entries: Entry[]): Update {
    const named = (entry: Entry): boolean => !entry.used && entry.name === bump.package;
    const said = (entry: Entry): Evidence => {
        const written = entry.version === undefined ? undefined : version(entry.version, false);
        if (written === undefined) {
            return 'text';
        }
        return written === bump.to ? 'both' : 'text_over_metadata';
    };
    const [found] = (['both', 'text', 'text_over_metadata'] as const).flatMap((evidence) => {
        const entry = entries.find((one) => named(one) && said(one) === evidence);
        return entry === undefined ? [] : [{ entry, evidence }];
    });
    if (found === undefined) {
        return {
            bump,
            dependencyType: undefined,
            updateType: undefined,
            group: undefined,
            evidence: 'text',
        };
    }
    const { entry, evidence } = found;
    entry.used = true;
    return {
        bump,
        dependencyType: entry.dependencyType,
        updateType: entry.updateType,
        group: entry.group,
        evidence,
    };
}

/** What the subject is, where it is a bot's and the body agrees with it. */
function subjectOf(
    subject: string,
    texts: readonly Bump[],
    entries: readonly Entry[],
): Subject | undefined {
    const title = readBump(subject);
    if (title !== undefined) {
        return { kind: 'single', bump: title };
    }
    const form = opened(collapsed(subject));
    const verb = form === undefined ? undefined : ['bump ', 'update '].find((v) => starts(form, v));
    if (form === undefined || verb === undefined) {
        return undefined;
    }
    const rest = form.slice(verb.length);
    if (starts(rest, 'the ')) {
        return groupOf(rest.slice('the '.length));
    }
    // Where there is no ` in `, the end of a slice that is undefined is the end of the text.
    const names = rest
        .slice(0, find(rest, ' in '))
        .split(', ')
        .flatMap((part) => part.split(' and '));
    const packages = [...texts.map((bump) => bump.package), ...entries.map((entry) => entry.name)];
    const listed =
        names.length > 1 &&
        names.every((name) => packages.includes(name)) &&
        packages.every((name) => names.includes(name));
    return listed ? { kind: 'list' } : undefined;
}

/** The group `rest`, a subject after its `the `, names, and how many updates it says it holds. */
function groupOf(rest: string): Subject | undefined {
    const end = find(rest, ' group');
    if (end === undefined) {
        return undefined;
    }
    // A collapsed subject has no space after its `the `, so the group is never empty.
    const group = rest.slice(0, end);
    if (group.includes(' ')) {
        return undefined;
    }
    const withAt = find(rest, ' with ');
    const count =
        withAt === undefined ? undefined : rest.slice(withAt + ' with '.length).split(' ')[0];
    const declared = count !== undefined && /^\+?\d+$/.test(count) ? Number(count) : undefined;
    return {
        kind: 'group',
        group,
        declared: declared !== undefined && declared <= MOST_DECLARED ? declared : undefined,
    };
}

/** The update a line of the body says, in a single update's sentence or a group's line. */
function sentence(line: string): Bump | undefined {
    const said = sentenceParts(trimmedWhiteEnd(line));
    if (said === undefined) {
        return undefined;
    }
    const { named, rest } = said;
    if (
        named === '' ||
        longerThan(named, MOST_FIELD_BYTES) ||
        named.includes(' ') ||
        named.includes(',') ||
        longerThan(rest, MOST_FIELD_BYTES * 2)
    ) {
        return undefined;
    }
    let from: string | undefined;
    let to: string;
    if (rest.startsWith(' from ')) {
        const [went, goes] = cut(rest.slice(' from '.length), ' to ');
        from = version(went, false);
        if (from === undefined) {
            return undefined;
        }
        to = goes;
    } else if (rest.startsWith(' to ')) {
        to = rest.slice(' to '.length);
    } else {
        return undefined;
    }
    const goes = version(to, false);
    return goes === undefined ? undefined : { package: named, from, to: goes };
}

/** A package a sentence names, and what follows the name. */
interface Named {
    readonly named: string;
    readonly rest: string;
}

/**
 * The package `trimmed` names and what follows it, in Dependabot's sentence ``Updates `<name>` ``
 * or its ``Bumps <name>`` ended by a stop, which is left out.
 */
function sentenceParts(trimmed: string): Named | undefined {
    if (starts(trimmed, 'updates `')) {
        const [named, rest] = cut(trimmed.slice('updates `'.length), '`');
        return { named, rest };
    }
    if (!starts(trimmed, 'bumps ') || starts(trimmed, 'bumps the ')) {
        return undefined;
    }
    const { named, rest } = bumpsNamed(trimmed.slice('bumps '.length));
    return rest.endsWith('.') ? { named, rest: rest.slice(0, -1) } : undefined;
}

/**
 * The package `after`, a sentence after its `Bumps `, names, as a link, in backticks or bare. A
 * name that nothing closes has no rest, which ends in no stop.
 */
function bumpsNamed(after: string): Named {
    if (after.startsWith('[')) {
        const [named, link] = cut(after.slice(1), '](');
        return { named, rest: cut(link, ')')[1] };
    }
    if (after.startsWith('`')) {
        const [named, rest] = cut(after.slice(1), '`');
        return { named, rest };
    }
    const [named, rest] = cut(after, ' ');
    return { named, rest: ` ${rest}` };
}

/** The entries of the block, up to its closing `...` line or the first line that is none of its. */
function block(next: () => string | undefined): Entry[] {
    const entries: Entry[] = [];
    for (let line = next(); line !== undefined; line = next()) {
        const opens = line.startsWith('- ');
        if (!opens && !line.startsWith(' ')) {
            break;
        }
        if (opens) {
            if (entries.length >= MOST_UPDATES) {
                break;
            }
            entries.push({
                name: '',
                version: undefined,
                dependencyType: undefined,
                updateType: undefined,
                group: undefined,
                used: false,
            });
        }
        const entry = entries.at(-1);
        if (entry === undefined) {
            break;
        }
        filled(entry, opens ? line.slice(2) : trimmedWhiteStart(line));
    }
    return entries.filter((entry) => entry.name !== '');
}

/** `entry` with what `field`, a line of the block without its indent, says of it, where it is read. */
function filled(entry: Entry, field: string): void {
    const colon = field.indexOf(':');
    if (colon === -1) {
        return;
    }
    const written = unquoted(trimmedWhite(field.slice(colon + 1)));
    if (longerThan(written, MOST_FIELD_BYTES)) {
        return;
    }
    const value = written === '' ? undefined : written;
    switch (field.slice(0, colon)) {
        case 'dependency-name':
            entry.name = value ?? '';
            break;
        case 'dependency-version':
            entry.version = value;
            break;
        case 'dependency-type':
            entry.dependencyType = value;
            break;
        case 'update-type':
            entry.updateType = value;
            break;
        case 'dependency-group':
            entry.group = value;
            break;
        default:
    }
}

/** `value` without the quotes YAML may put around it. */
function unquoted(value: string): string {
    for (const quote of ['"', "'"]) {
        if (value.length >= 2 && value.startsWith(quote) && value.endsWith(quote)) {
            return value.slice(1, -1);
        }
    }
    return value;
}
