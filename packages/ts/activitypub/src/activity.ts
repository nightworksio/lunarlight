// An activity, read for who sent it and what it is about.

import { refused } from './error.ts';
import { type Json } from '@nightworksio/lunarlight-json';
import {
    type Body,
    isObject,
    type Rules,
    member,
    reference,
    required,
    streams,
    text,
} from './read.ts';

/** What an activity is about: an id alone, or an object it carries, read one level deep, as an `Undo` carries the `Follow` it undoes. */
export class ActivityObject {
    readonly id: string | undefined;
    /** Its type, where it is carried and has one. */
    readonly kind: string | undefined;
    /** The actor it names, where it is carried and names one. */
    readonly actor: string | undefined;
    /** The id of what it is about in turn, where it is carried and names one. */
    readonly object: string | undefined;

    constructor(id?: string, kind?: string, actor?: string, object?: string) {
        this.id = id;
        this.kind = kind;
        this.actor = actor;
        this.object = object;
    }

    /** What `node` is: an id, or an object carried. */
    static read(node: Json): ActivityObject {
        if (typeof node === 'string') {
            return new ActivityObject(node);
        }
        if (!isObject(node)) {
            throw refused('shape');
        }
        return new ActivityObject(
            text(node, 'id'),
            text(node, 'type'),
            reference(node, 'actor'),
            reference(node, 'object'),
        );
    }
}

/** An activity: its type, its own id where it has one, the actor that sends it, and what it is about. */
export class Activity {
    /** Its type, such as `Create`, `Follow` or `Undo`. */
    readonly kind: string;
    readonly id: string | undefined;
    /** The id of the actor that sends it. */
    readonly actor: string;
    readonly object: ActivityObject | undefined;

    constructor(
        kind: string,
        id: string | undefined,
        actor: string,
        object: ActivityObject | undefined,
    ) {
        this.kind = kind;
        this.id = id;
        this.actor = actor;
        this.object = object;
    }

    /**
     * The activity `body` is, read within `rules`. Its actor and its id are taken only as strings:
     * an activity whose actor is an object carries a description of that actor, which no signature
     * over the activity makes true.
     */
    static read(body: Body, rules: Rules): Activity {
        const root = streams(body, rules);
        const kind = required(root, 'type');
        const id = text(root, 'id');
        const actor = required(root, 'actor');
        const object = member(root, 'object');
        return new Activity(
            kind,
            id,
            actor,
            object === undefined ? undefined : ActivityObject.read(object),
        );
    }
}
