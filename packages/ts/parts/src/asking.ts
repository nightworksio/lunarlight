// An answer that is asked for while a person types.

/**
 * How far an answer is.
 *
 * - `idle`: nothing was typed.
 * - `waiting`: a text is being typed, and is asked about once the person pauses.
 * - `checking`: it was asked about, and the answer is not there.
 * - `checked`: the answer is there.
 * - `failed`: no answer came, and nobody knows whether the text is right.
 */
export type State = 'idle' | 'waiting' | 'checking' | 'checked' | 'failed';

/** Every state. */
export const STATES: readonly State[] = ['idle', 'waiting', 'checking', 'checked', 'failed'];

/** What is to be done. Nothing is sent, and no time is waited, here. */
export interface Does {
    /** The question to drop, by its number: a client that can cancel it does. */
    readonly drops?: number;
    /** The question to ask: its number, and the text it is about. */
    readonly asks?: { readonly number: number; readonly text: string };
    /** The state to read aloud. */
    readonly says?: State;
}

/** A text that is typed, the question that is out about it, and the last good answer. */
export class Asking<A> {
    readonly #pauseMs: number;
    #state: State = 'idle';
    #said: State = 'idle';
    #text = '';
    #dueMs: number | undefined;
    #out: number | undefined;
    #asked = 0;
    #good: { readonly text: string; readonly answer: A } | undefined;

    /** A text is asked about once nothing was typed for `pauseMs` milliseconds. */
    constructor(pauseMs: number) {
        this.#pauseMs = pauseMs;
    }

    /** How far the answer to the text is. */
    get state(): State {
        return this.#state;
    }

    /**
     * The last answer there was and the text it is about, to be shown until a newer one is there. It
     * is the answer to what is typed where the state is `checked`, and an older one's otherwise.
     */
    get good(): { readonly text: string; readonly answer: A } | undefined {
        return this.#good;
    }

    /** When {@link tick} has something to do, where it will. */
    get dueMs(): number | undefined {
        return this.#dueMs;
    }

    /**
     * The field holds `text` at `nowMs`. A question that is out is dropped, and the text is asked
     * about once the person pauses. The same text again changes nothing.
     */
    typed(text: string, nowMs: number): Does {
        if (this.#state !== 'idle' && this.#text === text) {
            return {};
        }
        this.#text = text;
        return this.#wait(nowMs + this.#pauseMs);
    }

    /**
     * Asks about the same text once more, at `nowMs` already, as a person may after a question that
     * failed.
     */
    again(nowMs: number): Does {
        return { ...this.#wait(nowMs), ...this.tick(nowMs) };
    }

    #wait(untilMs: number): Does {
        this.#dueMs = untilMs;
        this.#state = 'waiting';
        return this.#drop();
    }

    #drop(): Does {
        const drops = this.#out;
        this.#out = undefined;
        return drops === undefined ? {} : { drops };
    }

    /** Asks the question that is due at `nowMs`, where one is. */
    tick(nowMs: number): Does {
        if (this.#dueMs === undefined || nowMs < this.#dueMs) {
            return {};
        }
        this.#dueMs = undefined;
        this.#asked += 1;
        this.#out = this.#asked;
        return { asks: { number: this.#asked, text: this.#text }, ...this.#enter('checking') };
    }

    /**
     * The question `number` was answered by `answer`. An answer to one that was dropped is passed
     * over, whenever it comes.
     */
    answered(number: number, answer: A): Does {
        if (this.#out !== number) {
            return {};
        }
        this.#good = { text: this.#text, answer };
        return this.#enter('checked');
    }

    /** The question `number` was not answered. The last good answer stays. */
    failed(number: number): Does {
        return this.#out === number ? this.#enter('failed') : {};
    }

    /** The field was emptied, or the form closed: nothing is asked, and no answer is held. */
    clear(): Does {
        this.#state = 'idle';
        this.#said = 'idle';
        this.#text = '';
        this.#dueMs = undefined;
        this.#good = undefined;
        return this.#drop();
    }

    /**
     * Comes to `state`, which is read aloud where it is not what was read last. A person who types on
     * while a question is out hears that it is being checked once, and then what came of it, and
     * nothing at each key.
     */
    #enter(state: 'checking' | 'checked' | 'failed'): Does {
        if (state !== 'checking') {
            this.#out = undefined;
        }
        this.#state = state;
        if (this.#said === state) {
            return {};
        }
        this.#said = state;
        return { says: state };
    }
}
