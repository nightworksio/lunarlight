// What a rule matched in a text, and the order of the rules no list holds.
import type { Range } from './scan.ts';

/**
 * The order of the rule for a line too long to be read whole. Before every other, so that where
 * such a line begins nothing else is counted for it.
 */
export const OVERLONG = 0;

/**
 * The order of the marker, which is found like a known value and written back as it was. The known
 * values follow it, then the keys, then the shapes.
 */
export const MARKER = 1;

/** Something a rule matched, and the order of the rule. */
export interface Span {
    readonly start: number;
    readonly end: number;
    readonly order: number;
    /**
     * Whether it goes on from a span that ends where it starts, and needs no marker of its own.
     */
    readonly joins?: boolean;
    /** The quote its marker is written between, where it stands for exactly this span. */
    readonly quote?: Range;
    /**
     * Whether it is a part of a value alone: the line a private key goes on past, or one that is left
     * after the last reading. No marker is drawn from it.
     */
    readonly part?: boolean;
}
