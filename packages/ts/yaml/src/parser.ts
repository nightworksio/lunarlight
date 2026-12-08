// YAML's events, from the scanner's tokens: the parser of `saphyr-parser` 0.4.1, which the Rust
// crate reads with, written again here so that each text gives the same events at the same places,
// its refusals included. Its licence is in `LICENSE-saphyr-parser.txt`.

import { Scanner } from './scanner.ts';
import {
    type Marker,
    type ScalarStyle,
    ScanError,
    type Span,
    type Token,
    type TokenType,
} from './tokens.ts';

/** What the parser says a text holds, one event at a time. */
export type Event =
    | { readonly kind: 'StreamStart' }
    | { readonly kind: 'StreamEnd' }
    | { readonly kind: 'DocumentStart' }
    | { readonly kind: 'DocumentEnd' }
    | { readonly kind: 'Alias'; readonly anchor: number }
    | {
          readonly kind: 'Scalar';
          readonly text: string;
          readonly style: ScalarStyle;
          readonly anchor: number;
          readonly tagged: boolean;
      }
    | { readonly kind: 'SequenceStart'; readonly anchor: number; readonly tagged: boolean }
    | { readonly kind: 'SequenceEnd' }
    | { readonly kind: 'MappingStart'; readonly anchor: number; readonly tagged: boolean }
    | { readonly kind: 'MappingEnd' };

/** Where the parser is in the grammar. */
type State =
    | 'StreamStart'
    | 'DocumentStart'
    | 'DocumentContent'
    | 'DocumentEnd'
    | 'BlockNode'
    | 'BlockSequenceFirstEntry'
    | 'BlockSequenceEntry'
    | 'IndentlessSequenceEntry'
    | 'BlockMappingFirstKey'
    | 'BlockMappingKey'
    | 'BlockMappingValue'
    | 'FlowSequenceFirstEntry'
    | 'FlowSequenceEntry'
    | 'FlowSequenceEntryMappingKey'
    | 'FlowSequenceEntryMappingValue'
    | { readonly mappingEndsAt: Marker }
    | 'FlowMappingFirstKey'
    | 'FlowMappingKey'
    | 'FlowMappingValue'
    | 'FlowMappingEmptyValue';

type Parsed = readonly [Event, Span];

/** A scalar that says nothing: a value written as nothing at all. */
const EMPTY: Event = { kind: 'Scalar', text: '', style: 'plain', anchor: 0, tagged: false };

const empty = (mark: Marker): Span => ({ start: mark, end: mark });

/** The parser: the events of a text, in order, each with where it is. */
export class Parser {
    readonly #scanner: Scanner;
    /** The states to come back to, as collections close. */
    readonly #states: State[] = [];
    #state: State = 'StreamStart';
    #token: Token | undefined;
    /** Each anchor's number, by its name: an anchor set again has a new one. */
    readonly #anchors = new Map<string, number>();
    #anchorIdCount = 1;
    /** The `%TAG` directives of the document, the handle to its prefix. */
    readonly #tags = new Map<string, string>();
    #streamEndEmitted = false;

    constructor(chars: readonly string[]) {
        this.#scanner = new Scanner(chars);
    }

    /** The next event and where it is, or nothing once the stream has ended. */
    next(): Parsed | undefined {
        if (this.#streamEndEmitted) {
            return undefined;
        }
        const parsed = this.#stateMachine();
        if (parsed[0].kind === 'StreamEnd') {
            this.#streamEndEmitted = true;
        }
        return parsed;
    }

    #peekToken(): Token {
        this.#token ??= this.#scanner.next();
        return this.#token;
    }

    #fetchToken(): Token {
        const token = this.#peekToken();
        this.#token = undefined;
        return token;
    }

    #skip(): void {
        this.#token = undefined;
    }

    #popState(): void {
        // Each state that is popped was pushed by the one that left it.
        for (const state of this.#states.splice(-1)) {
            this.#state = state;
        }
    }

    #stateMachine(): Parsed {
        const state = this.#state;
        if (typeof state === 'object') {
            this.#state = 'FlowSequenceEntry';
            return [{ kind: 'MappingEnd' }, empty(state.mappingEndsAt)];
        }
        switch (state) {
            case 'StreamStart':
                return this.#streamStart();
            case 'DocumentStart':
                return this.#documentStart();
            case 'DocumentContent':
                return this.#documentContent();
            case 'DocumentEnd':
                return this.#documentEnd();
            case 'BlockNode':
                return this.#parseNode(true, false);
            case 'BlockMappingFirstKey':
                return this.#blockMappingKey(true);
            case 'BlockMappingKey':
                return this.#blockMappingKey(false);
            case 'BlockMappingValue':
                return this.#blockMappingValue();
            case 'BlockSequenceFirstEntry':
                return this.#blockSequenceEntry(true);
            case 'BlockSequenceEntry':
                return this.#blockSequenceEntry(false);
            case 'FlowSequenceFirstEntry':
                return this.#flowSequenceEntry(true);
            case 'FlowSequenceEntry':
                return this.#flowSequenceEntry(false);
            case 'FlowMappingFirstKey':
                return this.#flowMappingKey(true);
            case 'FlowMappingKey':
                return this.#flowMappingKey(false);
            case 'FlowMappingValue':
                return this.#flowMappingValue(false);
            case 'IndentlessSequenceEntry':
                return this.#indentlessSequenceEntry();
            case 'FlowSequenceEntryMappingKey':
                return this.#flowSequenceEntryMappingKey();
            case 'FlowSequenceEntryMappingValue':
                return this.#flowSequenceEntryMappingValue();
            case 'FlowMappingEmptyValue':
                return this.#flowMappingValue(true);
        }
    }

    #streamStart(): Parsed {
        // The scanner's first token is always the start of the stream.
        const token = this.#peekToken();
        this.#state = 'DocumentStart';
        this.#skip();
        return [{ kind: 'StreamStart' }, token.span];
    }

    #documentStart(): Parsed {
        for (
            let kind = this.#peekToken().type.kind;
            kind === 'DocumentEnd' || kind === 'ByteOrderMark';
            kind = this.#peekToken().type.kind
        ) {
            this.#skip();
        }
        const token = this.#peekToken();
        switch (token.type.kind) {
            case 'StreamEnd':
                // The parser is asked for nothing more.
                this.#skip();
                return [{ kind: 'StreamEnd' }, token.span];
            case 'VersionDirective':
            case 'TagDirective':
            case 'ReservedDirective':
            case 'DocumentStart':
                return this.#explicitDocumentStart();
            default:
                // Only a document that starts the stream or follows `...` may start without
                // `---`: the end of any other is refused unless `---` or the end follows it.
                this.#processDirectives();
                this.#states.push('DocumentEnd');
                this.#state = 'BlockNode';
                return [{ kind: 'DocumentStart' }, token.span];
        }
    }

    #processDirectives(): void {
        let version = false;
        const tags = new Map<string, string>();
        for (;;) {
            const { span, type } = this.#peekToken();
            if (type.kind === 'VersionDirective') {
                if (version) {
                    throw new ScanError(span.start, 'duplicate version directive');
                }
                version = true;
            } else if (type.kind === 'TagDirective') {
                if (tags.has(type.handle)) {
                    throw new ScanError(
                        span.start,
                        'the TAG directive must only be given at most once per handle in the same document',
                    );
                }
                tags.set(type.handle, type.prefix);
            } else if (type.kind !== 'ReservedDirective') {
                break;
            }
            this.#skip();
        }
        for (const [handle, prefix] of tags) {
            this.#tags.set(handle, prefix);
        }
    }

    #explicitDocumentStart(): Parsed {
        this.#processDirectives();
        const token = this.#peekToken();
        if (token.type.kind === 'DocumentStart') {
            this.#states.push('DocumentEnd');
            this.#state = 'DocumentContent';
            this.#skip();
            return [{ kind: 'DocumentStart' }, token.span];
        }
        throw new ScanError(
            token.span.start,
            token.type.kind === 'ByteOrderMark'
                ? 'a byte order mark must not appear inside a document'
                : 'did not find expected <document start>',
        );
    }

    #documentContent(): Parsed {
        const token = this.#peekToken();
        switch (token.type.kind) {
            case 'VersionDirective':
            case 'TagDirective':
            case 'ReservedDirective':
            case 'DocumentStart':
            case 'DocumentEnd':
            case 'ByteOrderMark':
            case 'StreamEnd':
                this.#popState();
                return [EMPTY, token.span];
            default:
                return this.#parseNode(true, false);
        }
    }

    #documentEnd(): Parsed {
        // A byte order mark ends the document, and only more of them, comments, or document
        // markers may follow it.
        const first = this.#peekToken();
        if (first.type.kind === 'ByteOrderMark') {
            while (this.#peekToken().type.kind === 'ByteOrderMark') {
                this.#skip();
            }
            const kind = this.#peekToken().type.kind;
            if (kind !== 'DocumentStart' && kind !== 'DocumentEnd' && kind !== 'StreamEnd') {
                throw new ScanError(
                    first.span.start,
                    'a byte order mark must not appear inside a document',
                );
            }
        }
        const token = this.#peekToken();
        const explicitEnd = token.type.kind === 'DocumentEnd';
        if (explicitEnd) {
            this.#skip();
        }
        this.#tags.clear();
        this.#state = 'DocumentStart';
        if (!explicitEnd) {
            const next = this.#peekToken();
            const kind = next.type.kind;
            if (
                kind === 'VersionDirective' ||
                kind === 'TagDirective' ||
                kind === 'ReservedDirective'
            ) {
                throw new ScanError(
                    next.span.start,
                    'missing explicit document end marker before directive',
                );
            }
            if (kind !== 'DocumentStart' && kind !== 'StreamEnd') {
                // Trailing content is refused here rather than in the next document.
                throw new ScanError(next.span.start, 'did not find expected <document start>');
            }
        }
        return [{ kind: 'DocumentEnd' }, token.span];
    }

    #registerAnchor(name: string): number {
        const id = this.#anchorIdCount++;
        this.#anchors.set(name, id);
        return id;
    }

    #parseNode(block: boolean, indentlessSequence: boolean): Parsed {
        const start = this.#peekToken().span.start;
        const first = this.#peekToken();
        if (first.type.kind === 'Alias') {
            this.#popState();
            this.#fetchToken();
            const id = this.#anchors.get(first.type.name);
            if (id === undefined) {
                throw new ScanError(first.span.start, 'while parsing node, found unknown anchor');
            }
            return [{ kind: 'Alias', anchor: id }, first.span];
        }
        const [anchor, tagged, held] = this.#properties(first, start);
        const token = this.#peekToken();
        const type = token.type;
        if (type.kind === 'Scalar') {
            this.#popState();
            this.#fetchToken();
            const event: Event = {
                kind: 'Scalar',
                text: type.text,
                style: type.style,
                anchor,
                tagged,
            };
            return [event, { start, end: token.span.end }];
        }
        const opened = collectionStart(type.kind, block, indentlessSequence);
        if (opened !== undefined) {
            this.#state = opened[0];
            return [
                { kind: opened[1], anchor, tagged },
                { start, end: token.span.end },
            ];
        }
        if (tagged || anchor > 0) {
            // An empty scalar may follow a tag or an anchor.
            this.#popState();
            return [
                { kind: 'Scalar', text: '', style: 'plain', anchor, tagged },
                { start, end: held },
            ];
        }
        throw new ScanError(
            token.span.start,
            'while parsing a node, did not find expected node content',
        );
    }

    /**
     * The anchor and the tag `first` starts a node's properties with, in either order, and where
     * they end: `start`, where there are none.
     */
    #properties(first: Token, start: Marker): [anchor: number, tagged: boolean, end: Marker] {
        let anchor = 0;
        let tagged = false;
        let end = start;
        if (first.type.kind === 'Anchor') {
            this.#fetchToken();
            anchor = this.#registerAnchor(first.type.name);
            end = first.span.end;
            const tag = this.#peekToken();
            if (tag.type.kind === 'Tag') {
                this.#fetchToken();
                this.#resolveTag(first.span, tag.type.handle, tag.type.suffix);
                tagged = true;
                end = tag.span.end;
            }
        } else if (first.type.kind === 'Tag') {
            this.#fetchToken();
            this.#resolveTag(first.span, first.type.handle, first.type.suffix);
            tagged = true;
            end = first.span.end;
            const named = this.#peekToken();
            if (named.type.kind === 'Anchor') {
                this.#fetchToken();
                anchor = this.#registerAnchor(named.type.name);
                end = named.span.end;
            }
        }
        return [anchor, tagged, end];
    }

    #blockMappingKey(first: boolean): Parsed {
        if (first) {
            this.#peekToken();
            this.#skip();
        }
        const token = this.#peekToken();
        switch (token.type.kind) {
            case 'Key': {
                this.#skip();
                const next = this.#peekToken();
                const kind = next.type.kind;
                if (kind === 'Key' || kind === 'Value' || kind === 'BlockEnd') {
                    this.#state = 'BlockMappingValue';
                    return [EMPTY, next.span];
                }
                this.#states.push('BlockMappingValue');
                return this.#parseNode(true, true);
            }
            case 'Value':
                this.#state = 'BlockMappingValue';
                return [EMPTY, token.span];
            case 'BlockEnd':
                this.#popState();
                this.#skip();
                return [{ kind: 'MappingEnd' }, token.span];
            default:
                throw new ScanError(
                    token.span.start,
                    'while parsing a block mapping, did not find expected key',
                );
        }
    }

    #blockMappingValue(): Parsed {
        const token = this.#peekToken();
        if (token.type.kind === 'Value') {
            this.#skip();
            const kind = this.#peekToken().type.kind;
            if (kind === 'Key' || kind === 'Value' || kind === 'BlockEnd') {
                this.#state = 'BlockMappingKey';
                return [EMPTY, token.span];
            }
            this.#states.push('BlockMappingKey');
            return this.#parseNode(true, true);
        }
        this.#state = 'BlockMappingKey';
        return [EMPTY, token.span];
    }

    #flowMappingKey(first: boolean): Parsed {
        if (first) {
            this.#peekToken();
            this.#skip();
        }
        const token = this.#peekToken();
        if (token.type.kind !== 'FlowMappingEnd') {
            const entry = this.#flowMappingEntry(first, token);
            if (entry !== undefined) {
                return entry;
            }
        }
        this.#popState();
        this.#skip();
        return [{ kind: 'MappingEnd' }, token.span];
    }

    /**
     * The next entry of a flow mapping, after the `,` that `token` is where it is not the `first`:
     * nothing where a `}` follows that comma.
     */
    #flowMappingEntry(first: boolean, token: Token): Parsed | undefined {
        if (!first) {
            if (token.type.kind !== 'FlowEntry') {
                throw new ScanError(
                    token.span.start,
                    "while parsing a flow mapping, did not find expected ',' or '}'",
                );
            }
            this.#skip();
        }
        const next = this.#peekToken();
        const kind = next.type.kind;
        if (kind === 'Key') {
            this.#skip();
            const after = this.#peekToken();
            const following = after.type.kind;
            if (
                following === 'Value' ||
                following === 'FlowEntry' ||
                following === 'FlowMappingEnd'
            ) {
                this.#state = 'FlowMappingValue';
                return [EMPTY, after.span];
            }
            this.#states.push('FlowMappingValue');
            return this.#parseNode(false, false);
        }
        if (kind === 'Value') {
            this.#state = 'FlowMappingValue';
            return [EMPTY, next.span];
        }
        if (kind !== 'FlowMappingEnd') {
            this.#states.push('FlowMappingEmptyValue');
            return this.#parseNode(false, false);
        }
        return undefined;
    }

    #flowMappingValue(isEmpty: boolean): Parsed {
        const token = this.#peekToken();
        if (isEmpty) {
            this.#state = 'FlowMappingKey';
            return [EMPTY, token.span];
        }
        if (token.type.kind === 'Value') {
            this.#skip();
            const kind = this.#peekToken().type.kind;
            if (kind !== 'FlowEntry' && kind !== 'FlowMappingEnd') {
                this.#states.push('FlowMappingKey');
                return this.#parseNode(false, false);
            }
        }
        this.#state = 'FlowMappingKey';
        return [EMPTY, token.span];
    }

    #flowSequenceEntry(first: boolean): Parsed {
        if (first) {
            this.#peekToken();
            this.#skip();
        }
        const token = this.#peekToken();
        if (token.type.kind === 'FlowSequenceEnd') {
            this.#popState();
            this.#skip();
            return [{ kind: 'SequenceEnd' }, token.span];
        }
        if (!first) {
            if (token.type.kind !== 'FlowEntry') {
                throw new ScanError(
                    token.span.start,
                    "while parsing a flow sequence, expected ',' or ']'",
                );
            }
            this.#skip();
        }
        const next = this.#peekToken();
        if (next.type.kind === 'FlowSequenceEnd') {
            this.#popState();
            this.#skip();
            return [{ kind: 'SequenceEnd' }, next.span];
        }
        if (next.type.kind === 'Key') {
            this.#state = 'FlowSequenceEntryMappingKey';
            this.#skip();
            return [{ kind: 'MappingStart', anchor: 0, tagged: false }, next.span];
        }
        this.#states.push('FlowSequenceEntry');
        return this.#parseNode(false, false);
    }

    #indentlessSequenceEntry(): Parsed {
        const token = this.#peekToken();
        if (token.type.kind !== 'BlockEntry') {
            this.#popState();
            return [{ kind: 'SequenceEnd' }, token.span];
        }
        this.#skip();
        const kind = this.#peekToken().type.kind;
        if (kind === 'BlockEntry' || kind === 'Key' || kind === 'Value' || kind === 'BlockEnd') {
            this.#state = 'IndentlessSequenceEntry';
            return [EMPTY, token.span];
        }
        this.#states.push('IndentlessSequenceEntry');
        return this.#parseNode(true, false);
    }

    #blockSequenceEntry(first: boolean): Parsed {
        if (first) {
            this.#peekToken();
            this.#skip();
        }
        const token = this.#peekToken();
        if (token.type.kind === 'BlockEnd') {
            this.#popState();
            this.#skip();
            return [{ kind: 'SequenceEnd' }, token.span];
        }
        if (token.type.kind !== 'BlockEntry') {
            throw new ScanError(
                token.span.start,
                "while parsing a block collection, did not find expected '-' indicator",
            );
        }
        this.#skip();
        const kind = this.#peekToken().type.kind;
        if (kind === 'BlockEntry' || kind === 'BlockEnd') {
            this.#state = 'BlockSequenceEntry';
            return [EMPTY, token.span];
        }
        this.#states.push('BlockSequenceEntry');
        return this.#parseNode(true, false);
    }

    #flowSequenceEntryMappingKey(): Parsed {
        const token = this.#peekToken();
        const kind = token.type.kind;
        if (kind === 'Value' || kind === 'FlowEntry' || kind === 'FlowSequenceEnd') {
            this.#skip();
            this.#state = 'FlowSequenceEntryMappingValue';
            return [EMPTY, token.span];
        }
        this.#states.push('FlowSequenceEntryMappingValue');
        return this.#parseNode(false, false);
    }

    #flowSequenceEntryMappingValue(): Parsed {
        const token = this.#peekToken();
        if (token.type.kind !== 'Value') {
            this.#state = { mappingEndsAt: token.span.end };
            return [EMPTY, token.span];
        }
        this.#skip();
        this.#state = 'FlowSequenceEntryMappingValue';
        const next = this.#peekToken();
        if (next.type.kind === 'FlowEntry' || next.type.kind === 'FlowSequenceEnd') {
            this.#state = { mappingEndsAt: next.span.end };
            return [EMPTY, next.span];
        }
        this.#states.push({ mappingEndsAt: next.span.end });
        return this.#parseNode(false, false);
    }

    /**
     * Refuses a tag whose handle no directive declares. What the tag names is not needed: the
     * reader refuses every tag that is declared.
     */
    #resolveTag(span: Span, handle: string, suffix: string): void {
        if (handle === '!!' || (handle === '' && suffix === '!') || this.#tags.has(handle)) {
            return;
        }
        if (handle.length >= 2 && handle.startsWith('!') && handle.endsWith('!')) {
            throw new ScanError(span.start, "the handle wasn't declared");
        }
    }
}

/**
 * The state the start of a collection, a token of `kind`, leads to and the event it is, where it
 * starts one here: a block collection only in a `block`, and an entry of a sequence without
 * indentation only where `indentlessSequence` says one may be.
 */
function collectionStart(
    kind: TokenType['kind'],
    block: boolean,
    indentlessSequence: boolean,
): [State, 'SequenceStart' | 'MappingStart'] | undefined {
    if (kind === 'BlockEntry' && indentlessSequence) {
        return ['IndentlessSequenceEntry', 'SequenceStart'];
    }
    if (kind === 'FlowSequenceStart') {
        return ['FlowSequenceFirstEntry', 'SequenceStart'];
    }
    if (kind === 'FlowMappingStart') {
        return ['FlowMappingFirstKey', 'MappingStart'];
    }
    if (kind === 'BlockSequenceStart' && block) {
        return ['BlockSequenceFirstEntry', 'SequenceStart'];
    }
    if (kind === 'BlockMappingStart' && block) {
        return ['BlockMappingFirstKey', 'MappingStart'];
    }
    return undefined;
}
