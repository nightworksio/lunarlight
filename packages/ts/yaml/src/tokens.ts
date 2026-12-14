// The tokens of YAML's syntax, each with where it is: what the scanner hands the parser.
// Part of the scanner written after that of `saphyr-parser`, whose licence is in
// `LICENSE-saphyr-parser.txt`.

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
    | { readonly kind: 'TagDirective'; readonly handle: string }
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
    | { readonly kind: 'Tag'; readonly handle: string }
    | { readonly kind: 'Scalar'; readonly style: ScalarStyle; readonly text: string };

/** A token and where it is. */
export interface Token {
    readonly span: Span;
    readonly type: TokenType;
}

/**
 * That a text is not YAML, and where the scanner or the parser stopped. It says no more: a reader
 * answers it as `syntax` at its mark, and why is a comment where it is thrown.
 */
export class ScanError extends Error {
    readonly mark: Marker;

    constructor(mark: Marker) {
        super();
        this.mark = mark;
    }
}
