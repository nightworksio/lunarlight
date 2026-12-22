import { type Bytes } from '../../../bytes/src/index.ts';
import { Reader } from '../der.ts';
/** The two moments of the validity that is the next element of `reader`. */
export declare function validity(reader: Reader): [number, number] | undefined;
/** The value of a `BOOLEAN`'s content, in DER's one spelling of each. */
export declare function boolean(content: Bytes): boolean | undefined;
/**
 * The first byte of the bits of the key usage `value` writes, which holds every bit read here: at
 * least one byte of them, and fewer than eight bits unused.
 */
export declare function keyUsage(value: Bytes): number | undefined;
/**
 * The object identifier whose content is `content`, as dotted decimal: arcs in base 128, each in
 * its fewest bytes and within 64 bits, the first two written as one.
 */
export declare function dotted(content: Bytes | undefined): string | undefined;
