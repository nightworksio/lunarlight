import type { Pattern } from './pattern.ts';
import type { Step } from './syntax.ts';

/** The steps that may read the next byte of a text, and the state after each byte. */
interface State {
    readonly steps: readonly Step[];
    /** Whether one of the patterns may have been found. */
    readonly found: boolean;
    readonly next: State[];
}

/**
 * The most states there are at once. A text that is written to need more makes them again, which is
 * slower and no less linear.
 */
const MOST_STATES = 500;

/**
 * Whether one of many patterns may be in a text.
 *
 * Nearly every line has nothing to remove, and this says so at one look at each byte, for all of the
 * patterns at once. Where it says that there may be something, each of them is searched for.
 */
export class Filter {
    readonly #first: readonly Step[];
    #start: State | undefined;
    /** Every state, by the numbers of its steps. */
    readonly #states = new Map<string, State>();
    readonly #numbers = new Map<Step, number>();

    constructor(patterns: readonly Pattern[]) {
        this.#first = patterns.map((pattern) => pattern.first);
    }

    test(text: Uint8Array): boolean {
        let state = (this.#start ??= this.#state(this.#first));
        for (const byte of text) {
            if (state.found) {
                break;
            }
            state = state.next[byte] ??= this.#after(state, byte);
        }
        return state.found;
    }

    #after({ steps }: State, byte: number): State {
        // Stryker disable next-line MethodExpression: more steps only make the filter say "may be" more often, which is slower and finds the same.
        const next = steps.filter((step) => step.like(byte)).flatMap((step) => step.next);
        return this.#state([...next, ...this.#first]);
    }

    /** The state before a byte that any of `steps` may read. A start and an end may be anywhere. */
    #state(steps: readonly Step[]): State {
        const reached = new Set(steps);
        for (const step of reached) {
            if (step.is !== 'byte') {
                step.next.forEach((next) => reached.add(next));
            }
        }
        const all = Array.from(reached);
        const name = all.map((step) => this.#number(step)).join();
        const known = this.#states.get(name);
        // Stryker disable next-line BlockStatement: a state made again answers as the one that is known, at the cost of making it.
        if (known) {
            return known;
        }
        // Stryker disable next-line ConditionalExpression,EqualityOperator,BlockStatement: forgetting the states bounds memory; making them again answers the same.
        if (this.#states.size === MOST_STATES) {
            // Stryker disable next-line CallExpression: forgetting the states bounds memory; making them again answers the same.
            this.#states.clear();
            this.#start = undefined;
        }
        const found = all.some((step) => step.is === 'match');
        // Stryker disable next-line MethodExpression,ConditionalExpression: a step that reads no byte is like none, so keeping it changes nothing.
        const state = { steps: all.filter((step) => step.is === 'byte'), found, next: [] };
        // Stryker disable next-line CallExpression: a state that is not kept is made again where it is needed, and answers the same.
        this.#states.set(name, state);
        return state;
    }

    #number(step: Step): number {
        const number = this.#numbers.get(step) ?? this.#numbers.size;
        this.#numbers.set(step, number);
        return number;
    }
}
