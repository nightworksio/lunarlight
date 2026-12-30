// Credentials on a command line.

import { anyOf, has, noneOf } from './bytes.ts';
import { position } from './keys.ts';
import { LineReader } from './line.ts';
import { type Range, back, quoted, run } from './scan.ts';
import { isNamed } from './spared.ts';
import {
    type Found,
    SHORTEST_PASSWORD,
    isRandom,
    isReal,
    isSpace,
    isWord,
    named,
    startsSetting,
    word,
} from './values.ts';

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
const isOperator = anyOf(':=>');
const isCommand = noneOf(' \t"\'\\/;|&($`');

/** An argument: where it starts, and where it is between its quotes, if it has any. */
interface Argument {
    readonly start: number;
    readonly inQuotes: Range | undefined;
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

    /** The value of the flag that starts at `at`, where it is one that has a credential. */
    read(at: number): Found | undefined {
        const line = this.line;
        if (isWord(line[at - 1])) {
            return undefined;
        }
        const end = run(line, isFlag, at);
        // A key is compared without its dashes.
        const [key, name] = named(line, [at, end], this.keys) ?? [];
        if (key !== undefined && name !== undefined) {
            const value = this.#named(end);
            return value && !isNamed(this.references, name, line.subarray(...value))
                ? { key, value }
                : undefined;
        }
        const value = this.#unnamed(at, end);
        const password = position(this.keys, 'password');
        return value && password >= 0 ? { key: password, value } : undefined;
    }

    /** The value of a flag that is known for what it takes. */
    #unnamed(at: number, end: number): Range | undefined {
        const attached = at + 2;
        if (LOGINS.includes(word(this.line, [at, end]))) {
            return this.#login(end, end === attached);
        }
        // A flag shorter than that is a dash, which is neither of them.
        if (LOGINS.includes(word(this.line, [at, attached]))) {
            return this.#login(attached, true);
        }
        return has(this.line, '-p', at) ? this.#password(attached, end === attached) : undefined;
    }

    /**
     * The value after a flag that is named for a key and ends at `end`: the word after it, unless it
     * is one that is between two flags in a sentence. It is a value whatever it reads as where a
     * space or a comma is before it, and it is neither an operator (`= x`, `:=`) nor a setting of
     * its own (`id=npmrc,src=.npmrc`), and the line does not read as prose. Elsewhere it is one where
     * it reads as random, or is before a flag.
     */
    #named(end: number): Range | undefined {
        const argument = this.#argument(end);
        if (!argument || argument.start === end) {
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
    #login(end: number, short: boolean): Range | undefined {
        const argument = this.#argument(end);
        const value = argument && (argument.inQuotes ?? this.#word(argument.start));
        if (!value) {
            return undefined;
        }
        const line = this.line;
        const colon = run(line, isNoColon, value[0], value[1]);
        const password: Range = [colon + 1, value[1]];
        // Without a colon, the password starts past where it ends, and is no value.
        return isReal(line, password) &&
            (isRandom(line, password, SHORTEST_PASSWORD) ||
                this.#has(short ? ['curl'] : LOGIN_COMMANDS))
            ? value
            : undefined;
    }

    /**
     * The password after a `-p` that ends at `end`, and is a flag `alone` or has something right
     * after it.
     */
    #password(end: number, alone: boolean): Range | undefined {
        if (!this.#has(['sshpass']) && (alone || !this.#has(DATABASES))) {
            return undefined;
        }
        const argument = this.#argument(end);
        return argument && (argument.inQuotes ?? this.#word(argument.start));
    }

    /**
     * The argument after a flag that ends at `end`. As a command line writes it, and as a list does:
     * `["--password", "…"]`.
     */
    #argument(end: number): Argument | undefined {
        const line = this.line;
        const start = run(line, isBetween, end);
        // At the end of the line, the word there is empty and no value.
        if (has(line, '-', start)) {
            return undefined;
        }
        const quote = back(line, isOpening, start, end);
        return { start, inQuotes: quote > end ? quoted(line, quote) : undefined };
    }

    /** The word that starts at `start`, where it can be a value. */
    #word(start: number): Range | undefined {
        const value: Range = [start, run(this.line, isWord, start)];
        return isReal(this.line, value) ? value : undefined;
    }

    /** Whether the line has one of `commands` in it. It is read once for all of them. */
    #has(commands: readonly string[]): boolean {
        this.#commands ??= commandsIn(this.line);
        return commands.some((command) => this.#commands?.has(command));
    }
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
