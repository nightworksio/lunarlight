// An event written so that nothing in it can start a field of its own.

import { SseError } from './error.ts';
import { milliseconds as checked } from './reconnect.ts';

/** What a frame holds. */
interface Held {
    readonly comment?: string;
    readonly retry?: number;
    readonly id?: string;
    readonly name?: string;
    readonly data?: string;
}

/**
 * One event, or a comment, as a server writes it into the stream.
 *
 * Every value is written on lines of its own, and a reader splits lines at `\r\n`, `\r` and `\n`
 * alike, so a line break inside a value is the one way to start a field nobody wrote. Data and
 * comments are split at each and written as several lines, which a reader of data joins again
 * with `\n`: data that held `\r\n` or `\r` arrives with `\n` in their place. An id and a name have
 * no such form, so one holding a line break is refused, and so is an id holding NUL, which a
 * reader would ignore.
 *
 * The fields are written in one order, comment, `retry`, `id`, `event`, `data`, and the frame ends
 * with a blank line, which dispatches it. A frame with an id and no data sets the last event id
 * and dispatches nothing; a frame with only a comment is what a server says to show it is still
 * there. What it holds is a private field, which nothing that walks its properties shows.
 */
export class Frame {
    readonly #held: Held;

    /** A frame with nothing in it yet. */
    constructor() {
        this.#held = {};
    }

    /** A frame carrying `data`, which a reader dispatches as a `message`. */
    static message(data: string): Frame {
        return new Frame().data(data);
    }

    /** A frame of `text` as a comment alone, which every reader passes over. */
    static commentOnly(text: string): Frame {
        return new Frame().comment(text);
    }

    /** The same frame, carrying `data`. Data that is empty is still dispatched, as empty data. */
    data(data: string): Frame {
        return this.#with({ data });
    }

    /** The same frame, with `text` as a comment before its fields. */
    comment(text: string): Frame {
        return this.#with({ comment: text });
    }

    /**
     * The same frame, setting the last event id to `id`. An empty id sets it to nothing, so a
     * reconnection sends none.
     *
     * @throws {SseError} `id_breaks_line` where `id` holds `\r` or `\n`, and `id_holds_null` where
     * it holds NUL
     */
    id(id: string): Frame {
        if (breaksLine(id)) {
            throw new SseError('id_breaks_line');
        }
        if (id.includes('\0')) {
            throw new SseError('id_holds_null');
        }
        return this.#with({ id });
    }

    /**
     * The same frame, naming its event `name`. An empty name is the default, `message`.
     *
     * @throws {SseError} `name_breaks_line` where `name` holds `\r` or `\n`
     */
    name(name: string): Frame {
        if (breaksLine(name)) {
            throw new SseError('name_breaks_line');
        }
        return this.#with({ name });
    }

    /**
     * The same frame, asking the client to wait `milliseconds` before it reconnects.
     *
     * @throws {SseError} `retry_too_long` where it is longer than `LONGEST_RETRY`, which a reader
     * ignores
     * @throws {RangeError} where it is negative or not whole
     */
    retry(milliseconds: number): Frame {
        checked(milliseconds);
        return this.#with({ retry: milliseconds });
    }

    /** The frame as the stream carries it, ending with the blank line that dispatches it. */
    write(): string {
        const { comment, retry, id, name, data } = this.#held;
        let wire = '';
        for (const line of comment === undefined ? [] : pieces(comment)) {
            wire += `:${written(line)}`;
        }
        if (retry !== undefined) {
            wire += `retry:${written(String(retry))}`;
        }
        if (id !== undefined) {
            wire += `id:${written(id)}`;
        }
        if (name !== undefined) {
            wire += `event:${written(name)}`;
        }
        for (const line of data === undefined ? [] : pieces(data)) {
            wire += `data:${written(line)}`;
        }
        return `${wire}\n`;
    }

    /** The frame as the stream carries it, as {@link Frame.write} writes it. */
    toString(): string {
        return this.write();
    }

    /** The same frame, with `fields` set. */
    #with(fields: Held): Frame {
        const frame = new Frame();
        Object.assign(frame.#held, this.#held, fields);
        return frame;
    }
}

/** Whether `text` holds what a reader ends a line at. */
function breaksLine(text: string): boolean {
    return /[\r\n]/u.test(text);
}

/**
 * The lines of `text` as a reader will split them: at `\r\n`, `\r` and `\n`, with an empty line
 * before, between or after each break.
 */
function pieces(text: string): string[] {
    return text.split(/\r\n|\r|\n/u);
}

/**
 * The rest of a field's line: the value after one space, which a reader takes off, so a value that
 * starts with a space keeps it. An empty value is written with no space.
 */
function written(value: string): string {
    return `${value === '' ? '' : ` ${value}`}\n`;
}
