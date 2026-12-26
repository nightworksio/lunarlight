import { headerIn } from '@nightworksio/lunarlight-http';
import { NewValue } from '@nightworksio/lunarlight-json';
import { expect, test } from 'vitest';

import { kindOf } from '../../tools/thrown.ts';
import {
    Actor,
    Claimed,
    Ids,
    Limits,
    Owned,
    PublicKey,
    key,
    media,
    nodeinfo,
    rules,
    webfinger,
} from '../src/index.ts';
import { rfc2822, written } from '../src/date.ts';

test('an account is a user at a host name, and a resource an account or a URL on a host name', () => {
    const account = webfinger.Account.parse('@Ana@Social.Example:8443');
    expect([account.user, account.host, account.uri()]).toEqual([
        'Ana',
        'social.example:8443',
        'acct:Ana@social.example:8443',
    ]);
    for (const wrong of [
        'ana',
        '@social.example',
        'a b@social.example',
        'ana@10.0.0.1',
        'ana@x:123456',
        'ana@-x',
        'a@'.padEnd(2100, 'x'),
    ]) {
        expect(
            kindOf(() => webfinger.Account.parse(wrong)),
            wrong,
        ).toBe('bad_resource');
    }
    const url = webfinger.Resource.parse('HTTPS://Social.Example:443/users/ana');
    expect([url.host, url.uri(), url.url, url.account]).toEqual([
        'social.example',
        'HTTPS://Social.Example:443/users/ana',
        'HTTPS://Social.Example:443/users/ana',
        undefined,
    ]);
    for (const wrong of [
        'https:///x',
        'https:\\\\x',
        'https://user@x.example/',
        'https://10.0.0.1/',
        'x'.repeat(2049),
    ]) {
        expect(
            kindOf(() => webfinger.Resource.parse(wrong)),
            wrong,
        ).toBe('bad_resource');
    }
});

test('a WebFinger request asks for its resource and relations, and a query is read as a form', () => {
    const resource = webfinger.Resource.parse('acct:ana b@social.example'.replace(' ', ''));
    const request = webfinger.request(
        resource,
        ['self', 'a b/\u00e9'],
        'tester/1.0',
        new Limits().bytes(10),
    );
    expect(request.url.expose()).toBe(
        'https://social.example/.well-known/webfinger?resource=acct%3Aanab%40social.example&rel=self&rel=a+b%2F%C3%A9',
    );
    expect([headerIn(request, 'accept')?.expose(), request.mostBytes]).toEqual([
        'application/jrd+json',
        10,
    ]);
    const asked = webfinger.asked(
        '&rel=a+b%2F%C3%A9&resource=acct%3Aana%40x.example&other=1&bare&rel=%zz%',
    );
    expect([asked.resource.uri(), asked.rels]).toEqual([
        'acct:ana@x.example',
        ['a b/\u00e9', '%zz%'],
    ]);
    expect(webfinger.asked('resource=acct:ana@x.example&rel=%FF').rels).toEqual(['\ufffd']);
    expect(kindOf(() => webfinger.asked('rel=self'))).toBe('missing');
    expect(kindOf(() => webfinger.asked('resource=a@x.example&resource=a@x.example'))).toBe(
        'bad_resource',
    );
});

test('a JRD is read, asked for its actor and what it names, and written with its keys in order', () => {
    const account = webfinger.Account.parse('ana@social.example');
    const jrd = webfinger.Jrd.ofActor(account, 'https://social.example/users/ana').link(
        new webfinger.Link('http://ostatus.org/schema/1.0/subscribe').templated(
            'https://social.example/follow?u={uri}',
        ),
    );
    expect(jrd.actor()).toBe('https://social.example/users/ana');
    expect(
        jrd.names(webfinger.Resource.ofAccount(webfinger.Account.parse('ANA@social.example'))),
    ).toBe(true);
    expect(jrd.names(webfinger.Resource.parse('https://social.example/users/ANA'))).toBe(false);
    expect(jrd.toJson()).toBe(
        '{"subject":"acct:ana@social.example","aliases":["https://social.example/users/ana"],"links":[{"rel":"self","type":"application/activity+json","href":"https://social.example/users/ana"},{"rel":"http://ostatus.org/schema/1.0/subscribe","template":"https://social.example/follow?u={uri}"}]}',
    );
    expect(new webfinger.Jrd().toJson()).toBe('{"links":[]}');
    expect(webfinger.Jrd.read(jrd.toJson())).toEqual(jrd);
    expect(
        kindOf(() =>
            new webfinger.Jrd(undefined, [], [new webfinger.Link('self').to('x')]).actor(),
        ),
    ).toBe('no_actor');
    expect(
        kindOf(() =>
            new webfinger.Jrd(
                undefined,
                [],
                [new webfinger.Link('self').typed(media.ACTIVITY_JSON)],
            ).actor(),
        ),
    ).toBe('no_actor');
    const unquoted = 'application/ld+json; profile=https://www.w3.org/ns/activitystreams';
    expect(media.isActivityJson(unquoted)).toBe(false);
    expect(media.isActivityJson(unquoted, 'lenient')).toBe(true);
    const loose = new webfinger.Jrd(
        undefined,
        [],
        [new webfinger.Link('self').typed(unquoted).to('x')],
    );
    expect(kindOf(() => loose.actor())).toBe('no_actor');
    expect(loose.actor('lenient')).toBe('x');
    for (const wrong of [
        '{"links":{}}',
        '{"links":[1]}',
        '{"links":[{}]}',
        '{"aliases":"x"}',
        '{"aliases":[1]}',
        '{"subject":1}',
    ]) {
        expect(
            kindOf(() => webfinger.Jrd.read(wrong)),
            wrong,
        ).not.toBeUndefined();
    }
    expect([webfinger.WELL_KNOWN, webfinger.SELF, webfinger.MOST_RESOURCE]).toEqual([
        '/.well-known/webfinger',
        'self',
        2048,
    ]);
});

test('a NodeInfo request is not made for an agent that would add a header', () => {
    const located = nodeinfo.Located.read(nodeinfo.links('https://social.example/nodeinfo/2.1'));
    for (const agent of ['app/1.0\r\nX-Admin: 1', 'app/1.0\nX-Admin: 1', 'app/1.0\0']) {
        for (const made of [
            () => nodeinfo.discover('social.example', agent),
            () => located.fetch(agent),
        ]) {
            expect(() => made()).toThrow(expect.objectContaining({ kind: 'value', at: 7 }));
        }
    }
    expect(headerIn(located.fetch('tester/1.0'), 'user-agent')?.expose()).toBe('tester/1.0');
});

test('NodeInfo is discovered, read and written', () => {
    const discovered = nodeinfo.discover('social.example', 'tester/1.0');
    expect([discovered.url.expose(), headerIn(discovered, 'accept')?.expose()]).toEqual([
        'https://social.example/.well-known/nodeinfo',
        'application/json',
    ]);
    const located = nodeinfo.Located.read(nodeinfo.links('https://social.example/nodeinfo/2.1'));
    expect([located.version, located.fetch('a').url.expose()]).toEqual([
        '2.1',
        'https://social.example/nodeinfo/2.1',
    ]);
    const https =
        '{"links":[{"rel":"https://nodeinfo.diaspora.software/ns/schema/2.0","href":"x"},{"rel":"other"},{"href":"y"}]}';
    expect(nodeinfo.Located.read(https).version).toBe('2.0');
    for (const [wrong, why] of [
        ['{}', 'no_schema'],
        ['{"links":{}}', 'shape'],
        ['{"links":[1]}', 'shape'],
        ['{"links":[{"rel":"other","href":"x"}]}', 'no_schema'],
    ] as const) {
        expect(
            kindOf(() => nodeinfo.Located.read(wrong)),
            wrong,
        ).toBe(why);
    }
    const info = nodeinfo.NodeInfo.read(
        '{"version":"1.0","software":{"name":"x","homepage":"https://x.example"},"protocols":{"inbound":["a","b"],"outbound":["b","c"]},"usage":{"users":{"total":1},"localPosts":2},"metadata":"none"}',
    );
    expect([info.protocols, info.nodeName, info.usage.users, info.usage.localPosts]).toEqual([
        ['a', 'b', 'c'],
        undefined,
        1,
        2,
    ]);
    expect(info.toJson()).toBe(
        '{"version":"2.1","software":{"name":"x","homepage":"https://x.example"},"protocols":["a","b","c"],"services":{"inbound":[],"outbound":[]},"openRegistrations":false,"usage":{"users":{"total":1},"localPosts":2},"metadata":{}}',
    );
    for (const wrong of [
        '{"version":"2.1","software":{"name":"x"},"protocols":{"inbound":"a"}}',
        '{"version":"2.1","software":{"name":"x"},"protocols":1}',
    ]) {
        expect(
            kindOf(() => nodeinfo.NodeInfo.read(wrong)),
            wrong,
        ).toBe('shape');
    }
    expect(nodeinfo.VERSIONS).toEqual(['2.2', '2.1', '2.0', '1.1', '1.0']);
});

test("a server's own metadata follows its name in the order given", () => {
    const named = nodeinfo.NodeInfo.read(
        '{"version":"2.1","software":{"name":"relay"},"openRegistrations":false,"metadata":{"nodeName":"Relay"}}',
    );
    const metadata: [string, NewValue][] = [
        ['discovery', NewValue.string('https://relay.example/.well-known/x')],
        ['feeds', NewValue.strings(['https://relay.example/a', 'https://relay.example/b'])],
        ['nodeName', NewValue.string('Another')],
        ['discovery', NewValue.string('https://elsewhere.example/')],
        [
            '2',
            NewValue.object([
                ['a', NewValue.number('1')],
                ['b', NewValue.raw('[true,null]')],
            ]),
        ],
    ];
    const own =
        '"discovery":"https://relay.example/.well-known/x","feeds":["https://relay.example/a","https://relay.example/b"],"2":{"a":1,"b":[true,null]}';
    const written = named.toJson(metadata);
    expect(written).toBe(
        `{"version":"2.1","software":{"name":"relay"},"protocols":[],"services":{"inbound":[],"outbound":[]},"openRegistrations":false,"usage":{"users":{}},"metadata":{"nodeName":"Relay",${own}}}`,
    );
    expect(nodeinfo.NodeInfo.read(written)).toEqual(named);
    const unnamed = nodeinfo.NodeInfo.read('{"version":"2.1","software":{"name":"relay"}}');
    expect(unnamed.toJson(metadata).endsWith(`"metadata":{${own}}}`)).toBe(true);
    expect(unnamed.toJson([])).toBe(unnamed.toJson());
});

test('a document is read as JSON within its limits, as the Rust crate reads it', () => {
    expect(kindOf(() => webfinger.Jrd.read('\ufeff{"links":[]}'))).toBeUndefined();
    for (const wrong of [
        '',
        '{',
        '{"links":[1,]}',
        '{"a" 1}',
        '"\\ud800"',
        '{"a":"\\x"}',
        '{"a":"\u0001"}',
        '{"a":01}',
        '{} x',
    ]) {
        expect(
            kindOf(() => webfinger.Jrd.read(wrong)),
            wrong,
        ).toBe('not_json');
    }
    expect(kindOf(() => webfinger.Jrd.read(Uint8Array.from([0x7b, 0xff, 0x7d])))).toBe('not_json');
    expect(kindOf(() => webfinger.Jrd.read('{"links":[],"links":[]}'))).toBe('repeated');
    expect(kindOf(() => webfinger.Jrd.read('[]'))).toBe('not_object');
    const shallow = new Limits().depth(2);
    expect(kindOf(() => webfinger.Jrd.read('{"a":[[]]}', shallow))).toBe('too_deep');
    expect(kindOf(() => webfinger.Jrd.read('{"a":[]}', shallow))).toBeUndefined();
    expect(kindOf(() => webfinger.Jrd.read('{}', new Limits().depth(0)))).toBe('too_deep');
    expect(kindOf(() => webfinger.Jrd.read('{}', new Limits().bytes(1)))).toBe('too_large');
    expect(kindOf(() => webfinger.Jrd.read('{}', new Limits().bytes(2)))).toBeUndefined();
    expect(kindOf(() => webfinger.Jrd.read('{}', new Limits().bytes(0)))).toBe('too_large');
    expect(kindOf(() => webfinger.Jrd.read('{"a":"\u00e9"}', new Limits().bytes(9)))).toBe(
        'too_large',
    );
    expect(
        kindOf(() => webfinger.Jrd.read('{"a":"\u00e9"}', new Limits().bytes(10))),
    ).toBeUndefined();
    for (const wrong of [-1, 0.5]) {
        expect(() => new Limits().bytes(wrong)).toThrow(
            new RangeError(`a limit is a count, not ${String(wrong)}`),
        );
        expect(() => new Limits().depth(wrong)).toThrow(RangeError);
    }
    expect([new Limits().mostBytes(), new Limits().mostDepth()]).toEqual([256 * 1024, 32]);
    const set = shallow.bytes(5);
    expect([set.mostBytes(), set.mostDepth()]).toEqual([5, 2]);
    expect([set.depth(7).mostBytes(), set.depth(7).mostDepth()]).toEqual([5, 7]);
});

test('a request date is read as RFC 2822 writes it, and written as HTTP writes one', () => {
    const at = Date.UTC(2027, 0, 15, 8, 0, 0);
    expect(rfc2822('Fri, 15 Jan 2027 08:00:00 GMT')).toBe(at);
    expect(rfc2822('15 jan 27 09:00 +0100 (a (nested) comment)')).toBe(at);
    expect(rfc2822('Fri, 15 Jan 2027 03:00:60 EST')).toBe(at + 59_000);
    expect(rfc2822('15 Jan 1999 08:00:00 A')).toBe(Date.UTC(1999, 0, 15, 8));
    for (const wrong of [
        '',
        'Sat, 15 Jan 2027 08:00:00 GMT',
        '32 Jan 2027 08:00:00 GMT',
        '15 Jam 2027 08:00:00 GMT',
        '15 Jan 2027 08:00:00 GMT x',
        '15 Jan 7 08:00 GMT',
        '15 Jan 2027 24:00 GMT',
        'Fri',
        '15 Jan 2027 08:00 +2600',
    ]) {
        expect(rfc2822(wrong), wrong).toBeUndefined();
    }
    expect(written(new Date(at))).toBe('Fri, 15 Jan 2027 08:00:00 GMT');
});

test('an id is taken only as the URL parser writes it, and a host only as a name', () => {
    const ids = new Ids();
    expect(ids.origin('https://xn--caf-dma.example/a?b=c#d')).toBe('https://xn--caf-dma.example');
    const longest = `https://${'a'.repeat(63)}.example`;
    expect(ids.origin(`${longest}/`)).toBe(longest);
    const any = new Ids(true, true);
    expect(any.origin('http://a.example:8080/')).toBe('http://a.example:8080');
    expect(ids.origin('https://a.example:8443/')).toBeUndefined();
    expect(ids.origin('http://a.example/')).toBeUndefined();
    for (const wrong of [
        'https://0x7f.1/',
        'https://a..b/',
        'https://A.example/',
        'https://a.example:443/',
        'https://a.example/%2E/',
        'https://a.example/a b',
        'https://a.example',
        'https://ana@a.example/',
        'wss://a.example/',
        'https://10.0.0.1/',
        'https://[::1]/',
        'https://a.example./',
        'https://a_b.example/',
        'https://-a.example/',
        'https://a-.example/',
        `https://${'a'.repeat(64)}.example/`,
        `https://${'a.'.repeat(127)}a/`,
        'not a url',
    ]) {
        expect(any.origin(wrong), wrong).toBeUndefined();
    }
    expect(ids.sameOrigin('https://a.example/1', 'https://a.example/2')).toBe(true);
    expect(ids.sameOrigin('https://a.example/1', 'https://b.example/2')).toBe(false);
    expect(ids.sameOrigin('https://A.example/1', 'https://A.example/1')).toBe(false);
    expect(webfinger.Resource.parse('https://%41.example:0443/').host).toBe('a.example');
    expect(webfinger.Resource.parse('http://a.example:8080').host).toBe('a.example:8080');
    expect(webfinger.Account.parse('ana@a-b.example.').host).toBe('a-b.example.');
    expect(kindOf(() => webfinger.Account.parse('ana@a.123'))).toBe('bad_resource');
});

test('a date is read with its day, year and zone written each way, and refused where it breaks', () => {
    const at = Date.UTC(2027, 0, 15, 8, 0, 0);
    expect(rfc2822('Fri, 1 Jan 2027 08:00 GMT')).toBe(Date.UTC(2027, 0, 1, 8));
    expect(rfc2822('15 Jan 99 08:00 GMT')).toBe(Date.UTC(1999, 0, 15, 8));
    expect(rfc2822('15 Jan 127 08:00 GMT')).toBe(at);
    expect(rfc2822('15 Jan 2027 03:00 -0500')).toBe(at);
    expect(rfc2822('15 Jan 2027 08:00 z')).toBe(at);
    expect(rfc2822('15 Jan 2027 08:00 GMT (a \\) b)')).toBe(at);
    for (const wrong of [
        'Fri, 15Jan 2027 08:00 GMT',
        'Fri 15 Jan 2027 08:00 GMT',
        '15 Ja',
        '15 Jan 2027 08:00GMT',
        '15 Jan 2027 08:00 GMT1',
        '15 Jan 2027 08:00 GMT (open',
    ]) {
        expect(rfc2822(wrong), wrong).toBeUndefined();
    }
});

test('the rules of an id say what they take', () => {
    expect([new Ids().http(), new Ids().ports()]).toEqual([false, false]);
    expect([new Ids().withHttp().http(), new Ids().withPorts().ports()]).toEqual([true, true]);
});

const ANA = 'https://social.example/users/ana';
const KEY_ID = `${ANA}#main-key`;
const PEM =
    '-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n';

/** The document of an actor whose `publicKey` is `keys`, with `more` beside. */
function actorOf(keys: unknown, more: Record<string, unknown> = {}): string {
    return JSON.stringify({
        '@context': 'https://www.w3.org/ns/activitystreams',
        id: ANA,
        type: 'Person',
        inbox: `${ANA}/inbox`,
        publicKey: keys,
        ...more,
    });
}

test('an actor lists only the keys that are objects with an id and a PEM', () => {
    const listed = { id: KEY_ID, owner: ANA, publicKeyPem: PEM };
    const actor = Actor.read(actorOf(['https://social.example/key', listed]), ANA, rules());
    expect(actor.keys.map((one) => one.id)).toEqual([KEY_ID]);
    expect(actor.keys[0]?.publicKey().kind()).toBe('ed25519');
    expect(kindOf(() => Actor.read(actorOf([], { outbox: 5 }), ANA, rules()))).toBe('shape');
    const found = key(actorOf(['https://social.example/key', listed]), KEY_ID, rules());
    expect(found).toBeInstanceOf(Owned);
    expect(found).toMatchObject({ keyId: KEY_ID, actor: ANA, isKept: false });
    expect(found.key.kind()).toBe('ed25519');
    const claimed = new Claimed(KEY_ID, ANA, PublicKey.fromPem(PEM));
    expect(claimed.fetch(rules(), 'tester/1.0').url.expose()).toBe(ANA);
    expect(claimed.confirm(actorOf(['https://social.example/key', listed]), rules())).toMatchObject(
        { keyId: KEY_ID, actor: ANA, key: claimed.key, isKept: false },
    );
});

test("a kept key is held to its actor's origin, and says that no document confirmed it", () => {
    const publicKey = PublicKey.fromPem(PEM);
    for (const keyId of [KEY_ID, `${ANA}/main-key`]) {
        const kept = Owned.kept(keyId, ANA, publicKey, rules());
        expect(kept).toMatchObject({ keyId, actor: ANA, isKept: true });
        expect(kept.key).toBe(publicKey);
    }
    // The key's id is judged first, whoever holds it.
    for (const keyId of ['http://social.example/key', 'no id']) {
        expect(
            kindOf(() => Owned.kept(keyId, keyId, publicKey, rules())),
            keyId,
        ).toBe('bad_id');
    }
    for (const actor of [
        'https://victim.example/users/ana',
        'https://social.example:8443/users/ana',
        'https://social.example/users/x/../ana',
        'ana',
        '',
    ]) {
        expect(
            kindOf(() => Owned.kept(KEY_ID, actor, publicKey, rules())),
            actor,
        ).toBe('misnamed');
    }
    const plain = 'http://social.example/users/ana';
    const http = rules({ ids: new Ids().withHttp() });
    expect(Owned.kept(plain, plain, publicKey, http).isKept).toBe(true);
});

test("a key that names no owner is its actor's, and every type of actor lists keys", () => {
    const unowned = { id: KEY_ID, publicKeyPem: PEM };
    expect(key(actorOf([unowned]), KEY_ID, rules())).toMatchObject({
        keyId: KEY_ID,
        actor: ANA,
        isKept: false,
    });
    const claimed = new Claimed(KEY_ID, ANA, PublicKey.fromPem(PEM));
    expect(claimed.confirm(actorOf(unowned), rules()).actor).toBe(ANA);
    for (const type of ['Application', 'Group', 'Organization', 'Person', 'Service']) {
        const actor = Actor.read(actorOf(unowned, { type }), ANA, rules());
        expect(
            actor.keys.map((one) => one.id),
            type,
        ).toEqual([KEY_ID]);
    }
    expect(Actor.read(actorOf(undefined), ANA, rules()).keys).toEqual([]);
});

test('a count or a reference that is not one is refused, and protocols may be listed one way', () => {
    const software = '"version":"2.1","software":{"name":"x"}';
    expect(
        kindOf(() => nodeinfo.NodeInfo.read(`{${software},"usage":{"users":{"total":"1"}}}`)),
    ).toBe('shape');
    const inbound = nodeinfo.NodeInfo.read(`{${software},"protocols":{"inbound":["a"]}}`);
    expect(inbound.protocols).toEqual(['a']);
});

test('a JRD with no subject names a resource by its aliases', () => {
    const jrd = webfinger.Jrd.read(`{"aliases":["${ANA}"]}`);
    expect(jrd.names(webfinger.Resource.parse(ANA))).toBe(true);
    expect(jrd.names(webfinger.Resource.parse(`${ANA}/2`))).toBe(false);
});

test('a resource longer than is read, or a URL whose host is no name, is refused', () => {
    const { MOST_RESOURCE } = webfinger;
    const user = 'a'.repeat(MOST_RESOURCE - '@a.example'.length);
    expect(webfinger.Account.parse(`${user}@a.example`).user).toBe(user);
    expect(kindOf(() => webfinger.Account.parse(`a${user}@a.example`))).toBe('bad_resource');
    const path = `https://a.example/${'a'.repeat(MOST_RESOURCE)}`;
    for (const wrong of [path, 'https://\\a.example/', 'https://[::1]/', 'https://a.example./']) {
        expect(
            kindOf(() => webfinger.Resource.parse(wrong)),
            wrong,
        ).toBe('bad_resource');
    }
});

test('a JRD names its actor by the first self link of ActivityPub JSON that has a target', () => {
    const link = (rel: string, href?: string): object => ({
        rel,
        type: media.ACTIVITY_JSON,
        ...(href === undefined ? {} : { href }),
    });
    const jrd = (...links: object[]): webfinger.Jrd =>
        webfinger.Jrd.read(JSON.stringify({ subject: 'acct:ana@a.example', links }));
    const self = 'self';
    expect(jrd(link('profile', 'https://a.example/p'), link(self, ANA)).actor()).toBe(ANA);
    expect(jrd(link(self), link(self, ANA)).actor()).toBe(ANA);
    expect(kindOf(() => webfinger.Jrd.read('{"links":[1]}'))).toBe('shape');
});

test('a document of NodeInfo reads its counts as whole numbers, and its protocols as strings', () => {
    const software = '"version":"2.0","software":{"name":"x"}';
    const read = (more: string): nodeinfo.NodeInfo =>
        nodeinfo.NodeInfo.read(`{${software},${more}}`);
    for (const total of ['1.5', '1e3', '-1']) {
        const usage = `"usage":{"users":{"total":${total}}}`;
        expect(
            kindOf(() => read(usage)),
            total,
        ).toBe('shape');
    }
    expect(kindOf(() => read('"protocols":[1]'))).toBe('shape');
    const both = read('"protocols":{"inbound":["a","b"],"outbound":["b","a","a"]}');
    expect(both.protocols).toEqual(['a', 'b', 'a']);
    expect(kindOf(() => nodeinfo.NodeInfo.read('{"version":"2.0"}'))).toBe('missing');
});

test('a document names the Activity Streams context over HTTPS or plain HTTP', () => {
    const document = (context: string): string => actorOf([], { '@context': context });
    expect(Actor.read(document(media.STREAMS_HTTP), ANA, rules()).id).toBe(ANA);
    expect([media.STREAMS_HTTP, media.PUBLIC, media.LD_JSON]).toEqual([
        'http://www.w3.org/ns/activitystreams',
        'https://www.w3.org/ns/activitystreams#Public',
        'application/ld+json; profile="https://www.w3.org/ns/activitystreams"',
    ]);
});

test('an id is split into its scheme, its host and the port it names', () => {
    const ids = new Ids(true, true);
    expect(ids.split('http://a.example:8080/')).toEqual({
        scheme: 'http',
        host: 'a.example',
        port: '8080',
    });
    expect(ids.split('https://a.example/')).toEqual({
        scheme: 'https',
        host: 'a.example',
        port: undefined,
    });
});
