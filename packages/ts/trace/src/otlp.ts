// What every OTLP export is written of: the resource that made what it carries, and the scope, the
// library, that wrote it down. An export is one resource and one scope, as a service is one process
// and writes through one library, and what it carries in their order.

import { type Attribute, type Scrub, type Value, scrubbedAll } from './attribute.ts';
import { Limits } from './limits.ts';

/** The key of the attribute that names the service, which OTLP asks every resource for. */
export const SERVICE = 'service.name';

/** The name of the scope a tracer, a meter and a logger write under unless given another. */
export const SCOPE = 'lunarlight-trace';

/**
 * The service that made what an export carries: its name, and what else it says of itself, such as
 * its version and where it runs, each through a redactor.
 */
export class Resource {
    /** What it says of itself, its name first. */
    readonly attributes: readonly Attribute[];

    private constructor(attributes: readonly Attribute[]) {
        this.attributes = attributes;
    }

    /**
     * The service `service`, saying each of `told` of itself beside its name, each value passed
     * through `scrub` as an attribute is and kept to as much as `limits` say.
     */
    static of(
        scrub: Scrub,
        limits: Limits,
        service: string,
        told: Iterable<readonly [string, Value]>,
    ): Resource {
        const [attributes] = scrubbedAll(
            scrub,
            [[SERVICE, service], ...told],
            limits.mostAttributes(),
            limits.mostValue(),
        );
        return new Resource(attributes);
    }
}

/** The library that wrote down what an export carries: its name, and its version where it says one. */
export class Scope {
    /** Its name. */
    readonly name: string;
    /** Its version, where it says one. */
    readonly version: string | undefined;

    /** The library `name`, of the version `version` where one is said. */
    constructor(name: string = SCOPE, version?: string) {
        this.name = name;
        this.version = version;
    }
}

/**
 * What a tracing, a metering and a logging are each told of the service before they start, written
 * once: its name, the redactor every text passes through, what it says of itself, the scope its
 * records are written under and how much is kept.
 */
export class Described {
    readonly service: string;
    readonly scrub: Scrub;
    readonly #told: (readonly [string, Value])[] = [];
    scope: Scope = new Scope();
    limits: Limits = new Limits();

    /** The service `service`, its texts through `scrub`, under the scope and within the limits of the defaults. */
    constructor(service: string, scrub: Scrub) {
        this.service = service;
        this.scrub = scrub;
    }

    /** The service says `key` of `value` of itself. */
    told(key: string, value: Value): void {
        this.#told.push([key, value]);
    }

    /** The resource it is written as, each value through its redactor. */
    resource(): Resource {
        return Resource.of(this.scrub, this.limits, this.service, this.#told.splice(0));
    }

    /** Its service, its scope and its limits: its resource's values are the redactor's to see first. */
    toJSON(): object {
        return { service: this.service, scope: this.scope, limits: this.limits };
    }
}
