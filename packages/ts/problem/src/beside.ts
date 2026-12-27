import type { Said, Sentence } from '@nightworksio/lunarlight-said';
import { withheldSaid, withheldText, withheldTold } from '@nightworksio/lunarlight-secret';

/**
 * Where a problem stands with respect to being put right. It is of the one problem and not of its
 * code: the same failure is the reader's to mend today, and one they said they know of tomorrow.
 *
 * - `actionable`: the reader can put it right, where they read of it. What a problem is unless it
 *   says otherwise, and a document that has no `state` says it.
 * - `guided`: the reader has to act, somewhere else.
 * - `remediable`: whatever raised it can put it right itself, once it is told to.
 * - `unknown`: nobody knows what puts it right, and what to do says whom to ask.
 * - `suppressed`: the reader said that they know, and it is not shown again until it comes back.
 */
export type State = 'actionable' | 'guided' | 'remediable' | 'unknown' | 'suppressed';

const STATES: readonly State[] = ['actionable', 'guided', 'remediable', 'unknown', 'suppressed'];

/**
 * What a step came to: it was done, it was left out as it did not have to be done, it was begun and
 * not done, or one before it failed and it was not begun.
 */
export type Came = 'done' | 'skipped' | 'failed' | 'not_reached';

const CAME: readonly Came[] = ['done', 'skipped', 'failed', 'not_reached'];

/** What puts what a message says into the language of a reader, where it has words for it. */
export type Say = (said: Said) => string | undefined;

/** A remedy as a problem's document holds it. */
export interface RemedyDocument {
    readonly action: string;
    readonly place?: string;
    /** What the action says in no language, where it is a message. */
    readonly message?: { readonly action: ReturnType<Said['toJSON']> };
}

/** One thing the reader of a problem can do about it. */
export class Remedy {
    /** What to do. */
    readonly action: string;
    /** Where it is done, where the remedy names it, any credential in it withheld. */
    readonly place: string | undefined;
    /** What its action says in no language, where it is a sentence. */
    readonly said: Said | undefined;

    /**
     * The remedy `action`, phrased as something to do rather than something to know: a text, or a
     * sentence, whose id and arguments are kept for whoever shows it in another language, any
     * credential in an argument withheld.
     *
     * `place` is where it is done: a command to run, a page or a setting. It is the same in every
     * language, and is in the document, so it is for the problem's reader to see. An empty place is
     * none.
     *
     * @throws TypeError where the action is a message and no sentence, as a caller no checker reads
     * may hand over
     */
    constructor(action: string | Sentence, place?: string) {
        const kept =
            typeof action === 'string' ? { english: action, said: undefined } : keptOf(action);
        this.action = kept.english;
        this.said = kept.said;
        this.place = quoted(place);
    }

    /**
     * The remedy with its action in other words, or `undefined` where it is no message or `say` has
     * none for it.
     */
    translated(say: Say): Remedy | undefined {
        const { place, said } = this;
        const action = said === undefined ? undefined : withheldTold(said, say);
        return action === undefined
            ? undefined
            : Object.assign(new Remedy(action), { place, said });
    }

    /** The remedy as a problem's document holds it. */
    toJSON(): RemedyDocument {
        const { action, place, said } = this;
        return {
            action,
            ...(place === undefined ? {} : { place }),
            ...(said === undefined ? {} : { message: { action: said.toJSON() } }),
        };
    }
}

/**
 * `text` with any credential in it withheld, or nothing where it is empty: a member that is there
 * with nothing in it says less than none.
 */
export function quoted(text: string | undefined): string | undefined {
    return text === undefined || text === '' ? undefined : withheldText(text);
}

/**
 * `sentence` in English and in no language, any credential withheld from both.
 *
 * @throws TypeError where it is a message and no sentence, as a caller no checker reads may hand over
 */
export function keptOf(sentence: Sentence): Pick<Sentence, 'english' | 'said'> {
    return withheldSaid({ english: sentence.english, said: sentence.open() });
}

/** `word` where it is one of `every`, for a caller no checker reads. */
function oneOf<T extends string>(word: T, every: readonly T[], what: string): T {
    if (!every.includes(word)) {
        throw new TypeError(`there is no such ${what}: it is one of ${every.join(', ')}`);
    }
    return word;
}

/** What a step says beside its name and what it came to. */
export interface Stepped {
    /**
     * Why it came to that: a word of the application's own, the same in every language, such as
     * `unreachable`.
     */
    readonly because?: string | undefined;
    /** Whether what it did lasts: it reached somewhere that going back does not undo. */
    readonly lasting?: boolean | undefined;
}

/** A step as a problem's document holds it. */
export interface StepDocument {
    readonly name: string;
    readonly came: Came;
    readonly because?: string;
    readonly lasting?: true;
    /** What the name says in no language, where it is a message. */
    readonly message?: { readonly name: ReturnType<Said['toJSON']> };
}

/**
 * One step of work that a problem ended part-way, with what it came to.
 *
 * It is data beside the explanation, so a program reads what was done, and what cannot be undone,
 * without reading a sentence that was written for a person.
 */
export class Step {
    /** What the step is called. */
    readonly name: string;
    /** What it came to. */
    readonly came: Came;
    /** Why it came to that, where it says so. */
    readonly because: string | undefined;
    /** Whether what it did lasts. */
    readonly lasting: boolean;
    /** What its name says in no language, where it is a sentence. */
    readonly said: Said | undefined;

    /**
     * The step `name`, which `came` to that. A name is an id of the application's, the same in every
     * language, or a sentence, for a step a person reads in words. Any credential in it is withheld,
     * and in the word for why too, as a caller may have made either of what another system said.
     *
     * @throws TypeError where the name is a message and no sentence, or `came` is no word for what a
     * step came to, as a caller no checker reads may hand over
     */
    constructor(name: string | Sentence, came: Came, { because, lasting = false }: Stepped = {}) {
        const kept = typeof name === 'string' ? { english: name, said: undefined } : keptOf(name);
        this.name = withheldText(kept.english);
        this.said = kept.said;
        this.came = oneOf(came, CAME, 'word for what a step came to');
        this.because = quoted(because);
        this.lasting = lasting;
    }

    /**
     * The step with its name in other words, as it is where its name is an id, or `undefined` where
     * `say` has no words for it.
     */
    translated(say: Say): Step | undefined {
        const { came, said } = this;
        const name = said === undefined ? this.name : withheldTold(said, say);
        return name === undefined ? undefined : Object.assign(new Step(name, came, this), { said });
    }

    /** The step as a problem's document holds it. */
    toJSON(): StepDocument {
        const { name, came, because, lasting, said } = this;
        return {
            name,
            came,
            ...(because === undefined ? {} : { because }),
            ...(lasting ? { lasting } : {}),
            ...(said === undefined ? {} : { message: { name: said.toJSON() } }),
        };
    }
}

/** What a problem says beyond its explanation. */
export interface Beyond {
    readonly state: State;
    /** Where what to do is done. */
    readonly place: string | undefined;
    /** What else there is to do. */
    readonly others: readonly Remedy[];
    readonly steps: readonly Step[];
    /** Whether its document says that it has a detail. */
    readonly marking: boolean;
}

/** `state`, where it is one there is. */
export function stateOf(state: State): State {
    return oneOf(state, STATES, 'state');
}

/** What a problem that says nothing more has. */
export const NOTHING_MORE: Beyond = {
    state: 'actionable',
    place: undefined,
    others: [],
    steps: [],
    marking: false,
};

/** `beyond` in other words, or `undefined` where `say` has none for a part of it. */
export function beyondTranslated(beyond: Beyond, say: Say): Beyond | undefined {
    const others = whole(beyond.others.map((remedy) => remedy.translated(say)));
    const steps = whole(beyond.steps.map((step) => step.translated(say)));
    return others === undefined || steps === undefined ? undefined : { ...beyond, others, steps };
}

/** `parts` where each of them is there. */
function whole<T>(parts: readonly (T | undefined)[]): readonly T[] | undefined {
    const there = parts.filter((part) => part !== undefined);
    return there.length === parts.length ? there : undefined;
}
