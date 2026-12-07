// YAML's syntax as tokens, read a character at a time: the scanner of `saphyr-parser` 0.4.1, which
// the Rust crate reads with, written again here so that each text gives the same tokens at the
// same places, its refusals included. Its licence is in `LICENSE-saphyr-parser.txt`.
//
// The scanner is the lexer. YAML's grammar needs some context to cut a text into tokens, an
// indentation and whether a scalar may yet be a key among it, so it is not error-free: the parser
// finds what it does not.

/** A place in a text: the character from 0, the line from 1 and the column from 0. */
export interface Marker {
    readonly index: number;
    readonly line: number;
    readonly col: number;
}

/** Where a token or an event is, from its start to past its end. */
export interface Span {
    readonly start: Marker;
    readonly end: Marker;
}

/** How a scalar is written. */
export type ScalarStyle = 'plain' | 'single' | 'double' | 'literal' | 'folded';

/** What a token is. */
export type TokenType =
    | { readonly kind: 'StreamStart' }
    | { readonly kind: 'StreamEnd' }
    | { readonly kind: 'VersionDirective' }
    | { readonly kind: 'TagDirective'; readonly handle: string; readonly prefix: string }
    | { readonly kind: 'ReservedDirective' }
    | { readonly kind: 'DocumentStart' }
    | { readonly kind: 'DocumentEnd' }
    | { readonly kind: 'ByteOrderMark' }
    | { readonly kind: 'BlockSequenceStart' }
    | { readonly kind: 'BlockMappingStart' }
    | { readonly kind: 'BlockEnd' }
    | { readonly kind: 'FlowSequenceStart' }
    | { readonly kind: 'FlowSequenceEnd' }
    | { readonly kind: 'FlowMappingStart' }
    | { readonly kind: 'FlowMappingEnd' }
    | { readonly kind: 'BlockEntry' }
    | { readonly kind: 'FlowEntry' }
    | { readonly kind: 'Key' }
    | { readonly kind: 'Value' }
    | { readonly kind: 'Alias'; readonly name: string }
    | { readonly kind: 'Anchor'; readonly name: string }
    | { readonly kind: 'Tag'; readonly handle: string; readonly suffix: string }
    | { readonly kind: 'Scalar'; readonly style: ScalarStyle; readonly text: string };

/** A token and where it is. */
export interface Token {
    readonly span: Span;
    readonly type: TokenType;
}

/** Why a text is not YAML, and where the scanner or the parser stopped. */
export class ScanError extends Error {
    readonly mark: Marker;

    constructor(mark: Marker, info: string) {
        super(info);
        this.mark = mark;
    }
}

/** Where a key that is no key is: before the text. */
const ORIGIN: Marker = { index: 0, line: 0, col: 0 };

/**
 * A scalar that may yet be a key: `a` in `a: b` is read before the `:` that makes it one, so its
 * token is held, and a key put in front of it once the `:` comes.
 */
interface SimpleKey {
    /** Whether the token may still be a key. */
    possible: boolean;
    /** Whether the token must be a key, so that its not being one is an error. */
    required: boolean;
    /** The number of the token, counted over those handed out and those held. */
    tokenNumber: number;
    mark: Marker;
}

/**
 * A level of indentation: the one before it, and whether closing it ends a block. A `-` opens a
 * level for its one entry that ends none, or each entry would end the sequence.
 */
interface Indent {
    readonly indent: number;
    readonly needsBlockEnd: boolean;
}

/** Whether a flow sequence may hold a mapping without braces, `[a: b]`, or is inside one. */
type ImplicitMapping = 'possible' | 'inside';

/** Whether tabs are skipped as white space, and what skipping found. */
type SkipTabs = 'yes' | 'no';

interface Skipped {
    readonly tabs: boolean;
    readonly spaces: boolean;
}

const BOM = '\uFEFF';

const isZ = (c: string): boolean => c === '\0';
const isBreak = (c: string): boolean => c === '\n' || c === '\r';
const isBreakz = (c: string): boolean => isBreak(c) || isZ(c);
const isBlank = (c: string): boolean => c === ' ' || c === '\t';
const isBlankOrBreakz = (c: string): boolean => isBlank(c) || isBreakz(c);
const isDigit = (c: string): boolean => c >= '0' && c <= '9';
const isAlpha = (c: string): boolean =>
    isDigit(c) || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c === '_' || c === '-';
const isHex = (c: string): boolean =>
    isDigit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
const isFlow = (c: string): boolean =>
    c === ',' || c === '[' || c === ']' || c === '{' || c === '}';
const isYamlNonBreak = (c: string): boolean => !isBreakz(c) && c !== BOM;
const isYamlNonSpace = (c: string): boolean => isYamlNonBreak(c) && !isBlank(c);
const isAnchorChar = (c: string): boolean => isYamlNonSpace(c) && !isFlow(c);
const isWordChar = (c: string): boolean => isAlpha(c) && c !== '_';
const isUriChar = (c: string): boolean =>
    isWordChar(c) || (c.length === 1 && "#;/?:@&=+$,_.!~*'()[]%".includes(c));
const isTagChar = (c: string): boolean => isUriChar(c) && !isFlow(c) && c !== '!';

/** The value of the hexadecimal digit `c`. */
const asHex = (c: string): number => Number.parseInt(c, 16);

/** How many bytes of UTF-8 the character `c` takes. */
export function utf8Length(c: string): number {
    // A character past the basic plane is two code units, and four bytes.
    const unit = c.charCodeAt(0);
    return c.length > 1 ? 4 : unit < 0x80 ? 1 : unit < 0x800 ? 2 : 3;
}

/**
 * The characters of a text, read as the parser reads a `&str`: each a code point, and an unpaired
 * surrogate U+FFFD, which is what the text's UTF-8 holds in its place. Past the end, a character
 * reads as NUL.
 */
class Input {
    readonly #chars: readonly string[];
    #at = 0;

    constructor(chars: readonly string[]) {
        this.#chars = chars;
    }

    peek(): string {
        return this.#chars[this.#at] ?? '\0';
    }

    peekNth(n: number): string {
        return this.#chars[this.#at + n] ?? '\0';
    }

    /** The next character, or nothing at the end: unlike {@link peek}, NUL is not the end. */
    peekOpt(): string | undefined {
        return this.#chars[this.#at];
    }

    skip(): void {
        this.#at = Math.min(this.#at + 1, this.#chars.length);
    }

    skipN(count: number): void {
        this.#at = Math.min(this.#at + count, this.#chars.length);
    }

    next2Are(c1: string, c2: string): boolean {
        return this.#chars[this.#at] === c1 && this.#chars[this.#at + 1] === c2;
    }

    #next3Are(c: string): boolean {
        return (
            this.#chars[this.#at] === c &&
            this.#chars[this.#at + 1] === c &&
            this.#chars[this.#at + 2] === c
        );
    }

    #endsIndicator(): boolean {
        const fourth = this.#chars[this.#at + 3];
        return fourth === undefined || isBlankOrBreakz(fourth);
    }

    nextIsDocumentIndicator(): boolean {
        return (this.#next3Are('.') || this.#next3Are('-')) && this.#endsIndicator();
    }

    nextIsDocumentStart(): boolean {
        return this.#next3Are('-') && this.#endsIndicator();
    }

    nextIsDocumentEnd(): boolean {
        return this.#next3Are('.') && this.#endsIndicator();
    }

    /**
     * Skips spaces, and tabs where `skipTabs` says, and a comment after them, up to the end of the
     * line. The count is of what it skipped, and the refusal is of a comment with nothing before
     * it to separate it from a token.
     */
    skipWsToEol(skipTabs: SkipTabs): [number, Skipped | string] {
        let spaces = false;
        let tabs = false;
        const start = this.#at;
        for (;;) {
            const c = this.peek();
            if (c === ' ') {
                spaces = true;
            } else if (c === '\t' && skipTabs === 'yes') {
                tabs = true;
            } else {
                break;
            }
            this.#at++;
        }
        let consumed = this.#at - start;
        if (this.peekOpt() === '#') {
            if (!tabs && !spaces) {
                return [consumed, 'comments must be separated from other tokens by whitespace'];
            }
            consumed += this.skipWhileNonBreakz();
        }
        return [consumed, { tabs, spaces }];
    }

    nextCanBePlainScalar(inFlow: boolean): boolean {
        const nc = this.peekNth(1);
        const c = this.peek();
        if (c === ':' && (isBlankOrBreakz(nc) || (inFlow && isFlow(nc)))) {
            return false;
        }
        return c !== BOM && !(inFlow && isFlow(c));
    }

    nextIsBlankOrBreak(): boolean {
        const c = this.peek();
        return isBlank(c) || isBreak(c);
    }

    nextIsBlankOrBreakz(): boolean {
        return isBlankOrBreakz(this.peek());
    }

    nextIsBlank(): boolean {
        return isBlank(this.peek());
    }

    nextIsBreak(): boolean {
        return isBreak(this.peek());
    }

    nextIsBreakz(): boolean {
        return isBreakz(this.peek());
    }

    nextIsZ(): boolean {
        return isZ(this.peek());
    }

    nextIsFlow(): boolean {
        return isFlow(this.peek());
    }

    nextIsDigit(): boolean {
        return isDigit(this.peek());
    }

    skipWhileNonBreakz(): number {
        let count = 0;
        while (isYamlNonBreak(this.peek())) {
            count++;
            this.#at++;
        }
        return count;
    }

    skipWhileBlank(): number {
        let count = 0;
        while (isBlank(this.peek())) {
            count++;
            this.#at++;
        }
        return count;
    }

    /** Takes the letters that follow; the count is of their bytes, which are as many. */
    fetchWhileIsAlpha(): [string, number] {
        let taken = '';
        while (isAlpha(this.peek())) {
            taken += this.peek();
            this.#at++;
        }
        return [taken, taken.length];
    }

    /**
     * Takes what follows up to a space or a line end. The count is of its bytes and not its
     * characters, as the parser's own count is, and a directive's place after it is counted so.
     */
    fetchWhileIsYamlNonSpace(): [string, number] {
        let taken = '';
        let bytes = 0;
        while (isYamlNonSpace(this.peek())) {
            taken += this.peek();
            bytes += utf8Length(this.peek());
            this.#at++;
        }
        return [taken, bytes];
    }
}

/** How a block scalar's last line breaks are kept. */
type Chomping = 'strip' | 'clip' | 'keep';

/** The scanner: the tokens of a text, in order. */
export class Scanner {
    readonly #input: Input;
    #mark: Marker = { index: 0, line: 1, col: 0 };
    /** Tokens read and not yet handed out: one may yet need a key in front of it. */
    readonly #tokens: Token[] = [];
    #streamStartProduced = false;
    /** Where a `:` may follow a key with no space, as JSON writes one: after a quote or a bracket. */
    #adjacentValueAllowedAt = 0;
    #simpleKeyAllowed = true;
    /** The key that may be next at the level the scanner is at: the stream's, or a flow collection's. */
    #simpleKey: SimpleKey = newSimpleKey(ORIGIN);
    /** The keys of the levels the scanner is inside. */
    readonly #outerKeys: SimpleKey[] = [];
    #indent = -1;
    readonly #indents: Indent[] = [];
    #flowLevel = 0;
    /** How many tokens were handed out. */
    #tokensParsed = 0;
    /** Whether all that is on the line so far is white space. */
    #leadingWhitespace = true;
    /** For each flow collection, whether a mapping has started in it. */
    readonly #flowMappingStarted: boolean[] = [];
    /** For each flow collection, whether a mapping without braces may be in it: never in a mapping. */
    readonly #implicitFlowMappingStates: (ImplicitMapping | undefined)[] = [];
    /** Where a comment cut a plain scalar off, which a line that continues it is refused at. */
    #interruptedPlainByComment: Marker | undefined;
    #bufLeadingBreak = '';
    #bufTrailingBreaks = '';
    #bufWhitespaces = '';

    constructor(chars: readonly string[]) {
        this.#input = new Input(chars);
    }

    /**
     * The next token. The parser asks for none past the end of the stream, which is the last one
     * the scanner gives.
     */
    next(): Token {
        const token = this.#fetchMoreTokens();
        this.#tokens.shift();
        this.#tokensParsed++;
        return token;
    }

    /** Every key that may be next, from the outermost level. */
    #simpleKeys(): SimpleKey[] {
        return [...this.#outerKeys, this.#simpleKey];
    }

    #moved(by: number, line = false): void {
        const { index, line: at, col } = this.#mark;
        this.#mark = line
            ? { index: index + by, line: at + 1, col: 0 }
            : { index: index + by, line: at, col: col + by };
    }

    #skipBlank(): void {
        this.#input.skip();
        this.#moved(1);
    }

    #skipNonBlank(): void {
        this.#input.skip();
        this.#moved(1);
        this.#leadingWhitespace = false;
    }

    #skipNNonBlank(count: number): void {
        this.#input.skipN(count);
        this.#moved(count);
        this.#leadingWhitespace = false;
    }

    #skipNl(): void {
        this.#input.skip();
        this.#moved(1, true);
        this.#leadingWhitespace = true;
    }

    #skipLinebreak(): void {
        if (this.#input.next2Are('\r', '\n')) {
            this.#skipBlank();
            this.#skipNl();
        } else if (this.#input.nextIsBreak()) {
            this.#skipNl();
        }
    }

    #skipBreak(): void {
        if (this.#input.peek() === '\r' && this.#input.peekNth(1) === '\n') {
            this.#skipBlank();
        }
        this.#skipNl();
    }

    #push(span: Span, type: TokenType): void {
        this.#tokens.push({ span, type });
    }

    #fetchNextToken(): void {
        if (!this.#streamStartProduced) {
            this.#fetchStreamStart();
            return;
        }
        this.#skipToNextToken();
        this.#staleSimpleKeys();
        this.#unrollIndent(this.#mark.col);
        const input = this.#input;
        if (input.nextIsZ()) {
            if (input.peekOpt() === '\0') {
                throw new ScanError(this.#mark, 'found unprintable character');
            }
            this.#fetchStreamEnd();
            return;
        }
        // Only the parser knows whether a byte order mark at the start of a line is between
        // documents. Anywhere else, it is inside one.
        if (input.peek() === BOM) {
            if (this.#mark.col === 0 && this.#flowLevel === 0) {
                this.#fetchByteOrderMark();
                return;
            }
            throw new ScanError(this.#mark, 'a byte order mark must not appear inside a document');
        }
        if (this.#mark.col === 0) {
            if (input.peek() === '%') {
                this.#fetchDirective();
                return;
            }
            if (input.nextIsDocumentStart()) {
                this.#fetchDocumentIndicator({ kind: 'DocumentStart' });
                return;
            }
            if (input.nextIsDocumentEnd()) {
                this.#fetchDocumentIndicator({ kind: 'DocumentEnd' });
                this.#skipWsToEol('yes');
                if (!input.nextIsBreakz()) {
                    throw new ScanError(this.#mark, 'invalid content after document end marker');
                }
                return;
            }
        }
        if (this.#mark.col < this.#indent) {
            throw new ScanError(this.#mark, 'invalid indentation');
        }
        const c = input.peek();
        const nc = input.peekNth(1);
        const ends = isBlankOrBreakz(nc);
        if (c === '[') {
            this.#fetchFlowCollectionStart({ kind: 'FlowSequenceStart' });
        } else if (c === '{') {
            this.#fetchFlowCollectionStart({ kind: 'FlowMappingStart' });
        } else if (c === ']') {
            this.#fetchFlowCollectionEnd({ kind: 'FlowSequenceEnd' });
        } else if (c === '}') {
            this.#fetchFlowCollectionEnd({ kind: 'FlowMappingEnd' });
        } else if (c === ',') {
            this.#fetchFlowEntry();
        } else if (c === '-' && ends) {
            this.#fetchBlockEntry();
        } else if (c === '?' && ends) {
            this.#fetchKey();
        } else if (c === ':' && ends) {
            this.#fetchValue();
        } else if (
            c === ':' &&
            this.#flowLevel > 0 &&
            (isFlow(nc) || this.#mark.index === this.#adjacentValueAllowedAt)
        ) {
            this.#fetchFlowValue();
        } else if (c === '*' || c === '&') {
            this.#fetchAnchor(c === '*');
        } else if (c === '!') {
            this.#fetchTag();
        } else if ((c === '|' || c === '>') && this.#flowLevel === 0) {
            this.#fetchBlockScalar(c === '|');
        } else if (c === "'" || c === '"') {
            this.#fetchFlowScalar(c === "'");
        } else if (c === '%' || c === '@' || c === '`') {
            throw new ScanError(this.#mark, `unexpected character: \`${c}'`);
        } else {
            this.#fetchPlainScalar();
        }
    }

    /** Reads on until the first token held can be handed out, and gives it. */
    #fetchMoreTokens(): Token {
        for (;;) {
            const [first] = this.#tokens;
            if (first !== undefined) {
                // A key whose line has ended is staled, and a token that may yet be a key waits.
                this.#staleSimpleKeys();
                const waits = this.#simpleKeys().some(
                    (key) => key.possible && key.tokenNumber === this.#tokensParsed,
                );
                if (!waits) {
                    return first;
                }
            }
            this.#fetchNextToken();
        }
    }

    /** Marks each key whose line has ended, or that is too long, and refuses one that had to be. */
    #staleSimpleKeys(): void {
        for (const key of this.#simpleKeys()) {
            // Outside a flow collection, a simple key is on one line, and short.
            if (
                key.possible &&
                this.#flowLevel === 0 &&
                (key.mark.line < this.#mark.line || key.mark.index + 1024 < this.#mark.index)
            ) {
                if (key.required) {
                    throw new ScanError(this.#mark, "simple key expect ':'");
                }
                key.possible = false;
            }
        }
    }

    /** Skips white space, line ends and comments up to the next token. */
    #skipToNextToken(): void {
        const input = this.#input;
        for (;;) {
            const c = input.peek();
            if (
                c === '\t' &&
                this.#isWithinBlock() &&
                this.#leadingWhitespace &&
                this.#mark.col < this.#indent
            ) {
                // A tab is no indentation: a line that has one there holds nothing else.
                this.#skipWsToEol('yes');
                if (!input.nextIsBreakz()) {
                    throw new ScanError(
                        this.#mark,
                        'tabs disallowed within this context (block indentation)',
                    );
                }
            } else if (c === '\t' || c === ' ') {
                this.#skipBlank();
            } else if (c === '\n' || c === '\r') {
                this.#skipLinebreak();
                if (this.#flowLevel === 0) {
                    this.#simpleKeyAllowed = true;
                }
            } else if (c === '#') {
                this.#moved(input.skipWhileNonBreakz());
            } else {
                break;
            }
        }
        // A plain scalar a comment cut off may not go on, in a block, on the very next line.
        const interrupted = this.#interruptedPlainByComment;
        this.#interruptedPlainByComment = undefined;
        if (
            interrupted !== undefined &&
            this.#flowLevel === 0 &&
            this.#mark.line === interrupted.line + 1 &&
            this.#mark.col > this.#indent &&
            !input.nextIsZ() &&
            !input.nextIsDocumentIndicator() &&
            input.nextCanBePlainScalar(false)
        ) {
            throw new ScanError(interrupted, 'comment intercepting the multiline text');
        }
    }

    /** Skips spaces, line ends and comments, of which there must be one before what follows. */
    #skipYamlWhitespace(): void {
        let needWhitespace = true;
        const input = this.#input;
        for (;;) {
            const c = input.peek();
            if (c === ' ') {
                this.#skipBlank();
                needWhitespace = false;
            } else if (c === '\n' || c === '\r') {
                // Only a key in a block is followed by white space read here.
                this.#skipLinebreak();
                this.#simpleKeyAllowed = true;
                needWhitespace = false;
            } else if (c === '#') {
                this.#moved(input.skipWhileNonBreakz());
            } else {
                break;
            }
        }
        if (needWhitespace && input.peekOpt() !== undefined) {
            throw new ScanError(this.#mark, 'expected whitespace');
        }
    }

    #skipWsToEol(skipTabs: SkipTabs): Skipped {
        const [count, result] = this.#input.skipWsToEol(skipTabs);
        this.#moved(count);
        // Skipping stops at a byte order mark. Unless it starts the line, it is inside a document.
        if (this.#mark.col > 0 && this.#input.peek() === BOM) {
            throw new ScanError(this.#mark, 'a byte order mark must not appear inside a document');
        }
        if (typeof result === 'string') {
            throw new ScanError(this.#mark, result);
        }
        return result;
    }

    #fetchStreamStart(): void {
        this.#indent = -1;
        this.#streamStartProduced = true;
        this.#simpleKeyAllowed = true;
        this.#push({ start: this.#mark, end: this.#mark }, { kind: 'StreamStart' });
        this.#simpleKey = newSimpleKey(ORIGIN);
    }

    #fetchStreamEnd(): void {
        if (this.#mark.col !== 0) {
            this.#mark = { index: this.#mark.index, line: this.#mark.line + 1, col: 0 };
        }
        // No more context will come: a key that had to be one is an error, and every other is not.
        for (const key of this.#simpleKeys()) {
            if (key.required && key.possible) {
                throw new ScanError(this.#mark, 'simple key expected');
            }
            key.possible = false;
        }
        this.#unrollIndent(-1);
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#push({ start: this.#mark, end: this.#mark }, { kind: 'StreamEnd' });
    }

    #fetchDirective(): void {
        this.#unrollIndent(-1);
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#tokens.push(this.#scanDirective());
    }

    #scanDirective(): Token {
        const start = this.#mark;
        this.#skipNonBlank();
        const name = this.#scanDirectiveName();
        let token: Token;
        if (name === 'YAML') {
            token = this.#scanVersionDirectiveValue(start);
        } else if (name === 'TAG') {
            token = this.#scanTagDirectiveValue(start);
        } else {
            const input = this.#input;
            while (input.nextIsBlank()) {
                this.#moved(input.skipWhileBlank());
                if (!isBlankOrBreakz(input.peek())) {
                    this.#moved(input.fetchWhileIsYamlNonSpace()[1]);
                }
            }
            token = { span: { start, end: this.#mark }, type: { kind: 'ReservedDirective' } };
        }
        this.#skipWsToEol('yes');
        if (!this.#input.nextIsBreakz()) {
            throw new ScanError(
                start,
                'while scanning a directive, did not find expected comment or line break',
            );
        }
        this.#skipLinebreak();
        return token;
    }

    #scanVersionDirectiveValue(mark: Marker): Token {
        this.#moved(this.#input.skipWhileBlank());
        this.#scanVersionDirectiveNumber(mark);
        if (this.#input.peek() !== '.') {
            throw new ScanError(
                mark,
                "while scanning a YAML directive, did not find expected digit or '.' character",
            );
        }
        this.#skipNonBlank();
        this.#scanVersionDirectiveNumber(mark);
        return { span: { start: mark, end: this.#mark }, type: { kind: 'VersionDirective' } };
    }

    #scanDirectiveName(): string {
        const start = this.#mark;
        const [name, bytes] = this.#input.fetchWhileIsYamlNonSpace();
        this.#moved(bytes);
        if (name === '') {
            throw new ScanError(
                start,
                'while scanning a directive, could not find expected directive name',
            );
        }
        if (!isBlankOrBreakz(this.#input.peek())) {
            throw new ScanError(
                start,
                'while scanning a directive, found unexpected non-alphabetical character',
            );
        }
        return name;
    }

    #scanVersionDirectiveNumber(mark: Marker): void {
        let length = 0;
        while (isDigit(this.#input.peek())) {
            if (length + 1 > 9) {
                throw new ScanError(
                    mark,
                    'while scanning a YAML directive, found extremely long version number',
                );
            }
            length++;
            this.#skipNonBlank();
        }
        if (length === 0) {
            throw new ScanError(
                mark,
                'while scanning a YAML directive, did not find expected version number',
            );
        }
    }

    #scanTagDirectiveValue(mark: Marker): Token {
        this.#moved(this.#input.skipWhileBlank());
        const handle = this.#scanTagHandle(true, mark);
        this.#moved(this.#input.skipWhileBlank());
        const prefix = this.#scanTagPrefix(mark);
        if (!this.#input.nextIsBlankOrBreakz()) {
            throw new ScanError(
                mark,
                'while scanning TAG, did not find expected whitespace or line break',
            );
        }
        return {
            span: { start: mark, end: this.#mark },
            type: { kind: 'TagDirective', handle, prefix },
        };
    }

    #fetchTag(): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#tokens.push(this.#scanTag());
    }

    #scanTag(): Token {
        const start = this.#mark;
        let handle = '';
        let suffix: string;
        if (this.#input.peekNth(1) === '<') {
            suffix = this.#scanVerbatimTag(start);
        } else {
            // The tag is `!suffix` or `!handle!suffix`.
            handle = this.#scanTagHandle(false, start);
            if (handle.length >= 2 && handle.startsWith('!') && handle.endsWith('!')) {
                suffix = this.#scanTagShorthandSuffix('', start);
            } else {
                suffix = this.#scanTagShorthandSuffix(handle, start);
                handle = '!';
                // The tag `!` alone is the handle `` and the suffix `!`.
                if (suffix === '') {
                    handle = '';
                    suffix = '!';
                }
            }
        }
        if (
            isBlankOrBreakz(this.#input.peek()) ||
            (this.#flowLevel > 0 && this.#input.nextIsFlow())
        ) {
            return {
                span: { start, end: this.#mark },
                type: { kind: 'Tag', handle, suffix },
            };
        }
        throw new ScanError(
            start,
            'while scanning a tag, did not find expected whitespace or line break',
        );
    }

    #scanTagHandle(directive: boolean, mark: Marker): string {
        if (this.#input.peek() !== '!') {
            throw new ScanError(mark, "while scanning a tag, did not find expected '!'");
        }
        this.#skipNonBlank();
        const [letters, bytes] = this.#input.fetchWhileIsAlpha();
        let handle = `!${letters}`;
        this.#moved(bytes);
        if (this.#input.peek() === '!') {
            handle += '!';
            this.#skipNonBlank();
        } else if (directive && handle !== '!') {
            // In a `%TAG` directive a handle is `!`, `!!` or `!name!`.
            throw new ScanError(mark, "while parsing a tag directive, did not find expected '!'");
        }
        return handle;
    }

    /** A tag prefix: local, `!` and URI characters, or global, a tag character and URI ones. */
    #scanTagPrefix(start: Marker): string {
        let prefix = '';
        const input = this.#input;
        if (input.peek() === '!') {
            prefix += '!';
            this.#skipNonBlank();
        } else if (!isTagChar(input.peek())) {
            throw new ScanError(start, 'invalid global tag character');
        } else if (input.peek() === '%') {
            prefix += this.#scanUriEscapes(start);
        } else {
            prefix += input.peek();
            this.#skipNonBlank();
        }
        while (isUriChar(input.peek())) {
            if (input.peek() === '%') {
                prefix += this.#scanUriEscapes(start);
            } else {
                prefix += input.peek();
                this.#skipNonBlank();
            }
        }
        return prefix;
    }

    #scanVerbatimTag(start: Marker): string {
        // `!<`
        this.#skipNonBlank();
        this.#skipNonBlank();
        let tag = '';
        const input = this.#input;
        while (isUriChar(input.peek())) {
            if (input.peek() === '%') {
                tag += this.#scanUriEscapes(start);
            } else {
                tag += input.peek();
                this.#skipNonBlank();
            }
        }
        if (input.peek() !== '>') {
            throw new ScanError(
                start,
                "while scanning a verbatim tag, did not find the expected '>'",
            );
        }
        this.#skipNonBlank();
        return tag;
    }

    #scanTagShorthandSuffix(head: string, mark: Marker): string {
        // The head's bytes count, and its `!` is not copied.
        let length = new TextEncoder().encode(head).length;
        let suffix = length > 1 ? head.slice(1) : '';
        const input = this.#input;
        while (isTagChar(input.peek())) {
            if (input.peek() === '%') {
                suffix += this.#scanUriEscapes(mark);
            } else {
                suffix += input.peek();
                this.#skipNonBlank();
            }
            length++;
        }
        if (length === 0) {
            throw new ScanError(mark, 'while parsing a tag, did not find expected tag URI');
        }
        return suffix;
    }

    /** One character written as the `%` escapes of its UTF-8. */
    #scanUriEscapes(mark: Marker): string {
        let width = 0;
        let code = 0;
        const input = this.#input;
        do {
            const c = input.peekNth(1);
            const nc = input.peekNth(2);
            if (!(input.peek() === '%' && isHex(c) && isHex(nc))) {
                throw new ScanError(mark, 'while parsing a tag, found an invalid escape sequence');
            }
            const byte = asHex(c) * 16 + asHex(nc);
            if (width === 0) {
                width =
                    (byte & 0x80) === 0
                        ? 1
                        : (byte & 0xe0) === 0xc0
                          ? 2
                          : (byte & 0xf0) === 0xe0
                            ? 3
                            : (byte & 0xf8) === 0xf0
                              ? 4
                              : 0;
                if (width === 0) {
                    throw new ScanError(
                        mark,
                        'while parsing a tag, found an incorrect leading UTF-8 byte',
                    );
                }
                code = byte;
            } else {
                if ((byte & 0xc0) !== 0x80) {
                    throw new ScanError(
                        mark,
                        'while parsing a tag, found an incorrect trailing UTF-8 byte',
                    );
                }
                // The bytes are put side by side, as the parser does, not decoded.
                code = code * 256 + byte;
            }
            this.#skipNNonBlank(3);
            width--;
        } while (width > 0);
        if (code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) {
            throw new ScanError(mark, 'while parsing a tag, found an invalid UTF-8 codepoint');
        }
        return String.fromCodePoint(code);
    }

    #fetchAnchor(alias: boolean): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#tokens.push(this.#scanAnchor(alias));
    }

    #scanAnchor(alias: boolean): Token {
        const start = this.#mark;
        this.#skipNonBlank();
        let name = '';
        while (isAnchorChar(this.#input.peek())) {
            name += this.#input.peek();
            this.#skipNonBlank();
        }
        if (name === '') {
            throw new ScanError(
                start,
                'while scanning an anchor or alias, did not find expected alphabetic or numeric character',
            );
        }
        return {
            span: { start, end: this.#mark },
            type: alias ? { kind: 'Alias', name } : { kind: 'Anchor', name },
        };
    }

    #fetchFlowCollectionStart(type: TokenType): void {
        // `[` and `{` may start a simple key.
        this.#saveSimpleKey();
        this.#rollOneColIndent();
        this.#increaseFlowLevel();
        this.#simpleKeyAllowed = true;
        const start = this.#mark;
        this.#skipNonBlank();
        const mapping = type.kind === 'FlowMappingStart';
        this.#flowMappingStarted.push(mapping);
        this.#implicitFlowMappingStates.push(mapping ? undefined : 'possible');
        this.#skipWsToEol('yes');
        this.#push({ start, end: this.#mark }, type);
    }

    #fetchFlowCollectionEnd(type: TokenType): void {
        if (this.#flowLevel === 0) {
            throw new ScanError(this.#mark, 'misplaced bracket');
        }
        this.#removeSimpleKey();
        this.#decreaseFlowLevel();
        this.#simpleKeyAllowed = false;
        if (type.kind === 'FlowSequenceEnd') {
            this.#endImplicitMapping(this.#mark);
        }
        // Each collection has a level of its own, so a mapping inside does not show the pair of a
        // sequence outside it to its comma or its colon.
        this.#implicitFlowMappingStates.pop();
        this.#flowMappingStarted.pop();
        const start = this.#mark;
        this.#skipNonBlank();
        this.#skipWsToEol('yes');
        // A flow collection in a flow mapping may be a key, and its value may follow the `:` at once.
        if (this.#flowLevel > 0) {
            this.#adjacentValueAllowedAt = this.#mark.index;
        }
        this.#push({ start, end: this.#mark }, type);
    }

    #fetchFlowEntry(): void {
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = true;
        this.#endImplicitMapping(this.#mark);
        const start = this.#mark;
        this.#skipNonBlank();
        this.#skipWsToEol('yes');
        this.#push({ start, end: this.#mark }, { kind: 'FlowEntry' });
    }

    #increaseFlowLevel(): void {
        this.#outerKeys.push(this.#simpleKey);
        this.#simpleKey = newSimpleKey(ORIGIN);
        if (this.#flowLevel === 255) {
            throw new ScanError(this.#mark, 'recursion limit exceeded');
        }
        this.#flowLevel++;
    }

    #decreaseFlowLevel(): void {
        this.#flowLevel--;
        // A flow collection ends only inside one, whose level's key is outside it.
        for (const outer of this.#outerKeys.splice(-1)) {
            this.#simpleKey = outer;
        }
    }

    /** A `-`: a block sequence starts where it is indented further, and an entry is read. */
    #fetchBlockEntry(): void {
        if (this.#flowLevel > 0) {
            throw new ScanError(this.#mark, '"-" is only valid inside a block');
        }
        if (!this.#simpleKeyAllowed) {
            throw new ScanError(
                this.#mark,
                'block sequence entries are not allowed in this context',
            );
        }
        // An anchor or a tag alone on a line before an entry at the same column is refused before
        // the entry is read: at that column it was a key that had to be one, and its line ended.
        const mark = this.#mark;
        this.#skipNonBlank();
        this.#rollIndent(mark.col, undefined, { kind: 'BlockSequenceStart' }, mark);
        const foundTabs = this.#skipWsToEol('yes').tabs;
        if (foundTabs && this.#input.peek() === '-' && isBlankOrBreakz(this.#input.peekNth(1))) {
            throw new ScanError(this.#mark, "'-' must be followed by a valid YAML whitespace");
        }
        this.#skipWsToEol('no');
        if (this.#input.nextIsBreak() || this.#input.nextIsFlow()) {
            this.#rollOneColIndent();
        }
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = true;
        this.#push({ start: this.#mark, end: this.#mark }, { kind: 'BlockEntry' });
    }

    #fetchByteOrderMark(): void {
        this.#unrollIndent(-1);
        this.#removeSimpleKey();
        // A byte order mark is no content, and takes no column.
        const mark = this.#mark;
        this.#input.skip();
        this.#mark = { index: mark.index + 1, line: mark.line, col: mark.col };
        this.#simpleKeyAllowed = true;
        this.#push({ start: mark, end: this.#mark }, { kind: 'ByteOrderMark' });
    }

    #fetchDocumentIndicator(type: TokenType): void {
        this.#unrollIndent(-1);
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = false;
        const mark = this.#mark;
        this.#skipNNonBlank(3);
        this.#push({ start: mark, end: this.#mark }, type);
    }

    #fetchBlockScalar(literal: boolean): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = true;
        this.#tokens.push(this.#scanBlockScalar(literal));
    }

    #scanBlockScalar(literal: boolean): Token {
        const start = this.#mark;
        let chomping: Chomping = 'clip';
        let increment = 0;
        let indent = 0;
        let leadingBlank = false;
        const style: ScalarStyle = literal ? 'literal' : 'folded';
        let text = '';
        let leadingBreak = '';
        const trailing = { breaks: '' };
        const input = this.#input;
        const indicator = (): void => {
            if (input.peek() === '0') {
                throw new ScanError(
                    start,
                    'while scanning a block scalar, found an indentation indicator equal to 0',
                );
            }
            increment = Number(input.peek());
            this.#skipNonBlank();
        };

        // `|` or `>`
        this.#skipNonBlank();
        this.#unrollNonBlockIndents();
        if (input.peek() === '+' || input.peek() === '-') {
            chomping = input.peek() === '+' ? 'keep' : 'strip';
            this.#skipNonBlank();
            if (input.nextIsDigit()) {
                indicator();
            }
        } else if (input.nextIsDigit()) {
            indicator();
            if (input.peek() === '+' || input.peek() === '-') {
                chomping = input.peek() === '+' ? 'keep' : 'strip';
                this.#skipNonBlank();
            }
        }
        this.#skipWsToEol('yes');
        if (!input.nextIsBreakz()) {
            throw new ScanError(
                start,
                'while scanning a block scalar, did not find expected comment or line break',
            );
        }
        if (input.nextIsBreak()) {
            this.#skipBreak();
        }
        if (input.peek() === '\t') {
            throw new ScanError(start, 'a block scalar content cannot start with a tab');
        }
        if (increment > 0) {
            indent = this.#indent >= 0 ? this.#indent + increment : increment;
        }
        // The leading line breaks, and the indentation where no indicator gave it.
        if (indent === 0) {
            indent = this.#skipBlockScalarFirstLineIndent(trailing);
        } else {
            this.#skipBlockScalarIndent(indent, trailing);
        }
        // The text ends with no content, as `- |+` does.
        if (input.nextIsZ()) {
            // The line break that ends the header is no content, so with no content line there
            // is nothing to strip or clip. Kept, the breaks after the header stay, and a last
            // line of white space alone is a line.
            const contents =
                chomping !== 'keep'
                    ? ''
                    : trailing.breaks === '' && this.#mark.line > start.line && this.#mark.col > 0
                      ? '\n'
                      : trailing.breaks;
            return {
                span: { start, end: this.#mark },
                type: { kind: 'Scalar', style, text: contents },
            };
        }
        if (this.#mark.col < indent && this.#mark.col > this.#indent) {
            throw new ScanError(this.#mark, 'wrongly indented line in block scalar');
        }
        while (this.#mark.col === indent && isYamlNonBreak(input.peek())) {
            // A document marker ends the scalar, whether it starts another document or not.
            if (indent === 0 && input.nextIsDocumentIndicator()) {
                break;
            }
            // At the first content character of a content line.
            const trailingBlank = input.nextIsBlank();
            if (!literal && leadingBreak !== '' && !leadingBlank && !trailingBlank) {
                text += trailing.breaks;
                if (trailing.breaks === '') {
                    text += ' ';
                }
            } else {
                text += leadingBreak + trailing.breaks;
            }
            leadingBreak = '';
            trailing.breaks = '';
            leadingBlank = input.nextIsBlank();
            while (isYamlNonBreak(input.peek())) {
                text += input.peek();
                this.#skipBlank();
            }
            if (!input.nextIsBreak()) {
                // The end of the text ends the content line as a line break would.
                leadingBreak += '\n';
                break;
            }
            this.#skipBreak();
            leadingBreak += '\n';
            this.#skipBlockScalarIndent(indent, trailing);
            // A last line holding the whole indentation and ended by the end of the text is an
            // empty line.
            if (input.nextIsZ() && this.#mark.col >= Math.max(indent, 1)) {
                trailing.breaks += '\n';
            }
        }
        if (chomping !== 'strip') {
            text += leadingBreak;
        }
        if (chomping === 'keep') {
            text += trailing.breaks;
        }
        return { span: { start, end: this.#mark }, type: { kind: 'Scalar', style, text } };
    }

    /** Skips a block scalar's indentation and its empty lines. */
    #skipBlockScalarIndent(indent: number, trailing: { breaks: string }): void {
        for (;;) {
            // Tabs are no indentation.
            while (this.#mark.col < indent && this.#input.peek() === ' ') {
                this.#skipBlank();
            }
            if (!this.#input.nextIsBreak()) {
                return;
            }
            this.#skipBreak();
            trailing.breaks += '\n';
        }
    }

    /**
     * The indentation of a block scalar, from its first lines: the longest of the lines of white
     * space before its first content, and at least one more than the block it is in.
     */
    #skipBlockScalarFirstLineIndent(trailing: { breaks: string }): number {
        let most = 0;
        for (;;) {
            while (this.#input.peek() === ' ') {
                this.#skipBlank();
            }
            most = Math.max(most, this.#mark.col);
            if (!this.#input.nextIsBreak()) {
                break;
            }
            this.#skipBreak();
            trailing.breaks += '\n';
        }
        // At the top of a text, `|` and a first line that is not indented is indented 0.
        const indent = Math.max(most, this.#indent + 1);
        return this.#indent > 0 ? Math.max(indent, 1) : indent;
    }

    #fetchFlowScalar(single: boolean): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        const token = this.#scanFlowScalar(single);
        // For JSON's sake, a value may follow the `:` after a quoted key at once.
        this.#skipToNextToken();
        this.#adjacentValueAllowedAt = this.#mark.index;
        this.#tokens.push(token);
    }

    #scanFlowScalar(single: boolean): Token {
        const start = this.#mark;
        let text = '';
        let leadingBreak = '';
        let trailingBreaks = '';
        let whitespaces = '';
        const input = this.#input;
        // The left quote.
        this.#skipNonBlank();
        for (;;) {
            if (this.#mark.col === 0 && input.nextIsDocumentIndicator()) {
                throw new ScanError(
                    start,
                    'while scanning a quoted scalar, found unexpected document indicator',
                );
            }
            if (input.nextIsZ()) {
                throw new ScanError(
                    start,
                    'while scanning a quoted scalar, found unexpected end of stream',
                );
            }
            if (this.#mark.col < this.#indent) {
                throw new ScanError(start, 'invalid indentation in quoted scalar');
            }
            const [taken, escapedBreak] = this.#consumeFlowScalarNonWhitespaceChars(single, start);
            text += taken;
            let leadingBlanks = escapedBreak;
            if ((input.peek() === "'" && single) || (input.peek() === '"' && !single)) {
                break;
            }
            while (input.nextIsBlank() || input.nextIsBreak()) {
                if (input.nextIsBlank()) {
                    if (leadingBlanks) {
                        if (input.peek() === '\t' && this.#mark.col < this.#indent) {
                            throw new ScanError(this.#mark, 'tab cannot be used as indentation');
                        }
                    } else {
                        whitespaces += input.peek();
                    }
                    this.#skipBlank();
                } else if (leadingBlanks) {
                    this.#skipBreak();
                    trailingBreaks += '\n';
                } else {
                    whitespaces = '';
                    this.#skipBreak();
                    leadingBreak += '\n';
                    leadingBlanks = true;
                }
            }
            // The white space is kept, or the line breaks folded.
            if (!leadingBlanks) {
                text += whitespaces;
                whitespaces = '';
            } else if (leadingBreak === '') {
                text += trailingBreaks;
                trailingBreaks = '';
            } else {
                text += trailingBreaks === '' ? ' ' : trailingBreaks;
                trailingBreaks = '';
                leadingBreak = '';
            }
        }
        // The right quote, and nothing after it on its line but what may follow a scalar.
        this.#skipNonBlank();
        this.#skipWsToEol('yes');
        const next = input.peek();
        const followed =
            ((next === ',' || next === '}' || next === ']') && this.#flowLevel > 0) ||
            isBreakz(next) ||
            (next === ':' && (this.#flowLevel > 0 || start.line === this.#mark.line));
        if (!followed) {
            throw new ScanError(this.#mark, 'invalid trailing content after double-quoted scalar');
        }
        return {
            span: { start, end: this.#mark },
            type: { kind: 'Scalar', style: single ? 'single' : 'double', text },
        };
    }

    /**
     * The characters of a quoted scalar up to white space, its end or its closing quote, escapes
     * read. The flag is whether an escaped line break ended them.
     */
    #consumeFlowScalarNonWhitespaceChars(single: boolean, start: Marker): [string, boolean] {
        let text = '';
        const input = this.#input;
        while (!isBlankOrBreakz(input.peek())) {
            const c = input.peek();
            if (c === "'" && single && input.peekNth(1) === "'") {
                text += "'";
                this.#skipNNonBlank(2);
            } else if ((c === "'" && single) || (c === '"' && !single)) {
                break;
            } else if (c === '\\' && !single && isBreak(input.peekNth(1))) {
                this.#skipNonBlank();
                this.#skipLinebreak();
                return [text, true];
            } else if (c === '\\' && !single) {
                text += this.#resolveFlowScalarEscapeSequence(start);
            } else {
                text += c;
                this.#skipNonBlank();
            }
        }
        return [text, false];
    }

    /** The character an escape of a double-quoted scalar stands for, at its `\`. */
    #resolveFlowScalarEscapeSequence(start: Marker): string {
        const named = ESCAPES[this.#input.peekNth(1)];
        const length = HEX_ESCAPES[this.#input.peekNth(1)] ?? 0;
        if (named === undefined && length === 0) {
            throw new ScanError(
                start,
                'while parsing a quoted scalar, found unknown escape character',
            );
        }
        this.#skipNNonBlank(2);
        if (named !== undefined) {
            return named;
        }
        let value = 0;
        for (let at = 0; at < length; at++) {
            const c = this.#input.peekNth(at);
            if (!isHex(c)) {
                throw new ScanError(
                    start,
                    'while parsing a quoted scalar, did not find expected hexadecimal number',
                );
            }
            value = value * 16 + asHex(c);
        }
        if (value > 0x10ffff || (value >= 0xd800 && value <= 0xdfff)) {
            throw new ScanError(
                start,
                'while parsing a quoted scalar, found invalid Unicode character escape code',
            );
        }
        this.#skipNNonBlank(length);
        return String.fromCodePoint(value);
    }

    #fetchPlainScalar(): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#tokens.push(this.#scanPlainScalar());
    }

    /** A plain scalar, which may go on over several lines where it is indented enough. */
    #scanPlainScalar(): Token {
        this.#unrollNonBlockIndents();
        const indent = this.#indent + 1;
        const start = this.#mark;
        if (this.#flowLevel > 0 && start.col < indent) {
            throw new ScanError(start, 'invalid indentation in flow construct');
        }
        let text = '';
        this.#bufWhitespaces = '';
        this.#bufLeadingBreak = '';
        this.#bufTrailingBreaks = '';
        let end = this.#mark;
        const input = this.#input;
        const inFlow = (): boolean => this.#flowLevel > 0;
        for (;;) {
            if ((this.#mark.col === 0 && input.nextIsDocumentIndicator()) || input.peek() === '#') {
                // A comment after the scalar and white space, in a block, is refused once a next
                // line would go on with the scalar, which is not known yet.
                if (
                    input.peek() === '#' &&
                    text !== '' &&
                    this.#bufWhitespaces !== '' &&
                    this.#flowLevel === 0
                ) {
                    this.#interruptedPlainByComment = this.#mark;
                }
                break;
            }
            if (
                this.#flowLevel > 0 &&
                text === '' &&
                input.peek() === '-' &&
                isFlow(input.peekNth(1))
            ) {
                throw new ScanError(
                    this.#mark,
                    "plain scalar cannot start with '-' followed by ,[]{}",
                );
            }
            if (!input.nextIsBlankOrBreakz() && input.nextCanBePlainScalar(inFlow())) {
                if (this.#leadingWhitespace) {
                    if (this.#bufLeadingBreak === '') {
                        text += this.#bufTrailingBreaks;
                    } else {
                        text += this.#bufTrailingBreaks === '' ? ' ' : this.#bufTrailingBreaks;
                    }
                    this.#bufTrailingBreaks = '';
                    this.#bufLeadingBreak = '';
                    this.#leadingWhitespace = false;
                } else {
                    text += this.#bufWhitespaces;
                    this.#bufWhitespaces = '';
                }
                text += input.peek();
                this.#skipNonBlank();
                while (!input.nextIsBlankOrBreakz() && input.nextCanBePlainScalar(inFlow())) {
                    text += input.peek();
                    this.#skipNonBlank();
                }
                end = this.#mark;
            }
            // The scalar ends at the end of the text, at `: `, or at a flow indicator in a flow.
            if (!(input.nextIsBlank() || input.nextIsBreak())) {
                break;
            }
            while (input.nextIsBlankOrBreak()) {
                if (input.nextIsBlank()) {
                    if (!this.#leadingWhitespace) {
                        this.#bufWhitespaces += input.peek();
                        this.#skipBlank();
                    } else if (this.#mark.col < indent && input.peek() === '\t') {
                        // A tab in the indentation is allowed only on a line with nothing else.
                        this.#skipWsToEol('yes');
                        if (!input.nextIsBreakz()) {
                            throw new ScanError(
                                start,
                                'while scanning a plain scalar, found a tab',
                            );
                        }
                    } else {
                        this.#skipBlank();
                    }
                } else if (this.#leadingWhitespace) {
                    this.#skipBreak();
                    this.#bufTrailingBreaks += '\n';
                } else {
                    this.#bufWhitespaces = '';
                    this.#skipBreak();
                    this.#bufLeadingBreak += '\n';
                    this.#leadingWhitespace = true;
                }
            }
            if (this.#flowLevel === 0 && this.#mark.col < indent) {
                break;
            }
        }
        if (this.#leadingWhitespace) {
            this.#simpleKeyAllowed = true;
        }
        // A plain scalar takes at least a character: the scanner starts one only at a character
        // that can begin it, and comments, document markers and tabs are passed over before.
        return { span: { start, end }, type: { kind: 'Scalar', style: 'plain', text } };
    }

    #fetchKey(): void {
        const start = this.#mark;
        if (this.#flowLevel === 0) {
            if (!this.#simpleKeyAllowed) {
                throw new ScanError(this.#mark, 'mapping keys are not allowed in this context');
            }
            this.#rollIndent(start.col, undefined, { kind: 'BlockMappingStart' }, start);
        } else {
            // A mapping starts in front of the key, in the flow collection the scanner is in.
            this.#flowMappingStarted[this.#flowMappingStarted.length - 1] = true;
        }
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = this.#flowLevel === 0;
        this.#skipNonBlank();
        if (this.#flowLevel === 0) {
            this.#skipYamlWhitespace();
            if (this.#input.peek() === '\t') {
                throw new ScanError(this.#mark, 'tabs disallowed in this context');
            }
        } else {
            // In a flow collection, `?` is apart from its key as any flow token is, tabs too.
            this.#skipToNextToken();
        }
        this.#push({ start, end: this.#mark }, { kind: 'Key' });
    }

    /** A `:` in a flow collection, which a value of a collection may not follow at once. */
    #fetchFlowValue(): void {
        const nc = this.#input.peekNth(1);
        if (this.#mark.index !== this.#adjacentValueAllowedAt && (nc === '[' || nc === '{')) {
            throw new ScanError(this.#mark, "':' may not precede any of `[{` in flow mapping");
        }
        this.#fetchValue();
    }

    /** A `:`: the key it follows is put in front of the token it was, or it follows `?`. */
    #fetchValue(): void {
        // There is a simple key for the stream and one for each flow collection it is in.
        const key = this.#simpleKey;
        const sk = { ...key };
        const start = this.#mark;
        const implicitAt = this.#implicitFlowMappingStates.length - 1;
        const isImplicitFlowMapping =
            this.#implicitFlowMappingStates[implicitAt] !== undefined &&
            this.#flowMappingStarted.at(-1) === false;
        if (isImplicitFlowMapping) {
            this.#implicitFlowMappingStates[implicitAt] = 'inside';
        }
        // `:`
        this.#skipNonBlank();
        // Only a flow node may follow tabs, so a block sequence is refused here, and a block
        // mapping kept from starting on this line below.
        const tabSeparated = this.#input.peek() === '\t' && !this.#skipWsToEol('yes').spaces;
        if (tabSeparated && this.#input.peek() === '-' && isBlankOrBreakz(this.#input.peekNth(1))) {
            throw new ScanError(this.#mark, "':' must be followed by a valid YAML whitespace");
        }
        if (sk.possible) {
            const at = sk.tokenNumber - this.#tokensParsed;
            this.#tokens.splice(at, 0, {
                span: { start: sk.mark, end: sk.mark },
                type: { kind: 'Key' },
            });
            if (isImplicitFlowMapping) {
                if (sk.mark.line < start.line) {
                    throw new ScanError(start, "illegal placement of ':' indicator");
                }
                this.#tokens.splice(at, 0, {
                    span: { start: sk.mark, end: sk.mark },
                    type: { kind: 'FlowMappingStart' },
                });
            }
            this.#rollIndent(sk.mark.col, sk.tokenNumber, { kind: 'BlockMappingStart' }, sk.mark);
            this.#rollOneColIndent();
            key.possible = false;
            this.#simpleKeyAllowed = false;
        } else {
            if (isImplicitFlowMapping) {
                this.#push({ start, end: start }, { kind: 'FlowMappingStart' });
            }
            // The `:` follows a key that `?` started.
            if (this.#flowLevel === 0) {
                if (!this.#simpleKeyAllowed) {
                    throw new ScanError(start, 'mapping values are not allowed in this context');
                }
                this.#rollIndent(start.col, undefined, { kind: 'BlockMappingStart' }, start);
            }
            this.#rollOneColIndent();
            this.#simpleKeyAllowed = this.#flowLevel === 0 && !tabSeparated;
        }
        this.#push({ start, end: start }, { kind: 'Value' });
    }

    /** Opens a level of indentation at `col`, with its token, where it is deeper than the last. */
    #rollIndent(col: number, number: number | undefined, type: TokenType, mark: Marker): void {
        if (this.#flowLevel > 0) {
            return;
        }
        // A level of one column made for an entry is a block's level after all.
        const last = this.#indents.at(-1);
        if (this.#indent <= col && last !== undefined && !last.needsBlockEnd) {
            this.#indent = last.indent;
            this.#indents.pop();
        }
        if (this.#indent < col) {
            this.#indents.push({ indent: this.#indent, needsBlockEnd: true });
            this.#indent = col;
            const token = { span: { start: mark, end: mark }, type };
            if (number === undefined) {
                this.#tokens.push(token);
            } else {
                this.#tokens.splice(number - this.#tokensParsed, 0, token);
            }
        }
    }

    /** Closes each level of indentation deeper than `col`, a block's with its end. */
    #unrollIndent(col: number): void {
        if (this.#flowLevel > 0) {
            return;
        }
        // An indentation deeper than -1 is one that was pushed.
        for (
            let indent = this.#indents.at(-1);
            indent !== undefined && this.#indent > col;
            indent = this.#indents.at(-1)
        ) {
            this.#indents.pop();
            this.#indent = indent.indent;
            if (indent.needsBlockEnd) {
                this.#push({ start: this.#mark, end: this.#mark }, { kind: 'BlockEnd' });
            }
        }
    }

    /** Opens a level of one column that starts no block, where the last one is a block's. */
    #rollOneColIndent(): void {
        if (this.#flowLevel === 0 && this.#indents.at(-1)?.needsBlockEnd === true) {
            this.#indents.push({ indent: this.#indent, needsBlockEnd: false });
            this.#indent++;
        }
    }

    /** Closes the last levels of one column. */
    #unrollNonBlockIndents(): void {
        for (
            let last = this.#indents.at(-1);
            last !== undefined && !last.needsBlockEnd;
            last = this.#indents.at(-1)
        ) {
            this.#indent = last.indent;
            this.#indents.pop();
        }
    }

    /** Marks the next token as one that may be a key. */
    #saveSimpleKey(): void {
        if (!this.#simpleKeyAllowed) {
            return;
        }
        const required =
            this.#flowLevel === 0 &&
            this.#indent === this.#mark.col &&
            this.#indents.at(-1)?.needsBlockEnd === true;
        this.#simpleKey = {
            possible: true,
            required,
            tokenNumber: this.#tokensParsed + this.#tokens.length,
            mark: this.#mark,
        };
    }

    #removeSimpleKey(): void {
        const last = this.#simpleKey;
        if (last.possible && last.required) {
            throw new ScanError(this.#mark, 'simple key expected');
        }
        last.possible = false;
    }

    /** Whether the scanner is in a block and not in a flow collection. */
    #isWithinBlock(): boolean {
        return this.#indents.length > 0;
    }

    /** Ends a mapping without braces in a flow sequence, where one is open. */
    #endImplicitMapping(mark: Marker): void {
        const at = this.#implicitFlowMappingStates.length - 1;
        if (
            this.#implicitFlowMappingStates[at] === 'inside' &&
            this.#flowMappingStarted.length > 0
        ) {
            this.#flowMappingStarted[this.#flowMappingStarted.length - 1] = false;
            this.#implicitFlowMappingStates[at] = 'possible';
            this.#push({ start: mark, end: mark }, { kind: 'FlowMappingEnd' });
        }
    }
}

function newSimpleKey(mark: Marker): SimpleKey {
    return { possible: false, required: false, tokenNumber: 0, mark };
}

/** What an escape of one character after `\` stands for. */
const ESCAPES: Readonly<Record<string, string>> = {
    '0': '\0',
    a: '\x07',
    b: '\x08',
    t: '\t',
    '\t': '\t',
    n: '\n',
    v: '\x0b',
    f: '\x0c',
    r: '\r',
    e: '\x1b',
    ' ': ' ',
    '"': '"',
    '/': '/',
    '\\': '\\',
    N: '\x85',
    _: '\xa0',
    L: '\u2028',
    P: '\u2029',
};

/** How many hexadecimal digits follow each escape of a code. */
const HEX_ESCAPES: Readonly<Record<string, number>> = { x: 2, u: 4, U: 8 };
