// Credentials on a command line.

import { type Like, anyOf, has, members, noneOf } from './bytes.ts';
import { type Entry, position } from './keys.ts';
import type { Read } from './fields.ts';
import { LineReader } from './line.ts';
import { type Site, hereIn, withheldOf } from './opener.ts';
import { type Range, back, quoted, run } from './scan.ts';
import { isNamed } from './spared.ts';
import {
    SHORTEST_PASSWORD,
    isRandom,
    isReal,
    isSpace,
    isWord,
    named,
    startsSetting,
    word,
} from './values.ts';
import { meets } from './whole.ts';

/** Flags that take a user and a password, `name:password`, in either case. */
export const LOGINS: readonly string[] = ['-u', '--user', '--proxy-user'];

/**
 * Commands that a long flag of `LOGINS` gives a user and a password, `name:password`, whatever the
 * password reads as. A flag of one letter is curl's alone: `rsync -u` and `git push -u` update,
 * `wget -U` names an agent and `ftp -u` uploads.
 */
export const LOGIN_COMMANDS: readonly string[] = [
    'curl',
    'wget',
    'http',
    'https',
    'httpie',
    'ftp',
    'lftp',
    'rsync',
    'git',
    'svn',
];

/** Commands whose `-p` has the password right after it, with no space. */
export const DATABASES: readonly string[] = [
    'mysql',
    'mysqldump',
    'mysqladmin',
    'mysqlimport',
    'mariadb',
    'mariadb-dump',
    'mariadb-admin',
];

/** Words between two flags that a sentence is about. */
export const BETWEEN: readonly string[] = [
    'or',
    'and',
    'with',
    'without',
    'before',
    'after',
    'not',
    'plus',
    'to',
    'from',
];

/**
 * Words that say a line is about its flags, and not a command that uses them: `Use --password to
 * set one`, `The --password flag is required`. There a word after a flag is a value only where it
 * reads as random or is before another flag.
 */
export const PROSE: readonly string[] = ['the', 'use', 'flag', 'flags', 'option', 'options'];

const isFlag = noneOf(' \t"\'\\=,');
const isNoColon = noneOf(':');
const isBetween = anyOf(' \t"\'\\,');
const isOpening = anyOf('"\'\\');
const isGap = anyOf(' \t,');
const isString = anyOf('"\'');
const isLetterOfName = members((byte) => /[A-Za-z0-9-]/.test(String.fromCodePoint(byte)));
const COMMA = 0x2c;
const isOperator = anyOf(':=>');
const isCommand = noneOf(' \t"\'\\/;|&($`]}');
/** What ends a list or an object, and no word: what is glued to one is read as a word of its own. */
const isCloser = anyOf(']}');
/** What a bare word of a shell goes on at: after any other begins another command. */
const isOfCommand = noneOf(';|&');

/** An argument: where it starts, and where it is between its quotes, if it has any. */
interface Argument {
    readonly start: number;
    /** Where it starts with its quote, if it has one. */
    readonly at: number;
    /** Where a shell has it start, at once after a flag of a letter and past the blanks after any. */
    readonly from: number;
    readonly inQuotes: Range | undefined;
}

/**
 * Where the bytes of a line that are `like` that end, from a place among them. A flag may begin
 * within what an earlier one is given (`]-u,]-u,`), and both end at the same place, so that is kept
 * and not looked for again from each.
 */
class Reach {
    readonly #line: Uint8Array;
    readonly #like: Like;
    /** From where it was looked for last, and where that ended. */
    #last: Range = [0, 0];

    constructor(line: Uint8Array, like: Like) {
        this.#line = line;
        this.#like = like;
    }

    from(start: number): number {
        // Past where the last look began and before where it ended.
        if (!meets([this.#last], start, start)) {
            this.#last = [start, run(this.#line, this.#like, start)];
        }
        return this.#last[1];
    }
}

/** What the name of a flag ends with that is given a credential by what the command reads. */
const STDIN = '-stdin';

/** A flag that is known for what it takes: where it ends, and how its value is told. */
interface Login {
    readonly end: number;
    readonly value: (argument: Argument) => Range | undefined;
}

/**
 * The flags of one line.
 *
 * A flag is only read where a word starts, and no further than the word after it. So each word is
 * looked at for itself and for the flag before it.
 */
export class Flags extends LineReader {
    /** The commands that are in the line, once a flag has made them matter. */
    #commands: ReadonlySet<string> | undefined;
    /** The word that a flag was read in last. */
    #read: Range = [0, 0];
    readonly #words: Reach;
    readonly #names: Reach;
    /** What a here-document that is an argument of the line is read by. */
    readonly #site: Site;

    constructor(
        line: Uint8Array,
        keys: readonly Entry[],
        references: readonly Entry[] | undefined,
        { ends, last }: Pick<Site, 'ends' | 'last'>,
    ) {
        super(line, keys, references);
        this.#site = { after: 'flag', ends, last };
        this.#words = new Reach(line, isWord);
        this.#names = new Reach(line, isNoColon);
    }

    /** What the flag says that starts at `at`, where it is one that has a credential. */
    read(at: number): readonly Read[] {
        const line = this.line;
        // A word may have a list end at every byte, and is read for a flag once. An array of a shell
        // begins with its first word right after `=(`.
        const isWithin =
            isWord(line[at - 1]) && !isCloser(line[at - 1]) && !has(line, '=(', at - 2);
        if (meets([this.#read], at, at + 1) || isWithin) {
            return [];
        }
        const end = run(line, isFlag, at);
        this.#read = [at + 1, end];
        // `-ps3cret;sshpass` ends as a key does, and that is the name of the next command: what is
        // glued to the flag is its own all the same, and what the name takes is read as well.
        const isJoined = run(line, isOfCommand, at, end) < end;
        // A key is compared without its dashes.
        const key = named(line, [at, end], this.keys);
        const known = isJoined || !key ? this.#known(at, end) : undefined;
        if (key) {
            return [...(known ? [known] : []), this.#keyed(end, key)];
        }
        return [known ?? this.#input(at, end)];
    }

    /** What the flag says that ends at `end` and is named for a key. */
    #keyed(end: number, [key, name]: readonly [key: number, name: string]): Read {
        return this.#given(key, end, (argument) => {
            const value = this.#named(end, argument);
            return value && !isNamed(this.references, name, this.line.subarray(...value))
                ? value
                : undefined;
        });
    }

    /**
     * What the flag between `at` and `end` says where its command reads a credential:
     * `--password-stdin <<EOF` is given the password by that.
     */
    #input(at: number, end: number): Read {
        const line = this.line;
        const [input] = named(line, [at, end - STDIN.length], this.keys) ?? [];
        if (input !== undefined && has(line, STDIN, end - STDIN.length)) {
            const read = this.#given(input, end, () => undefined);
            return this.#isHere(end) ? read : { found: [] };
        }
        return { found: [] };
    }

    /** What the flag between `at` and `end` says, where it is one that is known for what it takes. */
    #known(at: number, end: number): Read | undefined {
        const password = position(this.keys, 'password');
        const login = this.#unnamed(at, end);
        return login && password >= 0 ? this.#given(password, login.end, login.value) : undefined;
    }

    /**
     * What is said of the argument after a flag for `key` that ends at `end`, whose value `valueOf`
     * tells, where it is no here-document.
     */
    #given(key: number, end: number, valueOf: (argument: Argument) => Range | undefined): Read {
        const argument = this.#argument(end);
        if (!argument) {
            return { found: [] };
        }
        const here = hereIn(this.line, argument.at, this.#site);
        const value = here ? undefined : valueOf(argument);
        const given = value ? [value] : [];
        const withheld = here ? withheldOf(this.line, here) : given;
        return {
            found: withheld.map((value) => ({ key, value })),
            opener: { key, at: argument.from, form: 'flag' },
        };
    }

    /** Whether a here-document is the argument after a flag that ends at `end`. */
    #isHere(end: number): boolean {
        const argument = this.#argument(end);
        return argument !== undefined && hereIn(this.line, argument.at, this.#site) !== undefined;
    }

    /**
     * Where a flag ends that is known for what it takes, and how its value is told, where the line is
     * one it takes that in.
     */
    #unnamed(at: number, end: number): Login | undefined {
        const attached = at + 2;
        if (LOGINS.includes(word(this.line, [at, end]))) {
            return this.#login(end, end === attached);
        }
        // A flag shorter than that is a dash, which is neither of them.
        if (LOGINS.includes(word(this.line, [at, attached]))) {
            return this.#login(attached, true);
        }
        return has(this.line, '-p', at)
            ? this.#password(attached, end === attached && !isOpening(this.line[end]))
            : undefined;
    }

    /**
     * The value of a flag that is named for a key and ends at `end`, in its `argument`: the word,
     * unless it is one that is between two flags in a sentence. It is
     * a value whatever it reads as where a space or a comma is before it, and it is neither an
     * operator (`= x`, `:=`) nor a setting of its own (`id=npmrc,src=.npmrc`), and the line does not
     * read as prose. Elsewhere it is one where it reads as random, or is before a flag.
     */
    #named(end: number, argument: Argument): Range | undefined {
        if (argument.start === end) {
            return undefined;
        }
        if (argument.inQuotes) {
            return argument.inQuotes;
        }
        const line = this.line;
        const value = this.#word(argument.start);
        if (!value) {
            return undefined;
        }
        const isBeforeFlag = has(line, '-', run(line, isSpace, value[1]));
        const isPlain =
            line.subarray(end, argument.start).some(isGap) &&
            !isOperator(line[value[0]]) &&
            !startsSetting(line, value[0]) &&
            !this.#has(PROSE);
        return isRandom(line, value) ||
            (!BETWEEN.includes(word(line, value)) && (isBeforeFlag || isPlain))
            ? value
            : undefined;
    }

    /**
     * The `name:password` after a flag that ends at `end`, and is `short`, of one letter, or a long
     * one.
     */
    #login(end: number, short: boolean): Login | undefined {
        const line = this.line;
        const value = (argument: Argument) => {
            const given = argument.inQuotes ?? this.#word(argument.start);
            if (!given) {
                return undefined;
            }
            const password: Range = [this.#names.from(given[0]) + 1, given[1]];
            // Without a colon in it, the password starts past where it ends, and is no value.
            return isReal(line, password) &&
                (isKnown || isRandom(line, password, SHORTEST_PASSWORD))
                ? given
                : undefined;
        };
        const isKnown = this.#has(short ? ['curl'] : LOGIN_COMMANDS);
        const argument = this.#argument(end);
        return isKnown || (argument && value(argument)) ? { end, value } : undefined;
    }

    /**
     * The password after a `-p` that ends at `end`, and is a flag `alone` or has something right
     * after it.
     */
    #password(end: number, alone: boolean): Login | undefined {
        if (!this.#has(['sshpass']) && (alone || !this.#has(DATABASES))) {
            return undefined;
        }
        return { end, value: ({ inQuotes, start }) => inQuotes ?? this.#word(start) };
    }

    /**
     * The argument after a flag that ends at `end`. As a command line writes it, and as a list does:
     * `["--password", "…"]`.
     */
    #argument(end: number): Argument | undefined {
        const line = this.line;
        const start = run(line, isBetween, end);
        const quote = back(line, isOpening, start, end);
        const next = run(line, isSpace, end);
        // A shell has it start at the quote that is after the flag, whatever is after that.
        const isLetter = has(line, '-', end - 2);
        const isOpened = isOpening(line[next]) && (next > end || isLetter);
        const isEmpty = line[next + 1] === line[next] && isSpace(line[next + 2]);
        // Right after a flag of a letter, and in a string of its own in a list, a dash may begin what
        // is given.
        const isOwn =
            start === end
                ? isLetter
                : isString(line[start - 1]) &&
                  line.subarray(end, start).includes(COMMA) &&
                  !isFlagAt(line, start);
        const isGiven = isOwn || (isOpened && !isEmpty) || this.#readsAsGiven(end, start);
        // Another flag is no argument, and nor is an empty one. At the end of the line, the word there
        // is empty and no value.
        if (has(line, '-', start) && !isGiven) {
            return undefined;
        }
        return quote > end
            ? { start, at: quote, from: isOpened ? next : quote, inQuotes: quoted(line, quote) }
            : { start, at: start, from: isOpened ? next : start, inQuotes: undefined };
    }

    /**
     * Whether the dash at `start` begins what is given to the flag that ends at `end`, and no flag: where
     * that flag is in quotes, this is the next word of a shell, in quotes or not, and it reads as a
     * password. Without quotes `mysql --password -h127.0.0.1` asks for the password.
     */
    #readsAsGiven(end: number, start: number): boolean {
        const line = this.line;
        const closed = run(line, isOpening, end);
        const next = run(line, isSpace, closed);
        return (
            closed > end &&
            next > closed &&
            run(line, isOpening, next) === start &&
            isRandom(line, [start, run(line, isWord, start)], SHORTEST_PASSWORD) &&
            !isFlagAt(line, start) &&
            !isSetFlag(line, start)
        );
    }

    /** The word that starts at `start`, where it can be a value. */
    #word(start: number): Range | undefined {
        const value: Range = [start, this.#words.from(start)];
        return isReal(this.line, value) ? value : undefined;
    }

    /** Whether the line has one of `commands` in it. It is read once for all of them. */
    #has(commands: readonly string[]): boolean {
        this.#commands ??= commandsIn(this.line);
        return commands.some((command) => this.#commands?.has(command));
    }
}

/**
 * Whether the word at `start`, which is a dash, is another flag: one that takes a credential, or
 * `--name`.
 */
function isFlagAt(line: Uint8Array, start: number): boolean {
    const end = run(line, isWord, start);
    const flag = word(line, [start, end]);
    const isLong = has(line, '--', start) && end > start + 2;
    const isNamed = isLong && run(line, isLetterOfName, start) === end;
    return flag === '-p' || LOGINS.includes(flag) || isNamed;
}

/** Whether the word at `start` is a flag with what it is given: `--name=value` or `-I/a/path`. */
function isSetFlag(line: Uint8Array, start: number): boolean {
    const name = run(line, isLetterOfName, start);
    return has(line, '--', start)
        ? has(line, '=', name)
        : name === start + 2 && has(line, '/', name);
}

/** The words of `line` between the bytes no command has, the last one too, which may be nothing. */
function commandsIn(line: Uint8Array): Set<string> {
    const commands = new Set<string>();
    let start = 0;
    for (const [at, byte] of line.entries()) {
        if (!isCommand(byte)) {
            commands.add(word(line, [start, at]));
            start = at + 1;
        }
    }
    commands.add(word(line, [start, line.length]));
    return commands;
}
