// YAML's syntax as tokens, read a character at a time: the scanner of `saphyr-parser` 0.4.1, which
// the Rust crate reads with, written again here so that each text gives the same tokens at the
// same places, its refusals included. Its licence is in `LICENSE-saphyr-parser.txt`.
//
// The scanner is the lexer. YAML's grammar needs some context to cut a text into tokens, an
// indentation and whether a scalar may yet be a key among it, so it is not error-free: the parser
// finds what it does not.

import { Cursor } from './cursor.ts';
import { BOM, isBlankOrBreakz, isFlow } from './input.ts';
import { scanBlockScalar, scanFlowScalar, scanPlainScalar } from './styles.ts';
import { scanAnchor, scanDirective, scanTag } from './tags.ts';
import { type Marker, type Span, ScanError, type Token, type TokenType } from './tokens.ts';

/** Where a key that is no key is: before the text. */
const ORIGIN: Marker = { index: 0, line: 0, col: 0 };

/**
 * A scalar that may yet be a key: `a` in `a: b` is read before the `:` that makes it one, so its
 * token is held, and a key put in front of it once the `:` comes.
 */
interface SimpleKey {
    /** Whether the token may still be a key. */
    possible: boolean;
    /**
     * Whether the token must be a key, so that its not being one is an error. A key held for no
     * token is never possible, so it says nothing of this.
     */
    required?: boolean;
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

/** The scanner: the tokens of a text, in order. */
export class Scanner {
    readonly #cursor: Cursor;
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
    /**
     * For each flow collection, whether it is a mapping or a sequence a `?` has started one in: a
     * `:` in either starts no mapping of its own.
     */
    readonly #flowMappingStarted: boolean[] = [];
    /** For each flow collection, whether a mapping without braces may be in it: never in a mapping. */
    readonly #implicitFlowMappingStates: (ImplicitMapping | undefined)[] = [];
    /** Where a comment cut a plain scalar off, which a line that continues it is refused at. */
    #interruptedPlainByComment: Marker | undefined;

    constructor(chars: readonly string[]) {
        this.#cursor = new Cursor(chars);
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
        this.#unrollIndent(this.#cursor.mark.col);
        const input = this.#cursor.input;
        if (input.nextIsZ()) {
            if (input.peekOpt() === '\0') {
                // Found unprintable character.
                throw new ScanError(this.#cursor.mark);
            }
            this.#fetchStreamEnd();
            return;
        }
        if (this.#fetchedAtLineStart()) {
            return;
        }
        if (this.#cursor.mark.col < this.#indent) {
            // Invalid indentation.
            throw new ScanError(this.#cursor.mark);
        }
        this.#fetchIndicated(input.peek(), input.peekNth(1));
    }

    /**
     * Fetches what only the start of a line may hold, a byte order mark, a directive or a document
     * marker, and says whether it did.
     */
    #fetchedAtLineStart(): boolean {
        const input = this.#cursor.input;
        // Only the parser knows whether a byte order mark at the start of a line is between
        // documents. Anywhere else, it is inside one.
        if (input.peek() === BOM) {
            if (this.#cursor.mark.col === 0 && this.#flowLevel === 0) {
                this.#fetchByteOrderMark();
                return true;
            }
            // A byte order mark must not appear inside a document.
            throw new ScanError(this.#cursor.mark);
        }
        if (this.#cursor.mark.col !== 0) {
            return false;
        }
        if (input.peek() === '%') {
            this.#fetchDirective();
            return true;
        }
        if (input.nextIsDocumentStart()) {
            this.#fetchDocumentIndicator({ kind: 'DocumentStart' });
            return true;
        }
        if (!input.nextIsDocumentEnd()) {
            return false;
        }
        this.#fetchDocumentIndicator({ kind: 'DocumentEnd' });
        this.#cursor.skipWsToEol();
        if (!input.nextIsBreakz()) {
            // Invalid content after document end marker.
            throw new ScanError(this.#cursor.mark);
        }
        return true;
    }

    /** Fetches the token the indicator `c` starts, which `nc` follows, or else a plain scalar. */
    #fetchIndicated(c: string, nc: string): void {
        const ends = isBlankOrBreakz(nc);
        switch (c) {
            case '[':
                this.#fetchFlowCollectionStart({ kind: 'FlowSequenceStart' });
                return;
            case '{':
                this.#fetchFlowCollectionStart({ kind: 'FlowMappingStart' });
                return;
            case ']':
                this.#fetchFlowCollectionEnd({ kind: 'FlowSequenceEnd' });
                return;
            case '}':
                this.#fetchFlowCollectionEnd({ kind: 'FlowMappingEnd' });
                return;
            case ',':
                this.#fetchFlowEntry();
                return;
            case '-':
                if (ends) {
                    this.#fetchBlockEntry();
                    return;
                }
                break;
            case '?':
                if (ends) {
                    this.#fetchKey();
                    return;
                }
                break;
            case ':':
                if (ends) {
                    this.#fetchValue();
                    return;
                }
                if (
                    this.#flowLevel > 0 &&
                    (isFlow(nc) || this.#cursor.mark.index === this.#adjacentValueAllowedAt)
                ) {
                    this.#fetchFlowValue();
                    return;
                }
                break;
            case '*':
            case '&':
                this.#fetchAnchor(c === '*');
                return;
            case '!':
                this.#fetchTag();
                return;
            case '|':
            case '>':
                if (this.#flowLevel === 0) {
                    this.#fetchBlockScalar(c === '|');
                    return;
                }
                break;
            case "'":
            case '"':
                this.#fetchFlowScalar(c === "'");
                return;
            case '%':
            case '@':
            case '`':
                // `%`, `@` and `` ` `` are reserved, and start no token.
                throw new ScanError(this.#cursor.mark);
        }
        this.#fetchPlainScalar();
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
                (key.mark.line < this.#cursor.mark.line ||
                    key.mark.index + 1024 < this.#cursor.mark.index)
            ) {
                if (key.required) {
                    // Simple key expect ':'.
                    throw new ScanError(this.#cursor.mark);
                }
                key.possible = false;
            }
        }
    }

    /** Skips white space, line ends and comments up to the next token. */
    #skipToNextToken(): void {
        const input = this.#cursor.input;
        for (;;) {
            const c = input.peek();
            // A tab before the indentation is refused only in a block: it is -1 where none is open.
            if (
                c === '\t' &&
                this.#cursor.leadingWhitespace &&
                this.#cursor.mark.col < this.#indent
            ) {
                // A tab is no indentation: a line that has one there holds nothing else.
                this.#cursor.skipWsToEol();
                if (!input.nextIsBreakz()) {
                    // Tabs disallowed within this context (block indentation).
                    throw new ScanError(this.#cursor.mark);
                }
            } else if (c === '\t' || c === ' ') {
                this.#cursor.skipBlank();
            } else if (c === '\n' || c === '\r') {
                this.#cursor.skipLinebreak();
                if (this.#flowLevel === 0) {
                    this.#simpleKeyAllowed = true;
                }
            } else if (c === '#') {
                this.#cursor.moved(input.skipWhileNonBreakz());
            } else {
                break;
            }
        }
        this.#refuseInterruptedPlain();
    }

    /**
     * Refuses a plain scalar a comment cut off that goes on, in a block, on the very next line. A
     * comment cuts one off only in a block, and the scanner is still in it here, as this is the
     * first white space skipped after the scalar.
     */
    #refuseInterruptedPlain(): void {
        const input = this.#cursor.input;
        const interrupted = this.#interruptedPlainByComment;
        this.#interruptedPlainByComment = undefined;
        if (
            interrupted !== undefined &&
            this.#cursor.mark.line === interrupted.line + 1 &&
            this.#cursor.mark.col > this.#indent &&
            !input.nextIsZ() &&
            !input.nextIsDocumentIndicator() &&
            input.nextCanBePlainScalar(false)
        ) {
            // Comment intercepting the multiline text.
            throw new ScanError(interrupted);
        }
    }

    /** Skips spaces, line ends and comments, of which there must be one before what follows. */
    #skipYamlWhitespace(): void {
        let needWhitespace = true;
        const input = this.#cursor.input;
        for (;;) {
            const c = input.peek();
            if (c === ' ') {
                this.#cursor.skipBlank();
                needWhitespace = false;
            } else if (c === '\n' || c === '\r') {
                // Only a key in a block is followed by white space read here.
                this.#cursor.skipLinebreak();
                this.#simpleKeyAllowed = true;
                needWhitespace = false;
            } else if (c === '#') {
                this.#cursor.moved(input.skipWhileNonBreakz());
            } else {
                break;
            }
        }
        if (needWhitespace && input.peekOpt() !== undefined) {
            // Expected whitespace.
            throw new ScanError(this.#cursor.mark);
        }
    }

    /** The first token: the scanner starts as the stream does, at no indentation and at a key. */
    #fetchStreamStart(): void {
        this.#streamStartProduced = true;
        this.#push({ start: this.#cursor.mark, end: this.#cursor.mark }, { kind: 'StreamStart' });
    }

    #fetchStreamEnd(): void {
        // No more context will come: a key that had to be one is an error, and every other is not.
        for (const key of this.#simpleKeys()) {
            if (key.required && key.possible) {
                // Simple key expected.
                throw new ScanError(this.#cursor.mark);
            }
            key.possible = false;
        }
        this.#unrollIndent(-1);
        this.#push({ start: this.#cursor.mark, end: this.#cursor.mark }, { kind: 'StreamEnd' });
    }

    /**
     * A directive, at the start of a line. Only a document not yet started may have one, where no
     * block is open; anywhere else the parser refuses it where it is, so no block is closed in
     * front of it.
     */
    #fetchDirective(): void {
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#tokens.push(scanDirective(this.#cursor));
    }

    #fetchTag(): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#tokens.push(scanTag(this.#cursor, this.#flowLevel > 0));
    }

    #fetchAnchor(alias: boolean): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#tokens.push(scanAnchor(this.#cursor, alias));
    }

    #fetchFlowCollectionStart(type: TokenType): void {
        // `[` and `{` may start a simple key.
        this.#saveSimpleKey();
        this.#rollOneColIndent();
        this.#increaseFlowLevel();
        this.#simpleKeyAllowed = true;
        const start = this.#cursor.mark;
        this.#cursor.skipNonBlank();
        const mapping = type.kind === 'FlowMappingStart';
        this.#flowMappingStarted.push(mapping);
        this.#implicitFlowMappingStates.push(mapping ? undefined : 'possible');
        this.#cursor.skipWsToEol();
        this.#push({ start, end: this.#cursor.mark }, type);
    }

    #fetchFlowCollectionEnd(type: TokenType): void {
        if (this.#flowLevel === 0) {
            // Misplaced bracket.
            throw new ScanError(this.#cursor.mark);
        }
        // The level's key goes with it, and no key in a flow collection has to be one.
        this.#decreaseFlowLevel();
        this.#simpleKeyAllowed = false;
        if (type.kind === 'FlowSequenceEnd') {
            this.#endImplicitMapping(this.#cursor.mark);
        }
        // Each collection has a level of its own, so a mapping inside does not show the pair of a
        // sequence outside it to its comma or its colon.
        this.#implicitFlowMappingStates.pop();
        this.#flowMappingStarted.pop();
        const start = this.#cursor.mark;
        this.#cursor.skipNonBlank();
        this.#cursor.skipWsToEol();
        // A flow collection in a flow mapping may be a key, and its value may follow the `:` at once.
        // Outside a flow collection a `:` is never read so, whatever is next.
        this.#adjacentValueAllowedAt = this.#cursor.mark.index;
        this.#push({ start, end: this.#cursor.mark }, type);
    }

    #fetchFlowEntry(): void {
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = true;
        this.#endImplicitMapping(this.#cursor.mark);
        const start = this.#cursor.mark;
        this.#cursor.skipNonBlank();
        this.#cursor.skipWsToEol();
        this.#push({ start, end: this.#cursor.mark }, { kind: 'FlowEntry' });
    }

    #increaseFlowLevel(): void {
        this.#outerKeys.push(this.#simpleKey);
        this.#simpleKey = newSimpleKey(ORIGIN);
        if (this.#flowLevel === 255) {
            // Recursion limit exceeded.
            throw new ScanError(this.#cursor.mark);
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
            // "-" is only valid inside a block.
            throw new ScanError(this.#cursor.mark);
        }
        if (!this.#simpleKeyAllowed) {
            // Block sequence entries are not allowed in this context.
            throw new ScanError(this.#cursor.mark);
        }
        // An anchor or a tag alone on a line before an entry at the same column is refused before
        // the entry is read: at that column it was a key that had to be one, and its line ended.
        const mark = this.#cursor.mark;
        this.#cursor.skipNonBlank();
        this.#rollIndent(mark.col, undefined, { kind: 'BlockSequenceStart' }, mark);
        const foundTabs = this.#cursor.skipWsToEol().tabs;
        if (
            foundTabs &&
            this.#cursor.input.peek() === '-' &&
            isBlankOrBreakz(this.#cursor.input.peekNth(1))
        ) {
            // '-' must be followed by a valid YAML whitespace.
            throw new ScanError(this.#cursor.mark);
        }
        if (this.#cursor.input.nextIsBreak() || this.#cursor.input.nextIsFlow()) {
            this.#rollOneColIndent();
        }
        // No key is held here: a key may start where a `-` is, which no token that holds one leaves
        // so on its own line, and a key of a line before is stale.
        this.#simpleKeyAllowed = true;
        this.#push({ start: this.#cursor.mark, end: this.#cursor.mark }, { kind: 'BlockEntry' });
    }

    /** A byte order mark at the start of a line, before which a key held is of a line before. */
    #fetchByteOrderMark(): void {
        this.#unrollIndent(-1);
        // A byte order mark is no content, and takes no column.
        const mark = this.#cursor.mark;
        this.#cursor.input.skip();
        this.#cursor.mark = { index: mark.index + 1, line: mark.line, col: mark.col };
        this.#simpleKeyAllowed = true;
        this.#push({ start: mark, end: this.#cursor.mark }, { kind: 'ByteOrderMark' });
    }

    #fetchDocumentIndicator(type: TokenType): void {
        this.#unrollIndent(-1);
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = false;
        const mark = this.#cursor.mark;
        this.#cursor.skipNNonBlank(3);
        this.#push({ start: mark, end: this.#cursor.mark }, type);
    }

    #fetchBlockScalar(literal: boolean): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = true;
        this.#unrollNonBlockIndents();
        this.#tokens.push(scanBlockScalar(this.#cursor, literal, this.#indent));
    }

    #fetchFlowScalar(single: boolean): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        const token = scanFlowScalar(this.#cursor, single, this.#flowLevel > 0, this.#indent);
        // For JSON's sake, a value may follow the `:` after a quoted key at once.
        this.#skipToNextToken();
        this.#adjacentValueAllowedAt = this.#cursor.mark.index;
        this.#tokens.push(token);
    }

    #fetchPlainScalar(): void {
        this.#saveSimpleKey();
        this.#simpleKeyAllowed = false;
        this.#unrollNonBlockIndents();
        const { token, interrupted } = scanPlainScalar(
            this.#cursor,
            this.#indent + 1,
            this.#flowLevel > 0,
        );
        // The white space skipped before the scalar left none.
        this.#interruptedPlainByComment = interrupted;
        if (this.#cursor.leadingWhitespace) {
            this.#simpleKeyAllowed = true;
        }
        this.#tokens.push(token);
    }

    #fetchKey(): void {
        const start = this.#cursor.mark;
        if (this.#flowLevel === 0) {
            if (!this.#simpleKeyAllowed) {
                // Mapping keys are not allowed in this context.
                throw new ScanError(this.#cursor.mark);
            }
            this.#rollIndent(start.col, undefined, { kind: 'BlockMappingStart' }, start);
        } else {
            // A mapping starts in front of the key, in the flow collection the scanner is in.
            this.#flowMappingStarted.pop();
            this.#flowMappingStarted.push(true);
        }
        this.#removeSimpleKey();
        this.#simpleKeyAllowed = this.#flowLevel === 0;
        this.#cursor.skipNonBlank();
        // In a flow collection, `?` is apart from its key as any flow token is, tabs too, which
        // the next token passes over.
        if (this.#flowLevel === 0) {
            this.#skipYamlWhitespace();
            if (this.#cursor.input.peek() === '\t') {
                // Tabs disallowed in this context.
                throw new ScanError(this.#cursor.mark);
            }
        }
        this.#push({ start, end: this.#cursor.mark }, { kind: 'Key' });
    }

    /** A `:` in a flow collection, which a value of a collection may not follow at once. */
    #fetchFlowValue(): void {
        const nc = this.#cursor.input.peekNth(1);
        if (
            this.#cursor.mark.index !== this.#adjacentValueAllowedAt &&
            (nc === '[' || nc === '{')
        ) {
            // ':' may not precede any of `[{` in flow mapping.
            throw new ScanError(this.#cursor.mark);
        }
        this.#fetchValue();
    }

    /** A `:`: the key it follows is put in front of the token it was, or it follows `?`. */
    #fetchValue(): void {
        // There is a simple key for the stream and one for each flow collection it is in.
        const key = this.#simpleKey;
        const sk = { ...key };
        const start = this.#cursor.mark;
        const implicitAt = this.#implicitFlowMappingStates.length - 1;
        // Only a sequence has not started a mapping, and only one may hold a mapping without
        // braces.
        const isImplicitFlowMapping = this.#flowMappingStarted.at(-1) === false;
        if (isImplicitFlowMapping) {
            this.#implicitFlowMappingStates[implicitAt] = 'inside';
        }
        // `:`
        this.#cursor.skipNonBlank();
        // Only a flow node may follow tabs, so a block sequence is refused here, and a block
        // mapping kept from starting on this line below.
        const tabSeparated =
            this.#cursor.input.peek() === '\t' && !this.#cursor.skipWsToEol().spaces;
        if (
            tabSeparated &&
            this.#cursor.input.peek() === '-' &&
            isBlankOrBreakz(this.#cursor.input.peekNth(1))
        ) {
            // ':' must be followed by a valid YAML whitespace.
            throw new ScanError(this.#cursor.mark);
        }
        if (sk.possible) {
            this.#keyBefore(sk, start, isImplicitFlowMapping);
            key.possible = false;
        } else {
            if (isImplicitFlowMapping) {
                this.#push({ start, end: start }, { kind: 'FlowMappingStart' });
            }
            // The `:` follows a key that `?` started.
            if (this.#flowLevel === 0) {
                if (!this.#simpleKeyAllowed) {
                    // Mapping values are not allowed in this context.
                    throw new ScanError(start);
                }
                this.#rollIndent(start.col, undefined, { kind: 'BlockMappingStart' }, start);
            }
            this.#rollOneColIndent();
            this.#simpleKeyAllowed = this.#flowLevel === 0 && !tabSeparated;
        }
        this.#push({ start, end: start }, { kind: 'Value' });
    }

    /**
     * Puts a `Key` in front of the token the simple key `sk` was, which the `:` at `start` follows,
     * with a `FlowMappingStart` before it where the key opens an implicit flow mapping.
     */
    #keyBefore(sk: SimpleKey, start: Marker, isImplicitFlowMapping: boolean): void {
        const at = sk.tokenNumber - this.#tokensParsed;
        this.#tokens.splice(at, 0, {
            span: { start: sk.mark, end: sk.mark },
            type: { kind: 'Key' },
        });
        if (isImplicitFlowMapping) {
            if (sk.mark.line < start.line) {
                // Illegal placement of ':' indicator.
                throw new ScanError(start);
            }
            this.#tokens.splice(at, 0, {
                span: { start: sk.mark, end: sk.mark },
                type: { kind: 'FlowMappingStart' },
            });
        }
        this.#rollIndent(sk.mark.col, sk.tokenNumber, { kind: 'BlockMappingStart' }, sk.mark);
        this.#rollOneColIndent();
        this.#simpleKeyAllowed = false;
    }

    /** Opens a level of indentation at `col`, with its token, where it is deeper than the last. */
    #rollIndent(col: number, number: number | undefined, type: TokenType, mark: Marker): void {
        if (this.#flowLevel > 0) {
            return;
        }
        // A level of one column made for an entry is a block's level after all.
        this.#unrollNonBlockIndents();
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
                this.#push(
                    { start: this.#cursor.mark, end: this.#cursor.mark },
                    { kind: 'BlockEnd' },
                );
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

    /**
     * Closes the last level where it is one of one column. Only the last may be: one is opened only
     * over a block's, and a block's only once the last is closed.
     */
    #unrollNonBlockIndents(): void {
        const last = this.#indents.at(-1);
        if (last !== undefined && !last.needsBlockEnd) {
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
            this.#indent === this.#cursor.mark.col &&
            this.#indents.at(-1)?.needsBlockEnd === true;
        this.#simpleKey = {
            possible: true,
            required,
            tokenNumber: this.#tokensParsed + this.#tokens.length,
            mark: this.#cursor.mark,
        };
    }

    #removeSimpleKey(): void {
        const last = this.#simpleKey;
        if (last.possible && last.required) {
            // Simple key expected.
            throw new ScanError(this.#cursor.mark);
        }
        last.possible = false;
    }

    /** Ends a mapping without braces in a flow sequence, where one is open. */
    #endImplicitMapping(mark: Marker): void {
        const at = this.#implicitFlowMappingStates.length - 1;
        if (this.#implicitFlowMappingStates[at] === 'inside') {
            this.#implicitFlowMappingStates[at] = 'possible';
            this.#push({ start: mark, end: mark }, { kind: 'FlowMappingEnd' });
        }
    }
}

function newSimpleKey(mark: Marker): SimpleKey {
    return { possible: false, tokenNumber: 0, mark };
}
