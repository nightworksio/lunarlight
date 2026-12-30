// What a dependency bot's pull request proposes, read from its title as the Rust crate
// `lunarlight-version` reads it, whose `title` module says why each rule is as it is.

import { longerThan, lower, smallest } from '@nightworksio/lunarlight-shared';

import type { BumpPattern } from './pattern.ts';

/**
 * The most bytes of a title that is read, in UTF-8: GitHub holds a pull request's title to 256
 * characters, which UTF-8 writes in at most 1024 bytes. A longer text is no bot's title.
 */
export const MOST_TITLE_BYTES = 1024;

/** What follows a title's opening word. */
type Form = 'moved' | 'to' | 'either';

/** The words a bot's title opens with, each read in either case, and the form that follows them. */
const VERBS: readonly (readonly [string, Form])[] = [
    ['bump ', 'moved'],
    ['security upgrade ', 'moved'],
    ['upgrade ', 'moved'],
    ['update ', 'either'],
    ['pin ', 'to'],
];

/** The words before a package's name that are a Renovate manager's topic, not the name. */
const TOPIC_BEFORE = ['dependency ', 'rust crate ', 'module ', 'helm release ', 'terraform '];

/** The words after a package's name that are a Renovate manager's topic, the longer first. */
const TOPIC_AFTER = [' action', ' docker tag', ' docker digest', ' digest', ' orb'];

/** The words Dependabot writes after a package whose versions are requirements. */
const REQUIREMENT = ' requirement';

/** The words before a version that say it is one: Depfu's and pyup's. */
const VERSION_BEFORE = ['latest version ', 'version '];

/** Where a bot's suffix starts after the version a title goes to. */
const SUFFIXES = [' in ', ' (', ' [', ' - '];

/** The change a dependency bot's pull request proposes. */
export interface Bump {
    /** The package, as its registry names it. */
    readonly package: string;
    /** The version it goes from, where the title says. */
    readonly from: string | undefined;
    /**
     * The version it goes to, a requirement, or a digest: every bot's title says, and a
     * {@link BumpPattern} that names no `{to}` does not.
     */
    readonly to: string | undefined;
}

/**
 * The change `title` proposes, where it is a dependency bot's: Dependabot's `Bump serde from 1.0.1
 * to 1.0.2` and `Update rubocop requirement from ~> 0.80 to ~> 0.81`, Renovate's `Update dependency
 * left-pad to v2.0.1` with its topic words left out, Snyk's `Upgrade`, and the `Update` and `Pin`
 * forms of pyup, Scala Steward and Depfu, after any tags, conventional commit type and gitmoji, and
 * before a bot's suffix. `undefined` for any other title, and for one longer than
 * {@link MOST_TITLE_BYTES}; never an error.
 *
 * A configuration's own `patterns` read the title first, the first that reads it naming the bump,
 * so that one can read a title the bots' forms would read another way.
 */
export function readBump(title: string, patterns: readonly BumpPattern[] = []): Bump | undefined {
    for (const pattern of patterns) {
        const read = pattern.read(title);
        if (read !== undefined) {
            return read;
        }
    }
    if (longerThan(title, MOST_TITLE_BYTES)) {
        return undefined;
    }
    const form = opened(collapsed(title));
    if (form === undefined) {
        return undefined;
    }
    const opening = VERBS.find(([verb]) => starts(form, verb));
    if (opening === undefined) {
        return undefined;
    }
    const [verb, shape] = opening;
    const moving = movement(form.slice(verb.length), shape);
    if (moving === undefined) {
        return undefined;
    }
    const { named, from, to } = moving;
    const requirement = ends(named, REQUIREMENT);
    const pkg = requirement ? named.slice(0, -REQUIREMENT.length) : topicLeftOut(named);
    // A collapsed title has no space before its name, nor two together, so a name is never empty:
    // the shortest it is, after the topic's words or the requirement's, is a character.
    if (!namedPackage(pkg)) {
        return undefined;
    }
    const words = VERSION_BEFORE.find((before) => starts(to, before));
    const goes = version(
        suffixLeftOut(words === undefined ? to : to.slice(words.length)),
        requirement,
    );
    const went = from === undefined ? undefined : version(from, requirement);
    if (goes === undefined || (from !== undefined && went === undefined)) {
        return undefined;
    }
    return { package: pkg, from: went, to: goes };
}

/** What a title names and its versions, as written. */
interface Movement {
    readonly named: string;
    readonly from: string | undefined;
    readonly to: string;
}

/**
 * The name and the versions `rest`, a title after its verb, says in a form `shape` allows: `<name>
 * from <version> to <version>` or `<name> to <version>`.
 */
function movement(rest: string, shape: Form): Movement | undefined {
    const fromAt = find(rest, ' from ');
    if (fromAt !== undefined && shape !== 'to') {
        const moved = rest.slice(fromAt + ' from '.length);
        const toAt = find(moved, ' to ');
        return toAt === undefined
            ? undefined
            : {
                  named: rest.slice(0, fromAt),
                  from: moved.slice(0, toAt),
                  to: moved.slice(toAt + ' to '.length),
              };
    }
    if (fromAt === undefined && shape !== 'moved') {
        const toAt = find(rest, ' to ');
        return toAt === undefined
            ? undefined
            : { named: rest.slice(0, toAt), from: undefined, to: rest.slice(toAt + ' to '.length) };
    }
    return undefined;
}

/**
 * `text` as the Rust crate's `split_ascii_whitespace` and a `join(" ")` leave it: its words, each
 * once, between single spaces, and none at either end.
 */
export function collapsed(text: string): string {
    return text
        .split(/[ \t\n\f\r]/)
        .filter((word) => word !== '')
        .join(' ');
}

/**
 * `title`, {@link collapsed}, without the tags, the conventional commit's type and the gitmoji
 * before a bot's form, in any order and as many as there are.
 */
export function opened(title: string): string | undefined {
    let rest = title;
    for (;;) {
        const before = rest.length;
        if (rest.startsWith('[')) {
            const end = rest.indexOf('] ');
            if (end === -1) {
                return undefined;
            }
            rest = rest.slice(end + 2);
        }
        rest = conventional(rest) ?? rest;
        const code = /^:([a-z_]+): /.exec(rest);
        if (code !== null) {
            rest = rest.slice(code[0].length);
        }
        if (rest.startsWith('⬆')) {
            rest = rest.slice(1);
            // A collapsed title has one space at most after the arrow.
            rest = (rest.startsWith('\uFE0F') ? rest.slice(1) : rest).replace(/^ /, '');
        }
        if (rest.length === before) {
            return rest;
        }
    }
}

/** `text` after a conventional commit's type, its scope and its `!`: `chore(deps-dev)!: `. */
function conventional(text: string): string | undefined {
    const typed = /^[A-Za-z]+(?:\([^)]*\))?!?: /.exec(text);
    return typed === null ? undefined : text.slice(typed[0].length);
}

/** A package's name without the words of a Renovate manager's topic. */
function topicLeftOut(named: string): string {
    const before = TOPIC_BEFORE.find((words) => starts(named, words));
    const name = before === undefined ? named : named.slice(before.length);
    const after = TOPIC_AFTER.find((words) => ends(name, words));
    return after === undefined ? name : name.slice(0, name.length - after.length);
}

/** A version without the bot's suffix after it: the least of no place is infinity, which keeps all. */
function suffixLeftOut(to: string): string {
    const at = SUFFIXES.map((suffix) => find(to, suffix)).filter((found) => found !== undefined);
    return to.slice(0, smallest(at));
}

/**
 * Whether `name` is a package's name: one word, with no comma. No registry's name holds a space or a
 * comma, and a list of packages is written with both, so a name that holds one is a list or no name.
 */
export function namedPackage(name: string): boolean {
    return name !== '' && !name.includes(' ') && !name.includes(',');
}

/**
 * `written` as a version, without a `v` before a digit, where it is one a bot writes: with a digit,
 * and no space unless it is a requirement.
 */
export function version(written: string, requirement: boolean): string | undefined {
    const trimmed = written.replace(/^ +|(?<! ) +$/g, '');
    if (!/\d/.test(trimmed) || (!requirement && trimmed.includes(' '))) {
        return undefined;
    }
    return bare(trimmed);
}

/**
 * `written` without a `v` or `V` before a digit, which Renovate writes before every version and
 * Dependabot before none, so that `v2.0.1` and `2.0.1` are one version.
 */
export function bare(written: string): string {
    return /^[vV]\d/.test(written) ? written.slice(1) : written;
}

/** Whether `text` starts with the ASCII `words`, in either case. */
export function starts(text: string, words: string): boolean {
    return lower(text.slice(0, words.length)) === words;
}

/**
 * Whether `text` ends with the ASCII `words`, in either case. A shorter text is sliced from its
 * start, whole, and is never as long as the words.
 */
function ends(text: string, words: string): boolean {
    return lower(text.slice(text.length - words.length)) === words;
}

/** Where the ASCII `words` first stand in `text`, in either case. */
export function find(text: string, words: string): number | undefined {
    const at = lower(text).indexOf(words);
    return at === -1 ? undefined : at;
}
