// Where an error is in the text it was found in: its first byte, and the line that byte is on.
import { Place } from '@nightworksio/lunarlight-lines';
import { search } from '@nightworksio/lunarlight-shared';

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
        for (const [at, byte] of bytes.entries()) {
            if (byte === 0x0a || (byte === 0x0d && bytes[at + 1] !== 0x0a)) {
                starts.push(at + 1);
            }
        }
        return new Starts(starts);
    }

    /** The place `offset` bytes in: on the line after every line end that is wholly before it. */
    place(offset: number): Place {
        const starts = this.#starts;
        const before = search(starts.length, (line) => Number(starts[line]) <= offset);
        return new Place(offset, before + 1);
    }
}
