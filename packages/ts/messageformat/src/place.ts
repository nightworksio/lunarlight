// Where an error is in the text it was found in: its first byte, and the line that byte is on.
import { Place } from '@nightworksio/lunarlight-lines';

/**
 * Where each line of a message after the first starts, in bytes of its UTF-8, as the Rust crate
 * keeps them: a line ends at `\n`, `\r\n` or a lone `\r`. A message is read once and may be written
 * many times, and each time may find errors in it, so its lines are counted once, when it is read.
 */
export class Starts {
    /** The lines of a text of one line. */
    static readonly NONE: Starts = new Starts([]);

    readonly #starts: readonly number[];

    private constructor(starts: readonly number[]) {
        this.#starts = starts;
    }

    /** The lines of `bytes`. */
    static of(bytes: Uint8Array): Starts {
        const starts: number[] = [];
        for (let at = 0; at < bytes.length; at++) {
            const byte = bytes[at];
            if (byte === 0x0a || (byte === 0x0d && bytes[at + 1] !== 0x0a)) {
                starts.push(at + 1);
            }
        }
        return new Starts(starts);
    }

    /** The place `offset` bytes in: on the line after every line end that is wholly before it. */
    place(offset: number): Place {
        let low = 0;
        let high = this.#starts.length;
        while (low < high) {
            const middle = (low + high) >>> 1;
            if (Number(this.#starts[middle]) <= offset) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        return new Place(offset, low + 1);
    }
}
