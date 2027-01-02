// What this package answers for a vector of `vectors/activitypub/`, here and inside workerd. Each
// case's kind is its first directory, as `vectors/activitypub/` and the Rust crate's runner say;
// what is not given is `null`.

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type HttpRequest, httpRequest } from '@nightworksio/lunarlight-http';
import { NewValue } from '@nightworksio/lunarlight-json';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { floatSeconds } from '@nightworksio/lunarlight-units';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    Activity,
    Actor,
    Claimed,
    Ids,
    Inbox,
    Owned,
    PublicKey,
    type Rules,
    documentOf,
    fetching,
    key,
    media,
    nodeinfo,
    outbox,
    rules as ruled,
    signingJwk,
    webfinger,
} from '../src/index.ts';

/** The places a refusal names beside its kind: http's, of a header. */
export { headerPlaces as places } from '../../tools/vectors.ts';

/** A wait of `nanos` in seconds, as the Rust runner writes it with `Duration::as_secs_f64`. */
function secondsOf(nanos: bigint | undefined): number | null {
    return nanos === undefined ? null : floatSeconds(nanos);
}

/** What this package answers for `input`, a case of the kind `kind`, and of `sort` within it. */
export async function answer(input: Fields): Promise<unknown> {
    const { kind, sort, ...rest } = fields(input);
    const given = fields(rest);
    switch (kind) {
        case 'id':
            return id(given);
        case 'media':
            return media.isActivityJson(
                optional(fields(given, ['content_type', 'reading'])['content_type'] ?? undefined),
                given['reading'] === 'lenient' ? 'lenient' : 'strict',
            );
        case 'actor':
            return actor(given);
        case 'key':
            return keyed(given);
        case 'activity':
            return activity(given);
        case 'inbox':
            return inbox(given);
        case 'webfinger':
            return finger(text(sort), given);
        case 'nodeinfo':
            return node(text(sort), given);
        case 'outbox':
            return delivered(text(sort), given);
        default:
            throw new TypeError(`no such kind of case: ${String(kind)}`);
    }
}

/** The rules an input states, each `false` where it is left out. */
function rulesOf(value: unknown): Rules {
    const { http, ports, assumed } = fields(value ?? {}, ['http', 'ports', 'assumed']);
    let ids = new Ids();
    if (http === true) {
        ids = ids.withHttp();
    }
    if (ports === true) {
        ids = ids.withPorts();
    }
    return ruled({ ids, context: assumed === true ? 'assumed' : 'required' });
}

function id(input: Fields): unknown {
    const { id: named, rules } = fields(input, ['id', 'rules']);
    const origin = rulesOf(rules).ids.origin(text(named));
    if (origin === undefined) {
        throw Object.assign(new Error('bad_id'), { kind: 'bad_id' });
    }
    return { origin, document: documentOf(text(named)) };
}

function actor(input: Fields): unknown {
    const { id: named, body, rules } = fields(input, ['id', 'body', 'rules']);
    const read = Actor.read(text(body), text(named), rulesOf(rules));
    return {
        id: read.id,
        type: read.kind,
        preferred_username: read.preferredUsername ?? null,
        name: read.name ?? null,
        inbox: read.inbox,
        shared_inbox: read.sharedInbox ?? null,
        delivered: read.delivered(),
        outbox: read.outbox ?? null,
        followers: read.followers ?? null,
        following: read.following ?? null,
        keys: read.keys.map((one) => ({ id: one.id, owner: one.owner ?? null })),
    };
}

function held(actorId: string, claimed: boolean, publicKey: PublicKey): unknown {
    return {
        actor: actorId,
        claimed,
        key: { type: publicKey.kind(), bits: publicKey.bits() },
    };
}

function keyed(input: Fields): unknown {
    const { key_id, body, owner, rules } = fields(input, ['key_id', 'body', 'owner', 'rules']);
    const rule = rulesOf(rules);
    const found = key(text(body), text(key_id), rule);
    if (!(found instanceof Claimed)) {
        return held(found.actor, false, found.key);
    }
    if (owner === undefined) {
        return { actor: found.owner, claimed: true, key: null };
    }
    const owned = found.confirm(text(owner), rule);
    return held(owned.actor, true, owned.key);
}

function activity(input: Fields): unknown {
    const { body, rules } = fields(input, ['body', 'rules']);
    const read = Activity.read(text(body), rulesOf(rules));
    const object = read.object;
    return {
        type: read.kind,
        id: read.id ?? null,
        actor: read.actor,
        object:
            object === undefined
                ? null
                : {
                      id: object.id ?? null,
                      type: object.kind ?? null,
                      actor: object.actor ?? null,
                      object: object.object ?? null,
                  },
    };
}

/** The key kept from an earlier delivery, or the one the documents of a case hold for `keyId`. */
function ownedOf(given: Fields, keyId: string, rules: Rules): Owned {
    if (given['kept'] !== undefined) {
        const kept = fields(given['kept'], ['key_id', 'actor', 'pem']);
        return Owned.kept(
            text(kept['key_id']),
            text(kept['actor']),
            PublicKey.fromPem(text(kept['pem'])),
            rules,
        );
    }
    const found = key(text(given['key_document']), keyId, rules);
    return found instanceof Claimed ? found.confirm(text(given['owner_document']), rules) : found;
}

async function inbox(input: Fields): Promise<unknown> {
    const given = fields(input, [
        'host',
        'method',
        'path',
        'headers',
        'body',
        'now',
        'key_document',
        'owner_document',
        'kept',
        'window',
        'rules',
    ]);
    const rules = rulesOf(given['rules']);
    const headers = list(given['headers']).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)] as const;
    });
    const seconds = (given['window'] ?? 300) as number;
    const signed = await new Inbox(text(given['host'])).within(seconds * 1000).check(
        {
            method: text(given['method']),
            path: text(given['path']),
            headers,
            body: text(given['body']),
        },
        new StoppedClock(new Date(text(given['now']))),
    );
    const asked = signed.fetch(rules, 'vectors');
    if (asked.url.expose() !== documentOf(signed.keyId())) {
        throw new Error(`the key is fetched from ${asked.url.expose()}`);
    }
    const verified = await signed.verify(ownedOf(given, signed.keyId(), rules), rules);
    return {
        actor: verified.actor,
        key_id: signed.keyId(),
        type: verified.activity.kind,
        name: verified.name,
    };
}

function finger(sort: string, input: Fields): unknown {
    switch (sort) {
        case 'request': {
            const { resource, rels, agent } = fields(input, ['resource', 'rels', 'agent']);
            const asked = webfinger.request(
                webfinger.Resource.parse(text(resource)),
                list(rels).map(text),
                optional(agent) ?? 'vectors',
            );
            return { url: asked.url.expose() };
        }
        case 'asked': {
            const { query } = fields(input, ['query']);
            const { resource, rels } = webfinger.asked(text(query));
            return { resource: resource.uri(), host: resource.host, rels };
        }
        case 'written': {
            const { body } = fields(input, ['body']);
            return webfinger.Jrd.read(text(body)).toJson();
        }
        default: {
            const { body, resource } = fields(input, ['body', 'resource', 'rules']);
            const jrd = webfinger.Jrd.read(text(body));
            const named = optional(resource);
            let actorId: string | null;
            try {
                actorId = jrd.actor();
            } catch {
                actorId = null;
            }
            return {
                subject: jrd.subject ?? null,
                aliases: jrd.aliases,
                links: jrd.links.map((link) => ({
                    rel: link.rel,
                    type: link.kind ?? null,
                    href: link.href ?? null,
                    template: link.template ?? null,
                })),
                actor: actorId,
                names: named === undefined ? null : jrd.names(webfinger.Resource.parse(named)),
            };
        }
    }
}

function node(sort: string, input: Fields): unknown {
    if (sort === 'links') {
        const { href } = fields(input, ['href']);
        return nodeinfo.links(text(href));
    }
    if (sort === 'ordered') {
        const { body, order, metadata } = fields(input, ['body', 'order', 'metadata']);
        const own = list(metadata).map((entry): [string, NewValue] => {
            const [name, value] = list(entry);
            return [text(name), NewValue.raw(text(value))];
        });
        const info = nodeinfo.NodeInfo.read(text(body));
        switch (order) {
            case 'schema':
                return info.toJson(own);
            case 'sorted':
                return info.toJsonSorted(own);
            default:
                throw new TypeError(`no such order as ${String(order)}`);
        }
    }
    const { body, metadata } = fields(input, ['body', 'resource', 'rules', 'metadata']);
    if (sort === 'written') {
        const own = list(metadata).map((entry): [string, NewValue] => {
            const [name, value] = list(entry);
            return [text(name), NewValue.raw(JSON.stringify(value))];
        });
        return nodeinfo.NodeInfo.read(text(body)).toJson(own);
    }
    if (sort === 'located') {
        const located = nodeinfo.Located.read(text(body));
        return { version: located.version, href: located.href };
    }
    const info = nodeinfo.NodeInfo.read(text(body));
    return {
        version: info.version,
        software: {
            name: info.software.name,
            version: info.software.version ?? null,
            repository: info.software.repository ?? null,
            homepage: info.software.homepage ?? null,
        },
        protocols: info.protocols,
        open_registrations: info.openRegistrations ?? null,
        usage: {
            users: info.usage.users ?? null,
            active_half_year: info.usage.activeHalfYear ?? null,
            active_month: info.usage.activeMonth ?? null,
            local_posts: info.usage.localPosts ?? null,
        },
        node_name: info.nodeName ?? null,
    };
}

async function delivered(sort: string, input: Fields): Promise<unknown> {
    if (sort === 'outcome') {
        const { status, headers } = fields(input, ['status', 'headers']);
        const answered = outbox.outcome({
            status: status as number,
            headers: list(headers).map((pair) => {
                const [name, value] = list(pair);
                return [text(name), text(value)] as const;
            }),
            body: new Uint8Array(),
        });
        return {
            outcome: answered.kind,
            retry_after: answered.kind === 'later' ? secondsOf(answered.retryAfter) : null,
            status: answered.kind === 'refused' ? answered.status : null,
        };
    }
    const given = fields(input, [
        'inbox',
        'url',
        'body',
        'id',
        'key_id',
        'key',
        'now',
        'agent',
        'rules',
        'message',
    ]);
    const rules = rulesOf(given['rules']);
    const made: HttpRequest =
        sort === 'sign'
            ? httpRequest({
                  method: 'POST',
                  url: SecretText.of(text(given['url'])),
                  body: text(given['body']),
              })
            : sort === 'deliver'
              ? outbox.delivery(
                    text(given['inbox']),
                    text(given['body']),
                    rules.ids,
                    text(given['agent']),
                )
              : fetching(text(given['id']), rules, text(given['agent']));
    const signing = await signingJwk(Secret.of(JSON.stringify(given['key'])));
    // A case signed by RFC 9421 says `message`; the rest are signed by the draft.
    const signed = await (given['message'] === true ? outbox.signMessage : outbox.sign)(
        made,
        text(given['key_id']),
        signing,
        new StoppedClock(new Date(text(given['now']))),
    );
    return {
        method: signed.method,
        url: signed.url.expose(),
        headers: signed.headers.map(([name, value]) => [name, value.expose()]),
        held: signed.headers
            .filter(([, value]) => value.redacted() !== value.expose())
            .map(([name]) => name),
    };
}
