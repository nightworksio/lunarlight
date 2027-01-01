// NodeInfo: what software a server runs and how many use it, found through the discovery document
// at `WELL_KNOWN`, read and written.
//
// Servers write versions 1.0 to 2.2 of the schema, and the newest that a server lists is read. The
// members every version has alike are read: what a server leaves out is left out, and none is
// guessed.

import { refused } from './error.ts';
import type { HttpRequest } from '@nightworksio/lunarlight-http';
import {
    type Json,
    JsonError,
    Limits as JsonLimits,
    NewValue,
    parseUnique,
} from '@nightworksio/lunarlight-json';
import { append, thrownAs } from '@nightworksio/lunarlight-shared';
import {
    type Body,
    isObject,
    Limits,
    count,
    member,
    object,
    required,
    strings,
    text,
} from './read.ts';
import { identified } from './request.ts';

/** The member of the metadata that names the server. */
const NODE_NAME = 'nodeName';

/** Where a server lists its NodeInfo documents. */
export const WELL_KNOWN = '/.well-known/nodeinfo';

/** The schemas read, newest first, by the version each names. */
export const VERSIONS: readonly string[] = ['2.2', '2.1', '2.0', '1.1', '1.0'];

/** What a schema's relation starts with, before its version. */
const SCHEMA = 'http://nodeinfo.diaspora.software/ns/schema/';

/** The media type a NodeInfo document is asked for as. */
const JSON_TYPE = 'application/json';

/**
 * The version of a schema `rel` names, where it names one that is read. The relation is written
 * over HTTP; some servers write it over HTTPS, which is read as the same.
 */
function version(rel: string): string | undefined {
    const secure = SCHEMA.replace('http:', 'https:');
    const schema = [SCHEMA, secure].find((one) => rel.startsWith(one));
    const rest = schema === undefined ? undefined : rel.slice(schema.length);
    return VERSIONS.find((one) => one === rest);
}

/**
 * A `GET` of `url`, asking for JSON, saying it is sent by `agent`, reading no more than `limits`
 * read: http's `HeaderError` where `agent` cannot be written as one header.
 */
function asking(url: string, agent: string, limits: Limits): HttpRequest {
    return identified('GET', url, ['Accept', JSON_TYPE], agent, limits.mostBytes());
}

/** The request for `host`'s discovery document, saying it is sent by `agent`, reading no more of the answer than `limits` read. */
export function discover(host: string, agent: string, limits: Limits = new Limits()): HttpRequest {
    return asking(`https://${host}${WELL_KNOWN}`, agent, limits);
}

/** Where a server's NodeInfo document is, by its discovery document. */
export class Located {
    /** The version of its schema. */
    readonly version: string;
    /** Where it is. */
    readonly href: string;

    private constructor(version: string, href: string) {
        this.version = version;
        this.href = href;
    }

    /**
     * Where the newest schema that `body`, a discovery document read within `limits`, lists is.
     * Links that are not of their type are refused as `shape`, and a document that lists no schema
     * that is read as `no_schema`.
     */
    static read(body: Body, limits: Limits = new Limits()): Located {
        const root = object(body, limits);
        const links = member(root, 'links');
        if (links === undefined) {
            throw refused('no_schema');
        }
        if (!Array.isArray(links)) {
            throw refused('shape');
        }
        const found: Located[] = [];
        for (const link of links as readonly Json[]) {
            if (!isObject(link)) {
                throw refused('shape');
            }
            const rel = text(link, 'rel');
            const href = text(link, 'href');
            const named = rel === undefined ? undefined : version(rel);
            if (named !== undefined && href !== undefined) {
                found.push(new Located(named, href));
            }
        }
        for (const newest of VERSIONS) {
            const located = found.find((one) => one.version === newest);
            if (located !== undefined) {
                return located;
            }
        }
        throw refused('no_schema');
    }

    /** The request for it, saying it is sent by `agent`, reading no more of the answer than `limits` read. */
    fetch(agent: string, limits: Limits = new Limits()): HttpRequest {
        return asking(this.href, agent, limits);
    }
}

/** The software a server runs. */
export interface Software {
    /** Its name, in lower case as the schema writes it, such as `mastodon`. */
    readonly name: string;
    readonly version: string | undefined;
    /** Where its source is, where the server says. */
    readonly repository: string | undefined;
    /** Its home page, where the server says. */
    readonly homepage: string | undefined;
}

/** How many use a server, as far as it says. */
export interface Usage {
    readonly users: number | undefined;
    /** Its users active in the last six months. */
    readonly activeHalfYear: number | undefined;
    /** Its users active in the last month. */
    readonly activeMonth: number | undefined;
    /** The posts made on it. */
    readonly localPosts: number | undefined;
}

/** What a server's NodeInfo document says of it. */
export class NodeInfo {
    /** The version of the schema it is written in. */
    readonly version: string;
    readonly software: Software;
    /** The protocols it speaks, such as `activitypub`. */
    readonly protocols: readonly string[];
    /** Whether anyone may sign up, where it says. */
    readonly openRegistrations: boolean | undefined;
    readonly usage: Usage;
    /** Its name, as its `metadata.nodeName` gives it, where it does. */
    readonly nodeName: string | undefined;

    constructor(fields: Omit<NodeInfo, 'toJson' | 'toJsonSorted'>) {
        this.version = fields.version;
        this.software = fields.software;
        this.protocols = fields.protocols;
        this.openRegistrations = fields.openRegistrations;
        this.usage = fields.usage;
        this.nodeName = fields.nodeName;
    }

    /**
     * The document `body` is, read within `limits`.
     *
     * The protocols are a list from version 2.0 on, and before that an object of the ones it takes
     * in and the ones it sends out, which are read as one list. A document that names no version
     * or no software's name is refused as `missing`, and a member read that is not of its type as
     * `shape`.
     */
    static read(body: Body, limits: Limits = new Limits()): NodeInfo {
        const root = object(body, limits);
        // A document with no software has no software's name, which is refused as missing.
        const found = member(root, 'software');
        const software: Software = {
            name: required(found, 'name'),
            version: text(found, 'version'),
            repository: text(found, 'repository'),
            homepage: text(found, 'homepage'),
        };
        const open = member(root, 'openRegistrations');
        const protocols = protocolsOf(member(root, 'protocols'));
        if (open !== undefined && typeof open !== 'boolean') {
            throw refused('shape');
        }
        const usage = member(root, 'usage');
        const users = member(usage, 'users');
        const counted: Usage = {
            users: count(users, 'total'),
            activeHalfYear: count(users, 'activeHalfyear'),
            activeMonth: count(users, 'activeMonth'),
            localPosts: count(usage, 'localPosts'),
        };
        const metadata = member(root, 'metadata');
        const nodeName = isObject(metadata) ? text(metadata, NODE_NAME) : undefined;
        return new NodeInfo({
            version: required(root, 'version'),
            software,
            protocols,
            openRegistrations: open,
            usage: counted,
            nodeName,
        });
    }

    /**
     * The document as JSON text, written in schema 2.1, to be served at the `href` of
     * {@link links}: its members in the order the schema lists them, as the Rust crate writes it.
     *
     * The server's own `metadata` follows its `nodeName`, each entry a name and its value, in the
     * order given, as the crate's `to_json_with` writes it. An entry named `nodeName`, or named as
     * an entry before it, is left out: readers differ on which of a key written twice they keep.
     */
    toJson(metadata: readonly (readonly [string, NewValue])[] = []): string {
        const { software, usage } = this;
        const own: (readonly [string, NewValue])[] =
            this.nodeName === undefined ? [] : [[NODE_NAME, NewValue.string(this.nodeName)]];
        for (const entry of metadata) {
            const [name] = entry;
            if (name !== NODE_NAME && own.every(([held]) => held !== name)) {
                own.push(entry);
            }
        }
        // The metadata is the last member, and is written as the crate writes it, in the order
        // given: an object built of it would put a key that reads as an index before the others.
        const head = JSON.stringify({
            version: '2.1',
            software: {
                name: software.name,
                version: software.version,
                repository: software.repository,
                homepage: software.homepage,
            },
            protocols: this.protocols,
            services: { inbound: [], outbound: [] },
            openRegistrations: this.openRegistrations ?? false,
            usage: {
                users: {
                    total: usage.users,
                    activeHalfyear: usage.activeHalfYear,
                    activeMonth: usage.activeMonth,
                },
                localPosts: usage.localPosts,
            },
        });
        return `${head.slice(0, -1)},"metadata":${NewValue.object(own).compact()}}`;
    }

    /**
     * The document as {@link toJson} writes it, with the members of every object sorted by key, the
     * metadata given and the objects within it included, as the crate's `to_json_sorted_with`
     * writes it: for a server whose document is compared byte for byte with one a writer of sorted
     * maps made.
     *
     * It is written as RFC 8785 writes a value: keys in the order of their UTF-16 code units, as
     * `<` compares strings, and every number as ECMAScript writes the double it reads as, so a
     * metadata number given as `1.50` is written `1.5`. A raw value is read, and its objects sorted
     * too. Metadata that has no form so written is refused: as `repeated` for an object in it with
     * a key more than once, which RFC 8785 has no order for and readers differ on; as `shape` for a
     * number past the largest double, or an integer that no double holds; and as `not_json` for a
     * raw value or a number that is not JSON.
     */
    toJsonSorted(metadata: readonly (readonly [string, NewValue])[] = []): string {
        return sorted(this.toJson(metadata));
    }
}

/**
 * `text`, a document written here, written again as RFC 8785 writes it, as the crate's
 * `to_json_sorted_with` does. The text is read whole however long and deep its metadata makes it,
 * and a key written twice is refused before any number is read.
 */
function sorted(text: string): string {
    try {
        return parseUnique(
            text,
            new JsonLimits(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER),
        ).canonical();
    } catch (error) {
        // The JSON reader and writer refuse with a `JsonError`, and nothing else.
        const { kind } = thrownAs(error, JsonError);
        if (kind === 'repeated') {
            throw refused('repeated');
        }
        throw refused(kind === 'overflow' || kind === 'inexact' ? 'shape' : 'not_json');
    }
}

/** The protocols `found` lists: a list, or an object of the ones taken in and sent out. */
function protocolsOf(found: Json | undefined): readonly string[] {
    if (found === undefined) {
        return [];
    }
    if (Array.isArray(found)) {
        return strings(found);
    }
    if (!isObject(found)) {
        throw refused('shape');
    }
    const both: string[] = [];
    for (const side of ['inbound', 'outbound']) {
        const listed = member(found, side);
        if (listed !== undefined) {
            append(both, strings(listed));
        }
    }
    // A protocol listed both ways, one right after the other, is one.
    return both.reduce<string[]>((kept, one) => (kept.at(-1) === one ? kept : [...kept, one]), []);
}

/** The discovery document of a server whose NodeInfo document, in schema 2.1, is at `href`, to be served at {@link WELL_KNOWN}. */
export function links(href: string): string {
    return JSON.stringify({ links: [{ rel: `${SCHEMA}2.1`, href }] });
}
