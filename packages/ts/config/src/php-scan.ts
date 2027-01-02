// PHP's tokens, as far as a reader that skips what it does not read needs them, as the Rust crate's
// `php` module scans them: where space and comments end, and where a string, a heredoc, a name or an
// expression does. An expression is stepped over, never worked out: its brackets are counted, and a
// string in it is passed whole. The code in a string's `{$…}` is stepped over the same way, a level
// deeper, and no deeper than `PHP_MOST_DEPTH` counts brackets and strings together.

/** How deep arrays, and code within strings within code, may be nested before a file is refused. */
export const MOST_DEPTH = 80;

/**
 * Why a PHP file, or a value to write into one, is refused, by its name in every language. Arrays
 * nested past {@link MOST_DEPTH} are `too_deep`, a bound as in every format.
 */
export type PhpReason = 'php' | 'php_no_array' | 'php_expression';

/** @internal A refusal of a PHP file, at the UTF-16 index `at` of its text: a reason, or its depth. */
export class Refusal extends Error {
    readonly reason: PhpReason | 'too_deep';
    readonly at: number;

    constructor(reason: PhpReason | 'too_deep', at: number) {
        super(reason);
        this.reason = reason;
        this.at = at;
    }
}

/** @internal Where an expression ends: past its last character, and where what ends it is. */
export interface Ended {
    readonly end: number;
    readonly next: number;
}

/** @internal What, besides a `,`, a `;` and a closing bracket, ends an expression. */
export type Stop = 'value' | 'arrow' | 'brace';

/** @internal Whether `character` may be in a name: PHP's `[a-zA-Z0-9_\x80-\xff]`. */
export function named(character: string | undefined): boolean {
    // A character past ASCII is one, as each of its bytes is to PHP.
    return character !== undefined && (character >= '\u0080' || /\w/u.test(character));
}

/** @internal Refuses `open` brackets and strings at `at`, where they are more than PHP's are. */
export function deepest(open: number, at: number): void {
    if (open > MOST_DEPTH) {
        throw new Refusal('too_deep', at);
    }
}

/** The bracket that closes `(`, `[` and `{`. */
const CLOSERS: ReadonlyMap<string, string> = new Map([
    ['(', ')'],
    ['[', ']'],
    ['{', '}'],
]);

/** @internal A PHP text, read a token at a time; `depth` is how many strings the code is within. */
export class Scan {
    readonly text: string;
    readonly depth: number;

    constructor(text: string, depth = 0) {
        this.text = text;
        this.depth = depth;
    }

    starts(at: number, wanted: string): boolean {
        return this.text.startsWith(wanted, at);
    }

    /** The index past the space and the comments at `at`. A `#[` is an attribute, and no comment. */
    space(at: number): number {
        let next = at;
        for (;;) {
            const character = this.text[next];
            if (
                character === ' ' ||
                character === '\t' ||
                character === '\n' ||
                character === '\r'
            ) {
                next += 1;
            } else if (
                (character === '#' && this.text[next + 1] !== '[') ||
                this.starts(next, '//')
            ) {
                next = this.line(next);
            } else if (this.starts(next, '/*')) {
                const end = this.text.indexOf('*/', next + 2);
                if (end === -1) {
                    throw new Refusal('php', next);
                }
                next = end + 2;
            } else {
                return next;
            }
        }
    }

    /** Where the comment of one line at `at` ends: before its line end, or before a `?>`. */
    line(at: number): number {
        const feed = this.text.indexOf('\n', at);
        const end = feed === -1 ? this.text.length : feed;
        const close = this.text.slice(at, end).indexOf('?>');
        return close === -1 ? end : at + close;
    }

    /** The index past the name at `at`, which is where it starts. */
    name(at: number): number {
        let end = at;
        while (named(this.text[end])) {
            end += 1;
        }
        return end;
    }

    /**
     * The index past the one token at `at`, which is no space: a string, a heredoc or a name whole,
     * and any other character alone. The `b` PHP lets stand before a quote is a name of its own here,
     * which ends where the string starts.
     */
    token(at: number): number {
        const character = this.text[at];
        if (character === "'") {
            return this.single(at);
        }
        if (character === '"' || character === '`') {
            return this.double(at, character);
        }
        if (this.starts(at, '<<<')) {
            return this.heredoc(at);
        }
        return named(character) ? this.name(at) : at + 1;
    }

    /** The index past the single-quoted string at `at`. */
    single(at: number): number {
        let next = at + 1;
        for (;;) {
            const character = this.text[next];
            if (character === undefined) {
                throw new Refusal('php', at);
            }
            if (character === "'") {
                return next + 1;
            }
            next += character === '\\' ? 2 : 1;
        }
    }

    /**
     * The index past the string at `at`, which `quote` closes and in which PHP works out the code
     * `{$` and `${` open, up to the `}` that closes it.
     */
    double(at: number, quote: string): number {
        if (this.depth >= MOST_DEPTH) {
            throw new Refusal('too_deep', at);
        }
        const within = new Scan(this.text, this.depth + 1);
        let next = at + 1;
        for (;;) {
            const character = this.text[next];
            const after = this.text[next + 1];
            let code: number;
            if (character === undefined) {
                throw new Refusal('php', at);
            } else if (character === '\\') {
                next += 2;
                continue;
            } else if (character === quote) {
                return next + 1;
            } else if (character === '{' && after === '$') {
                // `{$` is code from its `$`, and `${` from after its brace.
                code = next + 1;
            } else if (character === '$' && after === '{') {
                code = next + 2;
            } else {
                next += 1;
                continue;
            }
            const ended = within.expression(code, 'brace');
            if (this.text[ended.next] !== '}') {
                throw new Refusal('php', ended.next);
            }
            next = ended.next + 1;
        }
    }

    /** The index past the heredoc or nowdoc at `at`: past the name that ends it on a line of its own. */
    heredoc(at: number): number {
        let next = at + 3;
        while (this.text[next] === ' ' || this.text[next] === '\t') {
            next += 1;
        }
        const opening = this.text[next];
        const quote = opening === "'" || opening === '"' ? opening : undefined;
        next += quote === undefined ? 0 : 1;
        const end = this.name(next);
        const label = this.text.slice(next, end);
        const closed = quote === undefined || this.text[end] === quote;
        const after = end + (quote === undefined ? 0 : 1);
        const started = this.text[after] === '\n' || this.starts(after, '\r\n');
        const leads = label.length > 0 && !/^\d/u.test(label);
        if (!(closed && started && leads)) {
            throw new Refusal('php', at);
        }
        const past = this.#closing(after + (this.starts(after, '\r\n') ? 2 : 1), label);
        if (past === undefined) {
            throw new Refusal('php', at);
        }
        return past;
    }

    /** Past the first line from `line` on that starts with `label`, after space, as a whole name. */
    #closing(line: number, label: string): number | undefined {
        let start = line;
        while (start < this.text.length) {
            let first = start;
            while (this.text[first] === ' ' || this.text[first] === '\t') {
                first += 1;
            }
            const past = first + label.length;
            if (this.starts(first, label) && !named(this.text[past])) {
                return past;
            }
            const feed = this.text.indexOf('\n', start);
            start = feed === -1 ? this.text.length : feed + 1;
        }
        return undefined;
    }

    /** Where the expression at `at` ends: at a `,`, a `;` or a closing bracket at its own depth. */
    expression(at: number, stop: Stop): Ended {
        const open: string[] = [];
        let next = this.space(at);
        let end = at;
        for (;;) {
            const character = this.text[next];
            if (character === undefined) {
                return { end, next };
            }
            const ends =
                ',;)]}'.includes(character) || (stop === 'arrow' && this.starts(next, '=>'));
            if (open.length === 0 && ends) {
                return { end, next };
            }
            // A `?>` ends the PHP, which no expression goes on past.
            if (this.starts(next, '?>')) {
                throw new Refusal('php', next);
            }
            const closer = CLOSERS.get(character);
            if (closer !== undefined) {
                open.push(closer);
            } else if (')]}'.includes(character) && open.pop() !== character) {
                throw new Refusal('php', next);
            }
            deepest(open.length + this.depth, next);
            end = this.token(next);
            next = this.space(end);
        }
    }
}
