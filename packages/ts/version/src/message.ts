// What a dependency bot's commit message proposes, read as the Rust crate `lunarlight-version`
// reads it, whose `message` module says why each rule is as it is: the packages in the text of the
// body and in the `updated-dependencies:` block Dependabot appends, and which of the two says it.

import {
    longerThan,
    trimmedWhite,
    trimmedWhiteEnd,
    trimmedWhiteStart,
} from '@nightworksio/lunarlight-bytes';

import {
    type Bump,
    collapsed,
    find,
    namedPackage,
    opened,
    readBump,
    starts,
    version,
} from './bump.ts';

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

/** The most a group's title is read to declare: what a `u32` holds, as the crate reads it. */
const MOST_DECLARED = 4_294_967_295;

/** Which part of a message says a package moves. */
export type Evidence = 'text' | 'metadata' | 'both' | 'text_over_metadata';

/** One package a message bumps. */
export interface Update {
    /**
     * The package and its versions. Where only the block names the package, `from` is undefined,
     * and so is `to` where the block says no version that reads; both are undefined where only a
     * sentence of the text that does not read names it. The package is kept rather than left out, so
     * that a caller judging what moves sees it.
     */
    readonly bump: Bump;
    /** The block's `dependency-type`. */
    readonly dependencyType: string | undefined;
    /** The block's `update-type`, as the block writes it; {@link semverStep} reads it. */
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
    /**
     * The number of updates the message says there are, held to a `u32`: the greatest of the
     * subject's and of each line of the body that counts a group's (`Bumps the x group with 2
     * updates`).
     */
    readonly declared: number | undefined;
    /**
     * The packages the text names, then the title's where the text does not say it, those only the
     * block names, and those of the text's sentences that do not read. A package may be missing from
     * it: ask {@link bumpsComplete} before judging the message by it.
     */
    readonly updates: readonly Update[];
    /**
     * How many entries of the block and sentences of the text name a package `updates` does not
     * hold: an entry with no name, an entry or a sentence whose name is no package's, a second name
     * in one entry, a name outside every entry, a package only a line in no sentence's form names,
     * and every entry, sentence or title past {@link MOST_UPDATES}. Each entry, each line and each
     * package so named counts once.
     */
    readonly leftOut: number;
}

/** The step of a move the block's `update-type` names, as the crate's `Step` names it. */
export type SemverStep = 'major' | 'minor' | 'patch';

/**
 * Whether `bumps` holds every package its message names: nothing is left out, and the title and
 * the group's lines of the body declare no more updates than are kept. A caller that judges every
 * package a message bumps refuses one that is not, rather than judge it by the packages it could
 * read.
 */
export function bumpsComplete(bumps: Bumps): boolean {
    // Dependabot counts a group's updates by the packages' names, each once however many
    // directories it moves in, so a duplicate cannot stand in for a package that is missing.
    // A name counts once however it is spelled, in any case and with `-`, `_` or `.` alike.
    const packages = new Set(bumps.updates.map(({ bump }) => folded(bump.package)));
    return bumps.leftOut === 0 && (bumps.declared ?? 0) <= packages.size;
}

/**
 * `name` as one name however a registry lets it be spelled: in lower case, and each run of `-`, `_`
 * and `.` as one `-`, as PyPI reads a name. Two packages that fold alike count once too, which can
 * only make a message less complete.
 */
function folded(name: string): string {
    return name.toLowerCase().replaceAll(/[-_.]+/g, '-');
}

/**
 * Whether `key`, what goes before a field's colon, is `dependency-name` as YAML may write it: quoted,
 * with white space around it, or in another case. A name is the one field that, missed, hides a
 * package.
 */
function isNameKey(key: string): boolean {
    const bare = unquoted(trimmedWhite(trimmedWhite(key).replace(/^-+/, '')));
    return bare.replaceAll(/[A-Z]/g, (letter) => letter.toLowerCase()) === 'dependency-name';
}

/** Whether `line`, outside a block, is a block's `dependency-name` field, with or without its `-`. */
function namesAPackage(line: string): boolean {
    const colon = line.indexOf(':');
    return colon !== -1 && isNameKey(line.slice(0, colon));
}

/** The `update-type` the block writes for each step it names. */
const SEMVER_STEPS: ReadonlyMap<string, SemverStep> = new Map([
    ['version-update:semver-major', 'major'],
    ['version-update:semver-minor', 'minor'],
    ['version-update:semver-patch', 'patch'],
]);

/**
 * The step `update`'s `update-type` names, from Dependabot's `version-update:semver-major`,
 * `-minor` and `-patch`, and `undefined` where the block says no type or one of no step. It is what
 * the bot says of the move; {@link bumpSize} reads it from the versions where both are known.
 */
export function semverStep(update: Update): SemverStep | undefined {
    return update.updateType === undefined ? undefined : SEMVER_STEPS.get(update.updateType);
}

/** What the block says of one package. */
interface Entry {
    name: string;
    version: string | undefined;
    dependencyType: string | undefined;
    updateType: string | undefined;
    group: string | undefined;
    /** Whether a `dependency-name` has been read, so that a second one is counted. */
    named: boolean;
    used: boolean;
}

/** An entry the block is still reading, which has no name until a `dependency-name` gives one. */
type Open = Omit<Entry, 'name'> & { name: string | undefined };

/** What the subject of a message is. */
type Subject = { readonly kind: 'single'; readonly bump: Bump } | Group | { readonly kind: 'list' };

/** The group a subject names, and how many updates it says it holds. */
interface Group {
    readonly kind: 'group';
    readonly group: string;
    readonly declared: number | undefined;
}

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
    const { texts, unread, entries, leftOut: notKept, declared, named: listed } = bodyOf(body);
    let leftOut = notKept;
    const read = subjectOf(subject, texts, unread, entries);
    if (read === undefined) {
        return undefined;
    }
    // The title is an update of its own unless the text says the same move: a title that names
    // another package, or the same one to another version, is not passed over for the body's milder
    // one.
    if (read.kind === 'single' && !texts.some((text) => saidBy(read.bump, text))) {
        leftOut += kept(texts, read.bump);
    }
    const updates = texts.map((bump) => merged(bump, entries));
    for (const entry of entries.filter((left) => !left.used)) {
        const to = entry.version === undefined ? undefined : version(entry.version, false);
        leftOut += kept(updates, {
            bump: { package: entry.name, from: undefined, to },
            dependencyType: entry.dependencyType,
            updateType: entry.updateType,
            group: entry.group,
            evidence: 'metadata',
        });
    }
    // A sentence that does not read is kept beside what else names its package, as it may be the
    // same package in another directory.
    for (const named of unread) {
        leftOut += kept(updates, {
            bump: { package: named, from: undefined, to: undefined },
            dependencyType: undefined,
            updateType: undefined,
            group: undefined,
            evidence: 'text',
        });
    }
    const held = new Set(updates.map(({ bump }) => folded(bump.package)));
    leftOut += [...listed].filter((name) => !held.has(name)).length;
    // A message of which nothing is kept is none, whatever it leaves out, so that a caller that lets
    // through what it reads lets nothing through it could not read.
    if (updates.length === 0) {
        return undefined;
    }
    return {
        group: read.kind === 'group' ? read.group : undefined,
        declared: greatest(read.kind === 'group' ? read.declared : undefined, declared),
        updates,
        leftOut,
    };
}

/** What the lines after the subject say. */
interface Body {
    /** The bumps of the text, each once. */
    readonly texts: Bump[];
    /** The packages of the text's sentences that do not read, each once. */
    readonly unread: readonly string[];
    /** The entries of every block, in order. */
    readonly entries: Entry[];
    /** The sentences and entries that name a package neither holds. */
    readonly leftOut: number;
    /** The greatest number of updates a group's line says there are. */
    readonly declared: number | undefined;
    /** The packages the lines that are no sentence name, each as {@link folded} writes it. */
    readonly named: ReadonlySet<string>;
}

/** The bumps of the lines after the subject, each once, and the entries of every block. */
function bodyOf(lines: readonly string[]): Body {
    const texts: Bump[] = [];
    const unread: string[] = [];
    const entries: Entry[] = [];
    let leftOut = 0;
    let declared: number | undefined;
    const named = new Set<string>();
    // Whether the line before is one of a `Bumps` sentence that goes on, as a message whose lines
    // are wrapped writes it.
    let goesOn = false;
    let at = 0;
    const next = (): string | undefined => lines[at++];
    for (let line = next(); line !== undefined; line = next()) {
        const names = namedBy(line, goesOn);
        goesOn = isWrapped(line, goesOn);
        if (opensBlock(line, lines[at])) {
            const read = block(lines, at + 1, entries);
            at = read.at;
            leftOut += read.leftOut;
            continue;
        }
        const said = sentence(line);
        // A block's name outside every block, after a line that ended one early (a blank, a
        // comment, a tab, a lone `-`), is a package no entry holds.
        if (said === undefined && namesAPackage(line)) {
            leftOut += 1;
            continue;
        }
        if (said === undefined || (said.kind === 'unread' && names.length > 1)) {
            declared = greatest(declared, declaredBy(line));
            for (const name of names) {
                named.add(folded(name));
            }
            continue;
        }
        if (said.kind === 'unread') {
            leftOut += unreadKept(said.named, unread);
            continue;
        }
        const { bump } = said;
        if (!texts.some((text) => sameBump(text, bump))) {
            leftOut += kept(texts, bump);
        }
    }
    return { texts, unread, entries, leftOut, declared, named };
}

/** Whether `line`, and `after` below it, open a block of metadata. */
function opensBlock(line: string, after: string | undefined): boolean {
    return (
        trimmedWhiteEnd(line) === '---' &&
        after !== undefined &&
        trimmedWhiteEnd(after) === 'updated-dependencies:'
    );
}

/**
 * Whether a `Bumps` sentence goes on after `line`: one that starts in it, or in a line before it
 * where `goesOn`, and has not come to its stop.
 */
function isWrapped(line: string, goesOn: boolean): boolean {
    return (
        !trimmedWhiteEnd(line).endsWith('.') &&
        (starts(line, 'bumps ') || (goesOn && continues(line)))
    );
}

/**
 * Whether `line` goes on with the sentence of the line before it: one that is not blank and opens
 * no item of a list and no sentence of its own.
 */
function continues(line: string): boolean {
    return trimmedWhite(line) !== '' && !line.startsWith('- ') && !starts(line, 'updates ');
}

/**
 * The packages `line` names where it is no sentence of one update, so that one no sentence and no
 * entry says is not passed over without a word: the links of a `Bumps` line, which a group's and
 * that of packages updated together list, of a line such a one goes on in, where `goesOn`, and of
 * `Updates the requirements on`; the first link of a table's row; and the name of a sentence its
 * stop or its closing backtick is missing from.
 */
function namedBy(line: string, goesOn: boolean): readonly string[] {
    const links = line
        .split('](')
        .slice(0, -1)
        .filter((part) => part.includes('['))
        .map((part) => part.slice(part.lastIndexOf('[') + 1));
    if (line.startsWith('| [')) {
        return links.slice(0, 1);
    }
    const bumps = starts(line, 'bumps ');
    if (bumps || (goesOn && continues(line)) || starts(line, 'updates the requirements on ')) {
        if (links.length > 0 || !bumps || starts(line, 'bumps the ')) {
            return links;
        }
    } else if (!starts(line, 'updates `')) {
        return [];
    }
    const words = line.split(' ');
    return words[2] === 'from' || words[2] === 'to'
        ? words.slice(1, 2).map((name) => name.split('`').find((part) => part !== '') ?? name)
        : [];
}

/** The greater of two counts, of which either may be none. */
function greatest(one: number | undefined, two: number | undefined): number | undefined {
    return one === undefined ? two : Math.max(one, two ?? one);
}

/**
 * The number of updates `line` of the body says a group holds, as `Bumps the x group with 2
 * updates: …` does, with the packages after it or the directory between, whatever the group is
 * called.
 */
function declaredBy(line: string): number | undefined {
    const rest = line.slice('bumps the '.length);
    return starts(line, 'bumps the ') && find(rest, ' group') !== undefined
        ? countOf(rest)
        : undefined;
}

/**
 * `named`, the name of a sentence that does not read, put after `unread` where it is a package's,
 * not there already, and there is room, and the number it leaves out, one or none.
 */
function unreadKept(named: string, unread: string[]): number {
    if (!namedPackage(named) || longerThan(named, MOST_FIELD_BYTES)) {
        return 1;
    }
    return unread.includes(named) ? 0 : kept(unread, named);
}

/**
 * Puts `item` after `into` while it holds fewer than {@link MOST_UPDATES}, so that no list grows
 * past the bound, and the number it leaves out, one or none, so that nothing past it goes unsaid.
 */
function kept<T>(into: T[], item: T): number {
    if (into.length < MOST_UPDATES) {
        into.push(item);
        return 0;
    }
    return 1;
}

/**
 * Whether `text`, a bump the body says, says the move of `title`, the subject's: the same package to
 * the same version, from the same one where both say where from.
 */
function saidBy(title: Bump, text: Bump): boolean {
    return (
        text.package === title.package &&
        text.to === title.to &&
        (title.from === undefined || text.from === undefined || text.from === title.from)
    );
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

/**
 * What a subject may say after the packages it names, which is only where they move: ` in /web`,
 * ` in the x group` with ` across 2 directories` after it or not, or the first and then the second.
 * Any other may name a package, a version or a count, which would be passed over without a word.
 */
const TAIL = /^(?: in \/[^ ]*)?(?: in the [^ ]+ group(?: across \d+ director(?:y|ies))?)?$/i;

/** What the subject is, where it is a bot's and the body agrees with it. */
function subjectOf(
    subject: string,
    texts: readonly Bump[],
    unread: readonly string[],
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
    // A forge puts ` (#12)` after the title of a pull request it squashes into one commit.
    const said = rest.replace(/ \(#\d+\)$/, '');
    const end = find(said, ' in ') ?? said.length;
    if (!TAIL.test(said.slice(end))) {
        return undefined;
    }
    const names = said
        .slice(0, end)
        .split(', ')
        .flatMap((part) => part.split(' and '));
    const inText = texts.map((bump) => bump.package);
    const inBlock = entries.map((entry) => entry.name);
    // One package alone, as Dependabot titles a group of one update, says less of whose subject it
    // is than a list does, so the text and the block both name it.
    const agreed =
        names.length === 1
            ? names.every((name) => inText.includes(name) && inBlock.includes(name))
            : names.every((name) => inText.includes(name) || inBlock.includes(name));
    // A sentence that does not read names its package all the same, so one the subject does not
    // name is another package.
    const everyone = [...inText, ...inBlock, ...unread].every((name) => names.includes(name));
    return agreed && everyone ? { kind: 'list' } : undefined;
}

/**
 * The group `rest`, what follows `Bump the ` in a subject, names, and how many updates it says it
 * holds. `undefined` where it names no group, or one of two words.
 */
function groupOf(rest: string): Group | undefined {
    const end = find(rest, ' group');
    if (end === undefined) {
        return undefined;
    }
    const group = rest.slice(0, end);
    if (group === '' || group.includes(' ')) {
        return undefined;
    }
    return { kind: 'group', group, declared: countOf(rest) };
}

/** The number of updates `rest`, what follows a group's `the `, says the group holds. */
function countOf(rest: string): number | undefined {
    const withAt = find(rest, ' with ');
    const count =
        withAt === undefined ? undefined : rest.slice(withAt + ' with '.length).split(' ')[0];
    // A count past what a `u32` holds is held to it: no message holds that many updates, so one that
    // says more is one whose updates are not all kept, rather than one that declares none.
    return count !== undefined && /^\+?\d+$/.test(count)
        ? Math.min(Number(count), MOST_DECLARED)
        : undefined;
}

/** What a line of the body in a sentence's form says. */
type Said =
    | { readonly kind: 'read'; readonly bump: Bump }
    | { readonly kind: 'unread'; readonly named: string };

/**
 * What a line of the body says in a single update's sentence or a group's line: the update, or the
 * name of a sentence in that form that does not read, so that its package is not passed over
 * without a word. `undefined` for a line in neither form.
 */
function sentence(line: string): Said | undefined {
    const said = sentenceParts(trimmedWhiteEnd(line));
    if (said === undefined) {
        return undefined;
    }
    const bump = moved(said);
    return bump === undefined ? { kind: 'unread', named: said.named } : { kind: 'read', bump };
}

/**
 * The bump of a sentence that names `named` and says `rest` after it, where both read: a package's
 * name and ` from <from> to <to>` or ` to <to>` within their bytes.
 */
function moved({ named, rest }: Named): Bump | undefined {
    if (
        !namedPackage(named) ||
        longerThan(named, MOST_FIELD_BYTES) ||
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
        const after = trimmed.slice('updates `'.length);
        // A name no backtick closes is no sentence's.
        if (!after.includes('`')) {
            return undefined;
        }
        const [named, rest] = cut(after, '`');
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

/**
 * The entries of the block whose lines start at `from`, up to its closing `...` line or the first
 * line that is none of its, put after `entries`, and how many it leaves out: those whose name is no
 * package's, those past {@link MOST_UPDATES}, a second name in one entry, and a name outside every
 * entry. An entry starts at `- `, at the line's start or indented, as YAML writes a list either way.
 * The line that ends the block is left to be read as text, where its closing `...` says nothing. An
 * entry past the bound is read to its end all the same, so that it is counted and the block's lines
 * are not read as text.
 */
function block(lines: readonly string[], from: number, entries: Entry[]): BlockRead {
    let leftOut = 0;
    let open: Open | undefined;
    let at = from;
    for (let line = lines[at]; line !== undefined; line = lines[at]) {
        if (!line.startsWith('- ') && !line.startsWith(' ')) {
            break;
        }
        at += 1;
        const trimmed = trimmedWhiteStart(line);
        const opens = trimmed.startsWith('- ');
        if (opens) {
            leftOut += closed(open, entries);
            open = {
                name: undefined,
                version: undefined,
                dependencyType: undefined,
                updateType: undefined,
                group: undefined,
                named: false,
                used: false,
            };
        }
        leftOut += filled(open, opens ? trimmed.slice(2) : trimmed);
    }
    return { at, leftOut: leftOut + closed(open, entries) };
}

/** Where a block's reading ends, at the line after it, and how many entries it leaves out. */
interface BlockRead {
    readonly at: number;
    readonly leftOut: number;
}

/**
 * `entry`, one the block has read to its end, put after `entries` where its name is a package's and
 * there is room, and the number it leaves out, one or none.
 */
function closed(entry: Open | undefined, entries: Entry[]): number {
    if (entry === undefined) {
        return 0;
    }
    const { name } = entry;
    if (name !== undefined && namedPackage(name) && entries.length < MOST_UPDATES) {
        entries.push({ ...entry, name });
        return 0;
    }
    return 1;
}

/**
 * `entry` with what `field`, a line of the block without its indent, says of it, where it is read,
 * and the number of names it leaves out: a second name in one entry, or a name outside every entry.
 */
function filled(entry: Open | undefined, field: string): number {
    const colon = field.indexOf(':');
    if (colon === -1) {
        return 0;
    }
    const key = field.slice(0, colon);
    const written = unquoted(trimmedWhite(field.slice(colon + 1)));
    if (entry === undefined || isNameKey(key)) {
        return named(entry, key, written);
    }
    if (longerThan(written, MOST_FIELD_BYTES)) {
        return 0;
    }
    const value = written === '' ? undefined : written;
    switch (key) {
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
    return 0;
}

/**
 * `entry` named `written` where `key` is its first `dependency-name`, and the number of names left
 * out: a second one, or one outside every entry. A name past the bytes is kept as none, so that the
 * entry is counted when it closes.
 */
function named(entry: Open | undefined, key: string, written: string): number {
    if (!isNameKey(key)) {
        return 0;
    }
    if (entry === undefined || entry.named) {
        return 1;
    }
    entry.named = true;
    if (!longerThan(written, MOST_FIELD_BYTES)) {
        entry.name = written;
    }
    return 0;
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
