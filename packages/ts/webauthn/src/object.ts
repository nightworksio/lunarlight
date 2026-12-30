// The members of a JSON object a browser or a caller hands over, each read as its type or refused
// with the kind of what is read, as the Rust crate reads one with serde_json: a member that is
// missing or not of its type is refused by the read that asks for it, and by nothing else.

import { jsonMembers, jsonObject } from '@nightworksio/lunarlight-shared';

import { bytesOf, integer } from './encoding.ts';
import { type Kind, refuse } from './error.ts';

/** The members of a JSON object, each read as its type, or a refusal of the object's kind. */
export class JsonObject {
    readonly #members: Readonly<Record<string, unknown>>;
    readonly #kind: Kind;

    private constructor(members: Readonly<Record<string, unknown>> | undefined, kind: Kind) {
        this.#members = members ?? refuse(kind);
        this.#kind = kind;
    }

    /**
     * The object `json` writes in at most `most` bytes, each integer in it read exact, as
     * serde_json reads one, or a refusal of `kind`.
     */
    static read(json: Uint8Array, most: number, kind: Kind): JsonObject {
        return new JsonObject(json.length > most ? undefined : jsonObject(json, true), kind);
    }

    /** The members of the object `value` is, or a refusal of `kind`. */
    static of(value: unknown, kind: Kind): JsonObject {
        return new JsonObject(jsonMembers(value), kind);
    }

    /** The names of the members. */
    names(): string[] {
        return Object.keys(this.#members);
    }

    /** The member `name` as it is, `null` included, or nothing where it is not written. */
    value(name: string): unknown {
        return this.#member(name);
    }

    /** The member `name` as a text. */
    text(name: string): string {
        const value = this.#member(name);
        return typeof value === 'string' ? value : this.refuse();
    }

    /** The member `name` as a truth value. */
    flag(name: string): boolean {
        const value = this.#member(name);
        return typeof value === 'boolean' ? value : this.refuse();
    }

    /** The member `name` as a list. */
    list(name: string): readonly unknown[] {
        const value = this.#member(name);
        return Array.isArray(value) ? value : this.refuse();
    }

    /** The member `name` as an object. */
    object(name: string): JsonObject {
        return JsonObject.of(this.#member(name), this.#kind);
    }

    /** The member `name` as an integer from `least` to `most`, written as one. */
    integer(name: string, range: readonly [bigint, bigint]): bigint {
        return integer(this.#member(name), range) ?? this.refuse();
    }

    /** The `fewest` to `most` bytes the member `name` writes in base64url. */
    bytes(name: string, fewest?: number, most?: number): Uint8Array<ArrayBuffer> {
        return bytesOf(this.#member(name), this.#kind, fewest, most);
    }

    /**
     * The member `name`, where the object holds it as its own: a name such as `constructor` reads
     * nothing it inherits, as Rust's map of the object holds nothing it was not written.
     */
    #member(name: string): unknown {
        return Object.hasOwn(this.#members, name) ? this.#members[name] : undefined;
    }

    /** Refuses the object, for a check of what was read. */
    refuse(): never {
        return refuse(this.#kind);
    }
}
