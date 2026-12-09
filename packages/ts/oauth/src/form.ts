// The parameters of a request, in the order they are sent, written as
// `application/x-www-form-urlencoded`. OAuth writes a token request's body and an authorization
// request's query in this form (RFC 6749, appendix B), and one spelling for every language lets a
// vector hold the body itself.

import { percentForm } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';

import { Failure } from './failure.ts';

/** A parameter's value: plain, or a credential, which is shown as its redaction. */
export type Value = string | Secret;

/** The text a value sends. */
function sent(value: Value): string {
    return value instanceof Secret ? value.expose() : value;
}

/** Parameters, each name once but those given again; each change answers a new form. */
export class Form {
    readonly #pairs: readonly (readonly [string, Value])[];

    constructor(pairs: readonly (readonly [string, Value])[] = []) {
        this.#pairs = pairs;
    }

    /**
     * The form with `name` set to `value`. A `bad_setting` where the name or the value is empty, or
     * the form has a parameter of that name already: OAuth refuses a request that names one twice
     * (RFC 6749, section 3.2).
     */
    add(name: string, value: Value): Form {
        if (name === '' || sent(value) === '' || this.has(name)) {
            throw new Failure('bad_setting');
        }
        return new Form([...this.#pairs, [name, value]]);
    }

    /**
     * The form with `name` given again, as a token exchange gives each of its resources and
     * audiences (RFC 8693, section 2.1). A `bad_setting` where the value is empty.
     */
    again(name: string, value: string): Form {
        if (value === '') {
            throw new Failure('bad_setting');
        }
        return new Form([...this.#pairs, [name, value]]);
    }

    /** Whether it has a parameter named `name`. */
    has(name: string): boolean {
        return this.#pairs.some(([named]) => named === name);
    }

    /**
     * Every parameter of `other` after its own, where none of them names one it has: a
     * `bad_setting` otherwise. A name `other` gives twice it keeps twice. It is not named `then`,
     * which would make a form a promise's look-alike that `await` calls.
     */
    followedBy(other: Form): Form {
        if (other.#pairs.some(([name]) => this.has(name))) {
            throw new Failure('bad_setting');
        }
        return new Form([...this.#pairs, ...other.#pairs]);
    }

    /** The parameters, written. */
    written(): string {
        return this.#pairs
            .map(([name, value]) => `${percentForm(name)}=${percentForm(sent(value))}`)
            .join('&');
    }
}
