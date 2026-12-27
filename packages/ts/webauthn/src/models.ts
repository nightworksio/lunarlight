// The authenticator models a relying party takes, as the Rust crate's `Models` holds them: what the
// FIDO Metadata Service says of each, or what the relying party says itself.
//
// A root given for a format vouches for every model any of them made: a chain to it says who made
// an authenticator, and not that it is the model its AAGUID names. A `Model` holds that model's own
// roots, so an attestation is checked to the roots of the model it names and to no other's, and
// what was reported of the model, so one that was revoked or compromised is refused.
//
// A model is found by the AAGUID the authenticator data names, or, for a security key of the FIDO
// U2F protocol, which has none, by the identifier of its attestation certificate's key: the SHA-1 of
// that key as section 4.2.1.2 of RFC 5280 takes it. Where two models of the list are named alike,
// both must stand, and a chain may reach a root of either.
//
// What a model was reported as stands however old the report is and whatever was reported after it:
// an update that mends a model reaches the authenticators whose owners installed it, and an
// attestation does not say which those are.

import { jsonObject, same, secondsOf, utf8 } from '@nightworksio/lunarlight-bytes';
import type { x509 } from '@nightworksio/lunarlight-crypto';
import { base64, fromLowerHex, hex } from '@nightworksio/lunarlight-encoding';
import { uuidText } from '@nightworksio/lunarlight-http';

import {
    MOST_CONFIGURATION_BYTES,
    MOST_MODEL_KEYS,
    MOST_MODEL_ROOTS,
    MOST_MODELS,
} from './bounds.ts';
import { fromUuid } from './encoding.ts';
import { readOr, refuse } from './error.ts';
import { JsonObject } from './object.ts';
import { root } from './root.ts';

/**
 * What FIDO reports of a model (`AuthenticatorStatus`, FIDO Metadata Service version 3.1, section
 * 3.1.4), each by the name it writes, those that say how a model was certified first and those that
 * speak against it last.
 */
export const MODEL_STATUSES = [
    'NOT_FIDO_CERTIFIED',
    'SELF_ASSERTION_SUBMITTED',
    'FIDO_CERTIFIED',
    'FIDO_CERTIFIED_L1',
    'FIDO_CERTIFIED_L1plus',
    'FIDO_CERTIFIED_L2',
    'FIDO_CERTIFIED_L2plus',
    'FIDO_CERTIFIED_L3',
    'FIDO_CERTIFIED_L3plus',
    'FIPS140_CERTIFIED_L1',
    'FIPS140_CERTIFIED_L2',
    'FIPS140_CERTIFIED_L3',
    'FIPS140_CERTIFIED_L4',
    'UPDATE_AVAILABLE',
    'USER_VERIFICATION_BYPASS',
    'ATTESTATION_KEY_COMPROMISE',
    'USER_KEY_REMOTE_COMPROMISE',
    'USER_KEY_PHYSICAL_COMPROMISE',
    'REVOKED',
] as const;

/** A status of a model, by the name FIDO writes. */
export type ModelStatus = (typeof MODEL_STATUSES)[number];

/**
 * The statuses a model is refused for unless the relying party says otherwise: each FIDO has a
 * relying party assume a raised risk for, and `REVOKED`, for which a model is refused whatever the
 * relying party says.
 */
export const REFUSED_STATUSES: readonly ModelStatus[] = [
    'USER_VERIFICATION_BYPASS',
    'ATTESTATION_KEY_COMPROMISE',
    'USER_KEY_REMOTE_COMPROMISE',
    'USER_KEY_PHYSICAL_COMPROMISE',
    'REVOKED',
];

/** What an attestation names its authenticator's model by: an AAGUID, or its key's identifier. */
export type Named =
    { readonly aaguid: Uint8Array<ArrayBuffer> } | { readonly key: Uint8Array<ArrayBuffer> };

/** What a model holds. */
export interface ModelMembers {
    readonly aaguid?: Uint8Array<ArrayBuffer> | undefined;
    readonly keys?: readonly Uint8Array<ArrayBuffer>[];
    readonly roots: readonly x509.Certificate[];
    readonly statuses?: readonly ModelStatus[];
    readonly description?: string | undefined;
}

/**
 * One model of authenticator: what names it, the roots its attestations are checked to, and what
 * was reported of it.
 */
export class Model {
    /** Its AAGUID, 16 bytes, where it has one. */
    readonly aaguid: Uint8Array<ArrayBuffer> | undefined;
    /**
     * The identifiers of its attestation certificates' keys, 20 bytes each, where it is a security
     * key of the FIDO U2F protocol, which is named by them.
     */
    readonly keys: readonly Uint8Array<ArrayBuffer>[];
    /** The certificates its attestations are checked to. */
    readonly roots: readonly x509.Certificate[];
    /**
     * What was reported of it, each once, in the order of {@link MODEL_STATUSES}. A status not read
     * here is not among them.
     */
    readonly statuses: readonly ModelStatus[];
    /** What its vendor calls it, in English, where it says. */
    readonly description: string | undefined;

    /**
     * The model `members` make, with nothing reported of it where they say nothing: for one the
     * relying party vouches for itself, as one FIDO's metadata does not list. It throws a
     * `WebAuthnError` of `models` where the AAGUID is not 16 bytes or a key's identifier not 20.
     */
    constructor({ aaguid, keys = [], roots, statuses = [], description }: ModelMembers) {
        if ((aaguid?.length ?? 16) !== 16 || keys.some((key) => key.length !== 20)) {
            refuse('models');
        }
        this.aaguid = aaguid;
        this.keys = Object.freeze([...keys]);
        this.roots = Object.freeze([...roots]);
        this.statuses = onceEach(statuses);
        this.description = description;
        Object.freeze(this);
    }

    /** Whether `named` names it. @internal */
    is(named: Named): boolean {
        return 'aaguid' in named
            ? this.aaguid !== undefined && same(this.aaguid, named.aaguid)
            : this.keys.some((key) => same(key, named.key));
    }
}

/** What a list of models holds beside them. */
interface Kept {
    readonly refused: readonly ModelStatus[];
    readonly number: number | undefined;
    readonly nextUpdate: string | undefined;
}

/**
 * The models a relying party takes, and what it refuses one for.
 *
 * It is read from FIDO's metadata by `MetadataService`, made by hand, or both; it is kept as JSON,
 * the same in every language; and it is handed to a relying party as its `models`. A list FIDO
 * published is good until the day it said its next would be there, and vouches for nothing after it.
 */
export class Models {
    /** Its models. */
    readonly models: readonly Model[];
    /** The statuses a model is refused for, in the order of {@link MODEL_STATUSES}. */
    readonly refused: readonly ModelStatus[];
    /** The serial number of the metadata it was read from, where it was, which the next one read must not be below. */
    readonly number: number | undefined;
    /** The day its next issue is there at the latest, as `2027-01-01`, where it was read from metadata. */
    readonly nextUpdate: string | undefined;

    private constructor(models: readonly Model[], kept: Kept) {
        this.models = Object.freeze([...models]);
        this.refused = kept.refused;
        this.number = kept.number;
        this.nextUpdate = kept.nextUpdate;
        Object.freeze(this);
    }

    /** A list of `models`, which refuses one for any of {@link REFUSED_STATUSES}. */
    static of(models: readonly Model[] = []): Models {
        return Models.published(models, undefined, undefined);
    }

    /** The list metadata of `number` holds, whose next issue is due on `nextUpdate`. @internal */
    static published(
        models: readonly Model[],
        number: number | undefined,
        nextUpdate: string | undefined,
    ): Models {
        return new Models(models, { refused: REFUSED_STATUSES, number, nextUpdate });
    }

    /** The same list, `model` in it too. */
    and(model: Model): Models {
        return new Models([...this.models, model], this);
    }

    /**
     * The same list, holding only the models `fit` answers `true` for, as those of a few AAGUIDs,
     * or those certified at a level the relying party asks for.
     */
    only(fit: (model: Model) => boolean): Models {
        return new Models(this.models.filter(fit), this);
    }

    /**
     * The same list, refusing a model for `statuses`, in place of {@link REFUSED_STATUSES}, and for
     * `REVOKED` whatever they are.
     */
    refusing(statuses: readonly ModelStatus[]): Models {
        const { number, nextUpdate } = this;
        const refused = onceEach([...statuses, 'REVOKED']);
        return new Models(this.models, { refused, number, nextUpdate });
    }

    /**
     * Whether it still stands at `now`: the day of its next issue, where it names one, is not over
     * in UTC. It throws a `RangeError` where `now` is no moment a timestamp holds.
     */
    standsAt(now: Date): boolean {
        const seconds = secondsOf(now);
        if (seconds === undefined) {
            throw new RangeError('the time is not one a timestamp holds');
        }
        // A moment is written with its day first, and days are in order as texts are.
        const today = new Date(seconds * 1000).toISOString().slice(0, 10);
        return today <= (this.nextUpdate ?? today);
    }

    /** Whether `model` is refused for what was reported of it. */
    refuses(model: Model): boolean {
        return model.statuses.some((status) => this.refused.includes(status));
    }

    /**
     * The roots an attestation that names its model by `named` is checked to at `now`: those of
     * every model of that name, none of which may be refused. @internal
     */
    rootsFor(named: Named, now: Date): x509.Certificate[] {
        if (!this.standsAt(now)) {
            return refuse('models_expired');
        }
        const ofThatName = this.models.filter((model) => model.is(named));
        if (ofThatName.length === 0) {
            return refuse('model');
        }
        if (ofThatName.some((model) => this.refuses(model))) {
            return refuse('model_status');
        }
        return ofThatName.flatMap((model) => model.roots);
    }

    /**
     * The list as JSON, for the caller to keep: an object of its members by name, in the order of
     * their names, each root written once and named by its place. All that FIDO publishes is some
     * half a megabyte, of the `MOST_CONFIGURATION_BYTES` a list and a configuration are read from;
     * {@link Models.only} makes it as small as the models taken.
     */
    toJson(): string {
        return JSON.stringify(this.written());
    }

    /** The list as the value its JSON writes. @internal */
    written(): Readonly<Record<string, unknown>> {
        const places = new Map<string, number>();
        const place = (certificate: x509.Certificate): number => {
            const written = base64(certificate.der());
            const at = places.get(written) ?? places.size;
            places.set(written, at);
            return at;
        };
        const models = this.models.map((model) => ({
            aaguid: model.aaguid === undefined ? null : uuidText(model.aaguid),
            description: model.description ?? null,
            keys: model.keys.map((key) => hex(key)),
            roots: model.roots.map(place),
            statuses: model.statuses,
        }));
        return {
            models,
            next_update: this.nextUpdate ?? null,
            number: this.number ?? null,
            refused: this.refused,
            roots: [...places.keys()],
        };
    }

    /**
     * The list {@link Models.toJson} wrote. It throws a `WebAuthnError` of `models` where the JSON
     * is longer than `MOST_CONFIGURATION_BYTES`, or is not an object of the members it writes, each
     * of its type; names a status, a day or a root that is none; or holds more than `MOST_MODELS`
     * models, or a model of more than `MOST_MODEL_ROOTS` roots or `MOST_MODEL_KEYS` keys.
     */
    static fromJson(json: string | Uint8Array): Models {
        const bytes = typeof json === 'string' ? utf8(json) : json;
        if (bytes.length > MOST_CONFIGURATION_BYTES) {
            return refuse('models');
        }
        return Models.read(jsonObject(bytes, true));
    }

    /** The list `value` is, each integer in it read exact, as {@link Models.fromJson} reads it. @internal */
    static read(value: unknown): Models {
        const members = exactly(value, MEMBERS);
        const roots = members
            .list('roots')
            .map((written) =>
                typeof written === 'string'
                    ? readOr('models', () => root(written))
                    : refuse('models'),
            );
        const listed = members.list('models');
        if (listed.length > MOST_MODELS) {
            return refuse('models');
        }
        const models = listed.map((model) => readModel(model, roots));
        const number =
            members.value('number') === null ? undefined : Number(members.integer('number', U32));
        const nextUpdate =
            members.value('next_update') === null
                ? undefined
                : (day(members.text('next_update')) ?? refuse('models'));
        return Models.published(models, number, nextUpdate).refusing(statuses(members, 'refused'));
    }
}

/** The members a list is written as. */
const MEMBERS: readonly string[] = ['models', 'next_update', 'number', 'refused', 'roots'];

/** The members a model is written as. */
const MODEL_MEMBERS: readonly string[] = ['aaguid', 'description', 'keys', 'roots', 'statuses'];

/** The numbers a `u32` holds, which the serial number of metadata is. */
export const U32: readonly [bigint, bigint] = [0n, 0xff_ff_ff_ffn];

/** The members of the object `value` is, where they are `names` and no other. */
function exactly(value: unknown, names: readonly string[]): JsonObject {
    const members = JsonObject.of(value, 'models');
    return members.names().every((name) => names.includes(name)) ? members : members.refuse();
}

/** The model `value` writes, its roots among `roots`. */
function readModel(value: unknown, roots: readonly x509.Certificate[]): Model {
    const members = exactly(value, MODEL_MEMBERS);
    const places = members.list('roots');
    if (places.length > MOST_MODEL_ROOTS) {
        return members.refuse();
    }
    return new Model({
        aaguid:
            members.value('aaguid') === null
                ? undefined
                : (fromUuid(members.text('aaguid')) ?? members.refuse()),
        keys: keyIdentifiers(members.value('keys')) ?? members.refuse(),
        roots: places.map((place) =>
            // A place is read exact, so one written as anything but an integer is none.
            typeof place === 'bigint'
                ? (roots[Number(place)] ?? members.refuse())
                : members.refuse(),
        ),
        statuses: statuses(members, 'statuses'),
        description:
            members.value('description') === null ? undefined : members.text('description'),
    });
}

/** The statuses the list `name` of `members` names, each one read here. */
function statuses(members: JsonObject, name: string): ModelStatus[] {
    return members
        .list(name)
        .map((written) => MODEL_STATUSES.find((status) => status === written) ?? members.refuse());
}

/** Those of `statuses`, each once, in the order of {@link MODEL_STATUSES}. */
function onceEach(statuses: readonly ModelStatus[]): readonly ModelStatus[] {
    return Object.freeze(MODEL_STATUSES.filter((status) => statuses.includes(status)));
}

/**
 * The key identifiers `value` lists, `MOST_MODEL_KEYS` at most, each 20 bytes in lower-case
 * hexadecimal, as the FIDO Metadata Statement has it, or nothing where it is no such list. @internal
 */
export function keyIdentifiers(value: unknown): Uint8Array<ArrayBuffer>[] | undefined {
    if (!Array.isArray(value) || value.length > MOST_MODEL_KEYS) {
        return undefined;
    }
    const read: Uint8Array<ArrayBuffer>[] = [];
    for (const written of value as readonly unknown[]) {
        const key = typeof written === 'string' ? fromLowerHex(written) : undefined;
        if (key?.length !== 20) {
            return undefined;
        }
        read.push(key);
    }
    return read;
}

/** `text`, where it is a day as ISO 8601 writes one: `2027-01-01`. @internal */
export function day(text: string): string | undefined {
    // A day no month has is read as one of the next, which is written otherwise, as is every day
    // that is not spelled in this one way.
    const at = new Date(`${text}T00:00:00Z`);
    return !Number.isNaN(at.getTime()) && at.toISOString().slice(0, 10) === text ? text : undefined;
}
