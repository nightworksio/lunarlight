// An actor's document, and the key a signature names, read from the document its id names.
//
// A signature names its key by an id, and the key is fetched from that id's document. What the
// document says is believed only of itself: a document is the one it was fetched as only where its
// `id` is that URL, and a key is an actor's only where that actor's own document lists it. Servers
// publish a key in one of three ways, and each is read:
//
// - in the actor's own document, under `publicKey`, the key's id being the actor's with a fragment
//   such as `#main-key`;
// - in a document of the key's own, which names its `owner`; the owner's document must then list
//   the key before the owner is taken to hold it;
// - at a URL of the key's own that answers a stub of its actor, whose id is the actor's and not the
//   key's; that actor's own document must then list the key, as for a key's own document.
//
// A key's owner is on the key's own origin: no document can hand a key to an actor on another
// server.

import { refused } from './error.ts';
import { fetching } from './fetch.ts';
import { documentOf } from './id.ts';
import type { HttpRequest } from '@nightworksio/lunarlight-http';
import { type Json, type JsonObject } from '@nightworksio/lunarlight-json';
import { PublicKey } from './keys.ts';
import {
    type Body,
    isObject,
    type Rules,
    idOf,
    member,
    reference,
    required,
    streams,
    text,
} from './read.ts';

/** The types Activity Streams gives an actor. */
export const ACTOR_TYPES: readonly string[] = [
    'Application',
    'Group',
    'Organization',
    'Person',
    'Service',
];

/** Whether `node` is an actor, by its `type`. */
function acting(node: JsonObject): boolean {
    const kind = member(node, 'type');
    return typeof kind === 'string' && ACTOR_TYPES.includes(kind);
}

/** The keys `actor` lists under `publicKey`: one object, or a list of them. */
function listed(actor: JsonObject): readonly (Json | undefined)[] {
    const keys = member(actor, 'publicKey');
    if (Array.isArray(keys)) {
        return keys as readonly Json[];
    }
    // An actor that lists no key lists one with no id, which nothing takes.
    if (keys === undefined || isObject(keys)) {
        return [keys];
    }
    throw refused('shape');
}

/** The id a listed key has, where it is an object with one. */
function keyIdOf(key: Json | undefined): string | undefined {
    const id = isObject(key) ? key.member('id') : undefined;
    return typeof id === 'string' ? id : undefined;
}

/** The owner a listed key names, where it names one. */
function ownerOf(key: Json | undefined): string | undefined {
    return isObject(key) ? idOf(key.member('owner')) : undefined;
}

/** A key an actor lists, as its document writes it. */
export class ActorKey {
    readonly id: string;
    readonly owner: string | undefined;
    readonly pem: string;

    constructor(id: string, owner: string | undefined, pem: string) {
        this.id = id;
        this.owner = owner;
        this.pem = pem;
    }

    /** The public key its PEM holds. */
    publicKey(): PublicKey {
        return PublicKey.fromPem(this.pem);
    }
}

/** An actor, as its own document describes it. */
export class Actor {
    readonly id: string;
    /** Its type: one of {@link ACTOR_TYPES}. */
    readonly kind: string;
    readonly preferredUsername: string | undefined;
    readonly name: string | undefined;
    /** Its own inbox, which an answer to it alone goes to. */
    readonly inbox: string;
    /** Its server's shared inbox, where its server has one on its origin. */
    readonly sharedInbox: string | undefined;
    readonly outbox: string | undefined;
    readonly followers: string | undefined;
    readonly following: string | undefined;
    readonly keys: readonly ActorKey[];

    private constructor(fields: Omit<Actor, 'delivered'>) {
        this.id = fields.id;
        this.kind = fields.kind;
        this.preferredUsername = fields.preferredUsername;
        this.name = fields.name;
        this.inbox = fields.inbox;
        this.sharedInbox = fields.sharedInbox;
        this.outbox = fields.outbox;
        this.followers = fields.followers;
        this.following = fields.following;
        this.keys = fields.keys;
    }

    /**
     * The actor whose document `body` is, fetched from `id`, read within `rules`.
     *
     * Its inbox is taken only on the actor's own origin, so no document can have its reader
     * deliver elsewhere; its shared inbox is taken where it is on that origin too, from
     * `endpoints.sharedInbox` or, as some servers write it, from `sharedInbox`. A key it lists
     * without an id or a PEM is passed over.
     */
    static read(body: Body, id: string, rules: Rules): Actor {
        const root = streams(body, rules);
        if (rules.ids.origin(id) === undefined) {
            throw refused('bad_id');
        }
        if (text(root, 'id') !== id) {
            throw refused('misnamed');
        }
        const kind = required(root, 'type');
        if (!ACTOR_TYPES.includes(kind)) {
            throw refused('not_actor');
        }
        const own = (found: string | undefined): string | undefined =>
            found !== undefined && rules.ids.sameOrigin(found, id) ? found : undefined;
        const inbox = own(text(root, 'inbox'));
        if (inbox === undefined) {
            throw refused('no_inbox');
        }
        const endpoints = member(root, 'endpoints');
        if (endpoints !== undefined && !isObject(endpoints)) {
            throw refused('shape');
        }
        const shared = text(endpoints, 'sharedInbox') ?? text(root, 'sharedInbox');
        const keys = listed(root).flatMap((key) => {
            const keyId = keyIdOf(key);
            const pem = isObject(key) ? key.member('publicKeyPem') : undefined;
            return keyId === undefined || typeof pem !== 'string'
                ? []
                : [new ActorKey(keyId, ownerOf(key), pem)];
        });
        return new Actor({
            id,
            kind,
            preferredUsername: text(root, 'preferredUsername'),
            name: text(root, 'name'),
            inbox,
            sharedInbox: own(shared),
            outbox: reference(root, 'outbox'),
            followers: reference(root, 'followers'),
            following: reference(root, 'following'),
            keys,
        });
    }

    /** Where what is addressed to its followers is delivered to it: its server's shared inbox, or else its own. */
    delivered(): string {
        return this.sharedInbox ?? this.inbox;
    }
}

/** The key `keyId`, which `actor`'s own document lists: made here alone, as its document was read. */
let listedBy: (keyId: string, actor: string, publicKey: PublicKey) => Owned;

/**
 * A key, and the actor it is known to be held by: by the actor's own document, as {@link key} and
 * {@link Claimed.confirm} read it, or by the word of a caller that {@link Owned.kept} it from one.
 */
export class Owned {
    readonly keyId: string;
    /** The actor that holds it. */
    readonly actor: string;
    readonly key: PublicKey;
    /**
     * Whether the caller {@link Owned.kept} it, where a document read for this delivery would say
     * that the actor lists it.
     */
    readonly isKept: boolean;

    // No caller makes one as a document's: that is what tells a kept key from a confirmed one.
    static {
        listedBy = (keyId, actor, publicKey) => new Owned(keyId, actor, publicKey, false);
    }

    private constructor(keyId: string, actor: string, publicKey: PublicKey, isKept: boolean) {
        this.keyId = keyId;
        this.actor = actor;
        this.key = publicKey;
        this.isKept = isKept;
    }

    /**
     * The key `keyId`, which the caller keeps as `actor`'s from an earlier delivery, so that a
     * delivery signed with it is checked with no fetch.
     *
     * No document is read here, so the caller vouches for what one said: that `keyId`, `actor` and
     * `publicKey` are the three of one `Owned` that {@link key} or {@link Claimed.confirm} gave,
     * kept together since where no stranger writes. A key taken from anywhere else, such as a
     * {@link Claimed} no owner confirmed or the delivery itself, lets whoever holds it sign as
     * `actor`.
     *
     * What needs no document is held as a confirmation holds it: the key's id is one `rules` take,
     * refused as `bad_id` where it is not, and the actor is on its origin, refused as `misnamed`
     * where it is not. Whether the actor lists the key still is not known, which
     * {@link Owned.isKept} says: where a delivery does not hold under a kept key, fetch the key
     * again before the delivery is refused.
     */
    static kept(keyId: string, actor: string, publicKey: PublicKey, rules: Rules): Owned {
        if (rules.ids.origin(keyId) === undefined) {
            throw refused('bad_id');
        }
        if (!rules.ids.sameOrigin(actor, keyId)) {
            throw refused('misnamed');
        }
        return new Owned(keyId, actor, publicKey, true);
    }
}

/** A key whose document names its owner, which the owner's own document must list before the owner is taken to hold it. */
export class Claimed {
    readonly keyId: string;
    /** The actor the key's document names as its owner. */
    readonly owner: string;
    readonly key: PublicKey;

    constructor(keyId: string, owner: string, key: PublicKey) {
        this.keyId = keyId;
        this.owner = owner;
        this.key = key;
    }

    /** The request for the owner's document, as {@link fetching} makes it. */
    fetch(rules: Rules, agent: string): HttpRequest {
        return fetching(this.owner, rules, agent);
    }

    /** The key, held by its owner, where `body`, the owner's own document, lists it, with no other owner. */
    confirm(body: Body, rules: Rules): Owned {
        const root = streams(body, rules);
        if (text(root, 'id') !== this.owner) {
            throw refused('misnamed');
        }
        if (!acting(root)) {
            throw refused('not_actor');
        }
        const lists = listed(root).some((key) => {
            const owner = ownerOf(key);
            return keyIdOf(key) === this.keyId && (owner === undefined || owner === this.owner);
        });
        if (!lists) {
            throw refused('unconfirmed');
        }
        return listedBy(this.keyId, this.owner, this.key);
    }
}

/** What the document a key's id names says of the key: held by the actor whose document it is, or claimed by an owner who must confirm it. */
export type Found = Owned | Claimed;

/**
 * The key `root` is the own document of, served at its id where `named` says so, which names its
 * owner: an actor on the same origin, who must list the key in its own document.
 */
function ownKey(root: JsonObject, named: boolean, keyId: string, rules: Rules): Claimed {
    if (!named) {
        throw refused('misnamed');
    }
    const owner = reference(root, 'owner');
    if (owner === undefined) {
        throw refused('no_key');
    }
    if (!rules.ids.sameOrigin(owner, keyId)) {
        throw refused('misnamed');
    }
    const pem = text(root, 'publicKeyPem');
    if (pem === undefined) {
        throw refused('no_key');
    }
    return new Claimed(keyId, owner, PublicKey.fromPem(pem));
}

/**
 * What `body`, the document `keyId` names, fetched from {@link documentOf} it, says of the key,
 * read within `rules`.
 */
export function key(body: Body, keyId: string, rules: Rules): Found {
    const root = streams(body, rules);
    if (rules.ids.origin(keyId) === undefined) {
        throw refused('bad_id');
    }
    const fetched = documentOf(keyId);
    const id = text(root, 'id');
    if (id === undefined) {
        throw refused('misnamed');
    }
    if (member(root, 'publicKey') === undefined) {
        return ownKey(root, id === fetched, keyId, rules);
    }
    if (!acting(root)) {
        throw refused('not_actor');
    }
    // A key the actor does not list has no owner and no PEM, so it is refused as one with no key.
    const found = listed(root).find((one) => keyIdOf(one) === keyId);
    const owner = ownerOf(found);
    if (owner !== undefined && owner !== id) {
        throw refused('misnamed');
    }
    const pem = text(found, 'publicKeyPem');
    if (pem === undefined) {
        throw refused('no_key');
    }
    const publicKey = PublicKey.fromPem(pem);
    if (id === fetched) {
        return listedBy(keyId, id, publicKey);
    }
    // A stub of the actor, served at the key's own URL: the actor it names must list the key in its
    // own document.
    if (!rules.ids.sameOrigin(id, keyId)) {
        throw refused('misnamed');
    }
    return new Claimed(keyId, id, publicKey);
}
