// What a tracing and a logging are both told before they start: the service, the collector what
// they keep is sent to, the redactor each text passes through, and how much is kept.

import type { Scrub, Value } from './attribute.ts';
import type { Endpoint } from './export.ts';
import type { Limits } from './limits.ts';
import { Described, type Scope } from './otlp.ts';
import { Queue, type Queued } from './queue.ts';

/**
 * How a service is told of and where what it keeps is sent, before it is given the host's clock:
 * what {@link Tracing} and {@link Logging} are both made of. It shows its service, its endpoint as
 * it shows itself, its scope and its limits.
 */
export abstract class Sending {
    readonly #endpoint: Endpoint;
    readonly #described: Described;

    /**
     * Of the service `service`, sending what it keeps to `endpoint`, each text of it passed through
     * `scrub` first: a redactor that knows the application's secrets, beside the rules that ship.
     * Everything is written under this package's scope, and every limit is the default.
     */
    constructor(service: string, endpoint: Endpoint, scrub: Scrub) {
        this.#endpoint = endpoint;
        this.#described = new Described(service, scrub);
    }

    /**
     * The same, saying `key` of `value` of the service in every request: its version, where it runs.
     * The value passes through the redactor as each other value does.
     */
    resource(key: string, value: Value): this {
        this.#described.told(key, value);
        return this;
    }

    /** The same, keeping as much as `limits` say. */
    limits(limits: Limits): this {
        this.#described.limits = limits;
        return this;
    }

    /** The same, writing everything under `scope`: the library that writes it, where it is not this package. */
    scope(scope: Scope): this {
        this.#described.scope = scope;
        return this;
    }

    /** Its service, its endpoint, its scope and its limits. */
    toJSON(): object {
        return { ...this.#described.toJSON(), endpoint: this.#endpoint };
    }

    /** What it was told of the service, its redactor and its limits. */
    protected described(): Described {
        return this.#described;
    }

    /** A queue of what `queued` says, of the length its limits allow, sent to its endpoint. */
    protected queue<R>(queued: Queued<R>): Queue<R> {
        const described = this.#described;
        return new Queue(
            queued,
            described.limits,
            this.#endpoint,
            described.resource(),
            described.scope,
        );
    }
}
