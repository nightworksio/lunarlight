// WebFinger (RFC 7033): an account such as `alice@social.example` asked of its host, and the
// answer, a JRD, read and written.
//
// An account is found on the host its name ends in, and the answer names the actor's id by its
// `self` link. The answer may come from a host other than the actor's own, as where an account is
// named by its owner's domain and served by another, so nothing here holds the two to one origin:
// the actor's document is fetched next, and its id must be the URL it is fetched from.

import { lossy, lower, utf8 } from '@nightworksio/lunarlight-bytes';
import { HostName, type HttpRequest } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { refused } from './error.ts';
import { named, parsed } from './id.ts';
import { type Json } from '@nightworksio/lunarlight-json';
import { ACTIVITY_JSON, JRD_JSON, isActivityJson } from './media.ts';
import { type Body, isObject, Limits, member, object, required, text } from './read.ts';

/** Where a host answers WebFinger. */
export const WELL_KNOWN = '/.well-known/webfinger';

/** The relation of the link that names an actor's document. */
export const SELF = 'self';

/** The most bytes of a resource read: an account or a URL that names an actor is far shorter. */
export const MOST_RESOURCE = 2048;

/** The characters of an account's user that a URI does not hold as they are. */
const UNSAFE = /["#/<>?@[\\\]^`{|}]/;

/** An account: a user at a host, as `acct:` URIs (RFC 7565) write one. */
export class Account {
    /** The user, as it is written. */
    readonly user: string;
    /** The host, in lower case, with any port. */
    readonly host: string;

    private constructor(user: string, host: string) {
        this.user = user;
        this.host = host;
    }

    /**
     * The account `text` names: `acct:user@host`, `@user@host` as it is written in a post, or
     * `user@host`. The host is a host name, with any port, and is read in lower case; the user is
     * kept as it is written. Anything else is refused as `bad_resource`.
     */
    static parse(text: string): Account {
        if (utf8(text).length > MOST_RESOURCE) {
            throw refused('bad_resource');
        }
        const prefix = ['acct:', '@'].find((one) => text.startsWith(one)) ?? '';
        const bare = text.slice(prefix.length);
        const at = bare.lastIndexOf('@');
        const user = bare.slice(0, Math.max(at, 0));
        const host = bare.slice(at + 1);
        const plain = /^[!-~]+$/.test(user) && !UNSAFE.test(user);
        if (at < 0 || !plain || !writtenHost(host)) {
            throw refused('bad_resource');
        }
        return new Account(user, lower(host));
    }

    /** The account as an `acct:` URI. */
    uri(): string {
        return `acct:${this.user}@${this.host}`;
    }
}

/** Whether `host` is a host name, with any port of digits. */
function writtenHost(host: string): boolean {
    const colon = host.lastIndexOf(':');
    const name = colon < 0 ? host : host.slice(0, colon);
    const port = colon < 0 ? undefined : host.slice(colon + 1);
    return (port === undefined || /^\d{1,5}$/.test(port)) && HostName.is(name);
}

/** What WebFinger is asked about: an account, or a URL such as an actor's id, and its host. */
export class Resource {
    /** The account, where it is one. */
    readonly account: Account | undefined;
    /** The URL, as it is written, where it is one. */
    readonly url: string | undefined;
    /** The host it is asked of, in lower case, with any port. */
    readonly host: string;

    readonly #uri: string;

    private constructor(
        account: Account | undefined,
        url: string | undefined,
        host: string,
        uri: string,
    ) {
        this.account = account;
        this.url = url;
        this.host = host;
        this.#uri = uri;
    }

    /** The resource `account` is. */
    static ofAccount(account: Account): Resource {
        return new Resource(account, undefined, account.host, account.uri());
    }

    /**
     * The resource `text` names: a URL where it is an `https:` or `http:` one on a host name, and
     * an account otherwise, as {@link Account.parse} reads it. Anything else is refused as
     * `bad_resource`.
     */
    static parse(text: string): Resource {
        if (utf8(text).length > MOST_RESOURCE) {
            throw refused('bad_resource');
        }
        const scheme = ['https://', 'http://'].find((one) => lower(text).startsWith(one));
        if (scheme !== undefined) {
            // The URL parser reads `https:///x` as `https://x/`, so a host is taken only where it
            // is written where a host goes.
            const rest = text.slice(scheme.length);
            const url = rest.startsWith('/') || rest.startsWith('\\') ? undefined : parsed(text);
            if (url === undefined || !named(url) || url.username !== '' || url.password !== '') {
                throw refused('bad_resource');
            }
            return new Resource(undefined, text, url.host, text);
        }
        return Resource.ofAccount(Account.parse(text));
    }

    /** The URI a JRD names it by. */
    uri(): string {
        return this.#uri;
    }
}

/** `text` as a form writes it in a query: each byte but a letter, a digit and `*-._` escaped, and a space as `+`. */
function formed(text: string): string {
    return Array.from(utf8(text), (byte) => {
        const character = String.fromCodePoint(byte);
        if (/[A-Za-z0-9*\-._]/.test(character)) {
            return character;
        }
        return byte === 0x20 ? '+' : `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
    }).join('');
}

/** `text` as a form's query is read: a `+` is a space, an escape its byte, and bytes that are no UTF-8 as U+FFFD. */
function unformed(text: string): string {
    // Each byte is held as the character of its value, so an escape is read where it stands.
    const bytes = Array.from(utf8(text.replaceAll('+', ' ')), (byte) => String.fromCodePoint(byte));
    const unescaped = bytes
        .join('')
        .replace(/%([0-9a-fA-F]{2})/g, (_, escaped: string) =>
            String.fromCodePoint(Number.parseInt(escaped, 16)),
        );
    return lossy(Uint8Array.from(unescaped, (one) => Number(one.codePointAt(0))));
}

/**
 * The request asking the host of `resource` about it, for the links of `rels` alone where any are
 * named, saying it is sent by `agent`, and reading no more of the answer than `limits` read.
 */
export function request(
    resource: Resource,
    rels: readonly string[],
    agent: string,
    limits: Limits = new Limits(),
): HttpRequest {
    const query = [
        `resource=${formed(resource.uri())}`,
        ...rels.map((rel) => `rel=${formed(rel)}`),
    ].join('&');
    return {
        method: 'GET',
        url: `https://${resource.host}${WELL_KNOWN}?${query}`,
        headers: [
            ['Accept', SecretText.of(JRD_JSON)],
            ['User-Agent', SecretText.of(agent)],
        ],
        body: undefined,
        mostBytes: limits.bytes,
    };
}

/** What a request to WebFinger asks: its resource, and the relations of the links it asks for. */
export interface Asked {
    readonly resource: Resource;
    /** The relations asked for, none where it asks for every link. */
    readonly rels: readonly string[];
}

/**
 * What a request to {@link WELL_KNOWN} with the query `query` asks. One that names no resource is
 * refused as `missing`, and one that names one more than once, or one {@link Resource.parse}
 * refuses, as `bad_resource`.
 */
export function asked(query: string): Asked {
    const resources: string[] = [];
    const rels: string[] = [];
    for (const pair of query.split('&')) {
        if (pair === '') {
            continue;
        }
        const at = pair.indexOf('=');
        const key = unformed(at < 0 ? pair : pair.slice(0, at));
        const value = unformed(at < 0 ? '' : pair.slice(at + 1));
        if (key === 'resource') {
            resources.push(value);
        } else if (key === 'rel') {
            rels.push(value);
        }
    }
    const [resource, ...more] = resources;
    if (resource === undefined) {
        throw refused('missing');
    }
    if (more.length > 0) {
        throw refused('bad_resource');
    }
    return { resource: Resource.parse(resource), rels };
}

/** A link of a JRD. */
export class Link {
    readonly rel: string;
    /** Its target's media type, where it names one. */
    readonly kind: string | undefined;
    /** Its target, where it has one. */
    readonly href: string | undefined;
    /** Its URI template, as a subscribe link writes where to follow from, where it has one. */
    readonly template: string | undefined;

    /** A link of relation `rel`, with no type, target or template unless they are given. */
    constructor(rel: string, kind?: string, href?: string, template?: string) {
        this.rel = rel;
        this.kind = kind;
        this.href = href;
        this.template = template;
    }

    /** The link, its target of media type `kind`. */
    typed(kind: string): Link {
        return new Link(this.rel, kind, this.href, this.template);
    }

    /** The link, to `href`. */
    to(href: string): Link {
        return new Link(this.rel, this.kind, href, this.template);
    }

    /** The link, with the URI template `template`. */
    templated(template: string): Link {
        return new Link(this.rel, this.kind, this.href, template);
    }

    /** The link `node` is. */
    static read(node: Json): Link {
        if (!isObject(node)) {
            throw refused('shape');
        }
        return new Link(
            required(node, 'rel'),
            text(node, 'type'),
            text(node, 'href'),
            text(node, 'template'),
        );
    }
}

/** A JSON Resource Descriptor: what WebFinger answers of a resource. */
export class Jrd {
    readonly subject: string | undefined;
    readonly aliases: readonly string[];
    readonly links: readonly Link[];

    /** A JRD of `subject`, with no alias and no link unless they are given. */
    constructor(subject?: string, aliases: readonly string[] = [], links: readonly Link[] = []) {
        this.subject = subject;
        this.aliases = aliases;
        this.links = links;
    }

    /**
     * What WebFinger answers of `account`, whose actor has the id `actor`: the actor's id as an
     * alias, and as the target of a `self` link of ActivityPub JSON.
     */
    static ofActor(account: Account, actor: string): Jrd {
        return new Jrd(account.uri())
            .alias(actor)
            .link(new Link(SELF).typed(ACTIVITY_JSON).to(actor));
    }

    /** The JRD, with `alias` among its aliases. */
    alias(alias: string): Jrd {
        return new Jrd(this.subject, [...this.aliases, alias], this.links);
    }

    /** The JRD, with `link` among its links. */
    link(link: Link): Jrd {
        return new Jrd(this.subject, this.aliases, [...this.links, link]);
    }

    /**
     * The JRD `body` is, read within `limits`. A link that names no relation is refused, and so is
     * a member read that is not of its type; members that are not read, such as `properties`, may
     * be anything.
     */
    static read(body: Body, limits: Limits = new Limits()): Jrd {
        const root = object(body, limits);
        const links = member(root, 'links');
        if (links !== undefined && !Array.isArray(links)) {
            throw refused('shape');
        }
        const read = ((links ?? []) as readonly Json[]).map((link) => Link.read(link));
        const subject = text(root, 'subject');
        const aliases = member(root, 'aliases') ?? [];
        if (!Array.isArray(aliases) || !aliases.every((alias) => typeof alias === 'string')) {
            throw refused('shape');
        }
        return new Jrd(subject, aliases, read);
    }

    /**
     * The id of the actor it names: the target of its first `self` link whose type is ActivityPub
     * JSON, as servers write either of its two media types. One with no such link is refused as
     * `no_actor`.
     */
    actor(): string {
        const found = this.links.find(
            (link) => link.rel === SELF && isActivityJson(link.kind) && link.href !== undefined,
        );
        if (found?.href === undefined) {
            throw refused('no_actor');
        }
        return found.href;
    }

    /**
     * Whether it is an answer about `resource`: its subject or one of its aliases names it. An
     * account is compared without regard to case, as servers take an account's name in any case;
     * a URL is compared as it is written.
     */
    names(resource: Resource): boolean {
        const uri = resource.uri();
        const account = resource.account !== undefined;
        return [...(this.subject === undefined ? [] : [this.subject]), ...this.aliases].some(
            (named) => named === uri || (account && lower(named) === lower(uri)),
        );
    }

    /**
     * The JRD as JSON text, to be served as {@link JRD_JSON}: its subject, its aliases where it has
     * any, and its links, in the order RFC 7033 lists them, each link's template last, and what it
     * does not have left out, as the Rust crate writes it.
     */
    toJson(): string {
        return JSON.stringify({
            subject: this.subject,
            aliases: this.aliases.length > 0 ? this.aliases : undefined,
            links: this.links.map((link) => ({
                rel: link.rel,
                type: link.kind,
                href: link.href,
                template: link.template,
            })),
        });
    }
}
