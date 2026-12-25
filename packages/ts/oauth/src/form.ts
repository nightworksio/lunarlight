// The parameters of a request, in the order they are sent, written as
// `application/x-www-form-urlencoded`. OAuth writes a token request's body and an authorization
// request's query in this form (RFC 6749, appendix B): by default as the URL Standard writes it,
// and a token request's with RFC 3986's unreserved characters where its caller asks. A server
// decodes either alike, and one spelling for every language lets a vector hold the body itself.

import { percentEncode, percentForm } from '@nightworksio/lunarlight-http';
import { type Carried, Secret } from '@nightworksio/lunarlight-secret';

import { Failure } from './failure.ts';

/**
 * How a form's names and values are written. `form` is as the URL Standard writes a form, and
 * `URLSearchParams` with it: ASCII letters, digits and `*-._` kept, a space as `+`, and every other
 * byte as `%XX`, `~` among them. `unreserved` is as RFC 3986 writes a part of a URL (section 2.3):
 * its unreserved characters, ASCII letters, digits and `-._~`, kept, and every other byte as `%XX`,
 * a space as `%20` and `*` among them. A server decodes either alike; which one a request is
 * written in matters to a caller that holds the bytes it sends to a record, or signs them.
 */
export type Encoding = 'form' | 'unreserved';

/** `text` written as one name or value of a form, in `encoding`. */
export function encoded(text: string, encoding: Encoding): string {
    return encoding === 'form' ? percentForm(text) : percentEncode(text);
}

/**
 * Whether a request is written with the credentials it carries, to be sent, which refuses one that
 * is empty, or with each left empty, to be shown in a preview no client sends.
 */
export type Secrets = 'sent' | 'emptied';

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
     * The form with `name` set to `value`. A `bad_setting` where the name or a plain value is empty,
     * or the form has a parameter of that name already: OAuth refuses a request that names one twice
     * (RFC 6749, section 3.2). A credential that is empty is taken here, and refused where the form
     * is written to be sent, as {@link Form.with} says: a preview leaves every credential empty, so it
     * is written whatever one holds.
     */
    add(name: string, value: Value): Form {
        if (name === '' || value === '' || this.has(name)) {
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

    /**
     * The form as it is written with `secrets`: as it is, to be sent, or with each credential left
     * empty, to be shown. A `bad_setting` where it is to be sent and a credential is empty: a
     * parameter with no value is no credential at all.
     */
    with(secrets: Secrets): Form {
        return new Form(
            this.#pairs.map(([name, value]) => {
                if (!(value instanceof Secret)) {
                    return [name, value];
                }
                if (secrets === 'emptied') {
                    return [name, Secret.of('')];
                }
                if (value.expose() === '') {
                    throw new Failure('bad_setting');
                }
                return [name, value];
            }),
        );
    }

    /**
     * The form's credentials that are bound to hosts, each by its name and its hosts alone: what the
     * request that carries the form is held to, since the body it is written into is one text, which
     * carries no binding of theirs.
     */
    carried(): Carried[] {
        return this.#pairs.flatMap(([, value]) =>
            value instanceof Secret ? (value.carried() ?? []) : [],
        );
    }

    /** The form with the parameters `order` names first, in its order, and the rest after them, as {@link ordered} puts them. */
    ordered(order: readonly string[] | undefined): Form {
        return new Form(ordered(this.#pairs, order, ([name]) => name));
    }

    /** The parameters, written in `encoding`. */
    written(encoding: Encoding): string {
        return this.#pairs
            .map(([name, value]) => `${encoded(name, encoding)}=${encoded(sent(value), encoding)}`)
            .join('&');
    }
}

/**
 * `items` with those whose name `order` gives first, in the order it gives them, and every other
 * after them in the order it had. Each name's items stay in the order they had among themselves, so
 * a parameter given several times is written at its place as it was given; a name `order` gives
 * that no item has is passed over.
 */
export function ordered<T>(
    items: readonly T[],
    order: readonly string[] | undefined,
    name: (item: T) => string,
): readonly T[] {
    if (order === undefined) {
        return items;
    }
    const place = (item: T): number => {
        const at = order.indexOf(name(item));
        return at === -1 ? order.length : at;
    };
    // The sort is stable: what `order` does not place keeps its order.
    return [...items].sort((one, other) => place(one) - place(other));
}

/**
 * `names` as an order to write in, where it gives each name once: a name given twice has two
 * places, and is a `bad_setting`.
 */
export function order(names: readonly string[]): readonly string[] {
    if (names.some((name, at) => names.indexOf(name) !== at)) {
        throw new Failure('bad_setting');
    }
    return [...names];
}

/** A form being built, or the first failure in building it. */
export type Built = Form | Failure;

/** `form` changed by `change`, or the failure either holds. */
export function tried(form: Built, change: (form: Form) => Form): Built {
    if (form instanceof Failure) {
        return form;
    }
    try {
        return change(form);
    } catch (error) {
        return error as Failure;
    }
}

/** What `built` holds, or the failure it holds, thrown. */
export function held(built: Built): Form {
    if (built instanceof Failure) {
        throw built;
    }
    return built;
}
