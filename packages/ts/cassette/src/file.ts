import { type Exchange, type Recording, over } from './cassette.ts';
import { read } from './read.ts';
import { write } from './write.ts';

/**
 * Recorded HTTP exchanges, read from a file's text and written to it. Nothing here reads or writes
 * a file: the text comes from the caller and goes back to it.
 */
export class Cassette implements Recording {
    readonly recordedAt: Date | undefined;
    readonly exchanges: readonly Exchange[];

    constructor(exchanges: readonly Exchange[] = [], recordedAt?: Date) {
        this.exchanges = Object.freeze([...exchanges]);
        this.recordedAt = recordedAt;
    }

    /**
     * The cassette `json` holds. Fields it does not know are passed over, as the format asks of
     * every reader.
     *
     * @throws {@link ReadError} where `json` is no cassette of {@link VERSION}.
     */
    static fromJson(json: string): Cassette {
        const { exchanges, recordedAt } = read(json);
        return new Cassette(exchanges, recordedAt);
    }

    /**
     * The cassette as its file holds it, ending in a newline.
     *
     * @throws {@link ReadError} where it holds what no reader takes.
     */
    toJson(): string {
        return write(this);
    }

    /**
     * This cassette, or the one that was `written` before where both hold the same exchanges: the
     * time a recording was made and the time each answer took are no reason for a diff.
     */
    over(written: Cassette): Cassette {
        return over(this, written);
    }
}
