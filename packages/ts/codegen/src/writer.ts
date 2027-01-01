// Lines of code, indented, with doc comments and comments in the form of each language.

import { trimmedEnd } from '@nightworksio/lunarlight-shared';

import { characters, hidden, type Language, shown, spell } from './escape.ts';

/** What one level of indentation is: a number of spaces, from 0 to 255 as in Rust, or one tab. */
export type Indent = number | 'tab';

/**
 * How a level of `language`'s code is indented where nothing else is asked for: four spaces in Rust
 * (rustfmt), PHP (PSR-12), Python (PEP 8), Java and Swift, two in TypeScript, as Prettier writes it,
 * and a tab in Go, as gofmt does.
 */
export function indentOf(language: Language): Indent {
    if (language === 'go') {
        return 'tab';
    }
    return language === 'typescript' ? 2 : 4;
}

/**
 * A file of one language written a line at a time, each at the depth it is opened to, as the Rust
 * crate's `Writer` writes it.
 *
 * The writer indents and comments; the code on each line is the caller's, and is written as it is
 * given. A line ends with `\n` alone, and a line with nothing on it has no indentation either.
 *
 * A doc comment or a comment holds text from anywhere, and nothing in it can end the comment early
 * or hide in it: its lines are split where the text's lines end (at `\n`, `\r\n` or `\r`), the
 * white space at the end of each is dropped, and every character a string literal would escape for
 * being a control or showing as nothing is written as that escape. Rust writes `///` before each
 * line, and `//!` in a module's doc; TypeScript and PHP write a `/**` block, on one line where the
 * text is one, with a `*` before a `/` in the text written with a backslash between them; Python
 * writes a docstring with the backslash, every `"` that follows another, and a `"` that would stand
 * against the closing quotes escaped. Swift writes `///` before each line of any doc, and Go, whose
 * docs are comments, `//`. Java writes a block that is HTML, in which a backslash, which could begin
 * an escape it reads first, a character that shows as nothing and the `/` of what would end the
 * comment are entities. A comment is `//` before each line, `#` in Python, and `?>`
 * in PHP, which would end the PHP code there, is `?\>`. In Python's first two lines a comment that
 * names `coding:` or `coding=` would set the encoding the file is read in (PEP 263), so a space is
 * written before the `:` or `=`. In a comment of Java's a backslash is written as two.
 *
 * A text that holds half of a character, a surrogate without its pair, is refused with a
 * `TypeError`.
 *
 * ```ts
 * new Writer('rust').open('fn main() {').line('go();').close('}').text;
 * // 'fn main() {\n    go();\n}\n'
 * ```
 */
export class Writer {
    readonly #language: Language;
    readonly #level: string;
    #depth = 0;
    #written = '';
    #lines = 0;

    /**
     * A writer of `language`, indenting each level by `indent`, or as {@link indentOf} says.
     *
     * @throws RangeError where `indent` is a number of spaces that is not a whole one from 0 to 255
     */
    constructor(language: Language, indent: Indent = indentOf(language)) {
        if (indent !== 'tab' && !(Number.isInteger(indent) && indent >= 0 && indent <= 255)) {
            throw new RangeError(`an indent is 0 to 255 spaces, not ${String(indent)}`);
        }
        this.#language = language;
        this.#level = indent === 'tab' ? '\t' : ' '.repeat(indent);
    }

    /** Writes `code`, each of its lines at the current depth. */
    line(code: string): this {
        for (const line of lines(code)) {
            this.#push(line);
        }
        return this;
    }

    /** Writes a line with nothing on it. */
    blank(): this {
        this.#push('');
        return this;
    }

    /** Writes `code`, such as `fn main() {`, and indents what follows one level deeper. */
    open(code: string): this {
        return this.line(code).indent();
    }

    /** Indents what follows one level less, and writes `code`, such as `}`. */
    close(code: string): this {
        return this.dedent().line(code);
    }

    /** Indents what follows one level deeper. */
    indent(): this {
        this.#depth++;
        return this;
    }

    /** Indents what follows one level less, and no less than not at all. */
    dedent(): this {
        this.#depth = Math.max(0, this.#depth - 1);
        return this;
    }

    /** How many levels the next line is indented. */
    get depth(): number {
        return this.#depth;
    }

    /** What has been written. */
    get text(): string {
        return this.#written;
    }

    /** Writes `text` as the doc comment of what follows, or in Python, of what it follows. */
    doc(text: string): this {
        return this.#documented(text, '///');
    }

    /**
     * Writes `text` as the doc comment of the module or file it is in: in Rust after `//!`, and in
     * the other languages as {@link Writer.doc} writes it.
     */
    moduleDoc(text: string): this {
        return this.#documented(text, '//!');
    }

    /** Writes `text` as a comment, a line of comment for each of its lines. */
    comment(text: string): this {
        const mark = this.#language === 'python' ? '#' : '//';
        for (const line of lines(text)) {
            const said = this.#shown(line);
            this.#commented(
                mark,
                this.#language === 'php' ? said.replaceAll('?>', String.raw`?\>`) : said,
            );
        }
        return this;
    }

    #documented(text: string, rust: string): this {
        const said = lines(text);
        switch (this.#language) {
            case 'rust':
                this.#lined(said, rust);
                break;
            case 'swift':
                this.#lined(said, '///');
                break;
            case 'go':
                this.#lined(said, '//');
                break;
            case 'typescript':
            case 'php':
                this.#block(said, (line) => this.#shown(line).replaceAll('*/', String.raw`*\/`));
                break;
            case 'java':
                this.#block(said, javadoc);
                break;
            case 'python':
                this.#docstring(said);
                break;
        }
        return this;
    }

    /** Writes each line of `said` as a comment after `mark`. */
    #lined(said: Lines, mark: string): void {
        for (const line of said) {
            this.#commented(mark, this.#shown(line));
        }
    }

    /**
     * Writes the lines `said` as a doc block, on one line where it is one, each as `shown` writes it,
     * which leaves nothing in it that ends the block.
     */
    #block([first, ...more]: Lines, shown: (line: string) => string): void {
        if (more.length === 0) {
            const only = shown(first);
            this.#push(only === '' ? '/** */' : `/** ${only} */`);
            return;
        }
        this.#push('/**');
        for (const line of [first, ...more]) {
            this.#commented(' *', shown(line));
        }
        this.#push(' */');
    }

    /** Writes the lines `said` as Python's docstring, on one line where it is one. */
    #docstring(said: Lines): void {
        const [first, ...more] = said;
        if (more.length === 0) {
            this.#said(`"""${docstring(first, true)}"""`);
            return;
        }
        for (const [at, line] of said.entries()) {
            const written = docstring(line, false);
            this.#said(at === 0 ? `"""${written}` : written);
        }
        this.#push('"""');
    }

    /** `line` of a comment, its white space at the end dropped and each character shown. */
    #shown(line: string): string {
        let said = '';
        for (const [character, point] of characters(trimmedEnd(line, ' \t'))) {
            said += shown(this.#language, character, point);
        }
        return said;
    }

    /** Writes a line of comment: `mark`, and after a space `said`, where it says anything. */
    #commented(mark: string, said: string): void {
        this.#said(said === '' ? mark : `${mark} ${said}`);
    }

    /**
     * Writes `line` of a comment or a doc comment at the current depth. PEP 263 reads a comment on
     * either of Python's first two lines that matches `coding[:=]` as the encoding of the file, so
     * one written there names none. Only Python's comments start with `#`.
     */
    #said(line: string): void {
        if (this.#lines < 2 && /^[ \t]*#/.test(line)) {
            this.#push(line.replaceAll('coding:', 'coding :').replaceAll('coding=', 'coding ='));
        } else {
            this.#push(line);
        }
    }

    /** Writes `line` at the current depth, or an empty line where it is empty. */
    #push(line: string): void {
        if (line !== '') {
            this.#written += this.#level.repeat(this.#depth) + line;
        }
        this.#written += '\n';
        this.#lines++;
    }
}

/**
 * The lines of `text`, each without its end: `\n`, `\r\n` or `\r`. An end at the end of the text
 * ends its last line and starts no other, and a text with nothing in it is one empty line.
 */
export function lines(text: string): Lines {
    // Split parts any text into one piece at least.
    return text.replace(/(?:\r\n|\r|\n)$/, '').split(/\r\n|\r|\n/) as Lines;
}

/** The lines of a text, of which there is one at least. */
type Lines = [string, ...string[]];

/**
 * `line` of a doc comment of Java's, its white space at the end dropped: a backslash and each
 * character a literal would escape for being a control or showing as nothing but the tab are written
 * as HTML's entities, and so is the `/` of what would end the comment.
 */
function javadoc(line: string): string {
    let written = '';
    for (const [character, point] of characters(trimmedEnd(line, ' \t'))) {
        const entity =
            character === '\\' || (character !== '\t' && hidden(character, point, false));
        written += entity ? `&#x${point.toString(16)};` : character;
    }
    return written.replaceAll('*/', '*&#x2f;');
}

/**
 * `line` of a Python docstring, written so that the docstring reads it back: the backslash escaped,
 * as the string is not raw, each `"` that follows another escaped, so that no three close it, and
 * where `last`, a `"` at the end, which would stand against the closing quotes. Every character a
 * literal would escape for being a control or showing as nothing but the tab is written as
 * Python's escape of it.
 */
function docstring(line: string, last: boolean): string {
    const read = [...characters(trimmedEnd(line, ' \t'))];
    let written = '';
    let before: string | undefined;
    for (const [at, [character, point]] of read.entries()) {
        if (character === '\\') {
            written += '\\\\';
        } else if (character === '"' && (before === '"' || (last && at === read.length - 1))) {
            written += String.raw`\"`;
        } else if (character !== '\t' && hidden(character, point, false)) {
            written += spell('python', character, point);
        } else {
            written += character;
        }
        before = character;
    }
    return written;
}
