import { expect, test } from 'vitest';

import { Limits, media, nodeinfo, webfinger } from '../src/index.ts';
import { httpDate, rfc2822, written } from '../src/date.ts';
import { dictionary, lenient } from '../src/structured.ts';
import { canonical, hostName, hostOf, split } from '../src/url.ts';

const kind = (run: () => unknown): string => {
    try {
        run();
        return 'ok';
    } catch (error) {
        return (error as { kind: string }).kind;
    }
};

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
            kind(() => webfinger.Account.parse(wrong)),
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
            kind(() => webfinger.Resource.parse(wrong)),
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
        new Limits(10),
    );
    expect(request.url).toBe(
        'https://social.example/.well-known/webfinger?resource=acct%3Aanab%40social.example&rel=self&rel=a+b%2F%C3%A9',
    );
    expect([request.header('accept'), request.most]).toEqual(['application/jrd+json', 10]);
    const asked = webfinger.asked(
        '&rel=a+b%2F%C3%A9&resource=acct%3Aana%40x.example&other=1&bare&rel=%zz%',
    );
    expect([asked.resource.uri(), asked.rels]).toEqual([
        'acct:ana@x.example',
        ['a b/\u00e9', '%zz%'],
    ]);
    expect(webfinger.asked('resource=acct:ana@x.example&rel=%FF').rels).toEqual(['\ufffd']);
    expect(kind(() => webfinger.asked('rel=self'))).toBe('missing');
    expect(kind(() => webfinger.asked('resource=a@x.example&resource=a@x.example'))).toBe(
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
        kind(() => new webfinger.Jrd(undefined, [], [new webfinger.Link('self').to('x')]).actor()),
    ).toBe('no_actor');
    expect(
        kind(() =>
            new webfinger.Jrd(
                undefined,
                [],
                [new webfinger.Link('self').typed(media.ACTIVITY_JSON)],
            ).actor(),
        ),
    ).toBe('no_actor');
    for (const wrong of [
        '{"links":{}}',
        '{"links":[1]}',
        '{"links":[{}]}',
        '{"aliases":"x"}',
        '{"aliases":[1]}',
        '{"subject":1}',
    ]) {
        expect(
            kind(() => webfinger.Jrd.read(wrong)),
            wrong,
        ).not.toBe('ok');
    }
    expect([webfinger.WELL_KNOWN, webfinger.SELF, webfinger.MOST_RESOURCE]).toEqual([
        '/.well-known/webfinger',
        'self',
        2048,
    ]);
});

test('NodeInfo is discovered, read and written', () => {
    const discovered = nodeinfo.discover('social.example', 'tester/1.0');
    expect([discovered.url, discovered.header('accept')]).toEqual([
        'https://social.example/.well-known/nodeinfo',
        'application/json',
    ]);
    const located = nodeinfo.Located.read(nodeinfo.links('https://social.example/nodeinfo/2.1'));
    expect([located.version, located.fetch('a').url]).toEqual([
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
            kind(() => nodeinfo.Located.read(wrong)),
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
            kind(() => nodeinfo.NodeInfo.read(wrong)),
            wrong,
        ).toBe('shape');
    }
    expect(nodeinfo.VERSIONS).toEqual(['2.2', '2.1', '2.0', '1.1', '1.0']);
});

test('a document is read as JSON within its limits, as the Rust crate reads it', () => {
    expect(kind(() => webfinger.Jrd.read('\ufeff{"links":[]}'))).toBe('ok');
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
            kind(() => webfinger.Jrd.read(wrong)),
            wrong,
        ).toBe('not_json');
    }
    expect(kind(() => webfinger.Jrd.read(Uint8Array.from([0x7b, 0xff, 0x7d])))).toBe('not_json');
    expect(kind(() => webfinger.Jrd.read('{"links":[],"links":[]}'))).toBe('repeated');
    expect(kind(() => webfinger.Jrd.read('[]'))).toBe('not_object');
    expect(kind(() => webfinger.Jrd.read('{"a":[[]]}', new Limits(1024, 2)))).toBe('too_deep');
    expect(kind(() => webfinger.Jrd.read('{"a":[]}', new Limits(1024, 2)))).toBe('ok');
    expect(kind(() => webfinger.Jrd.read('{}', new Limits(1)))).toBe('too_large');
    expect(kind(() => webfinger.Jrd.read('{}', new Limits(2)))).toBe('ok');
});

test('a structured dictionary and its byte sequences are read as RFC 9651 writes them', () => {
    const read = dictionary(
        'a=:AQ==:, b=?1;p=2, c="x\\"y", d=token/x, e=-1.5, f=@1, g=%"%c3%a9", h=(1 "a" :AA==:);q, i, a=:Ag==:',
    );
    expect(read === undefined ? undefined : [...read.keys()]).toEqual([
        'a',
        'b',
        'c',
        'd',
        'e',
        'f',
        'g',
        'h',
        'i',
    ]);
    expect(read?.get('a')).toEqual(Uint8Array.from([2]));
    for (const wrong of [
        'A=1',
        'a=',
        'a=:AQ=',
        'a=1,',
        'a=1 b=2',
        'a="\u0001"',
        'a=1234567890123456',
        'a=1.1234',
        'a=%"%zz"',
        'a=?2',
        'a=(1',
        'a=1;',
        '-a=1',
    ]) {
        expect(dictionary(wrong), wrong).toBeUndefined();
    }
    expect(lenient('AQ')).toEqual(Uint8Array.from([1]));
    expect(lenient('A')).toBeUndefined();
    expect(lenient('A=AA')).toBeUndefined();
});

test('dates are read as RFC 2822 and HTTP write them', () => {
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
    expect(httpDate('Friday, 15 Jan 2027 08:00:00 GMT')).toBeUndefined();
    expect(httpDate('Sat, 15 Jan 2027 08:00:00 GMT')).toBe(at);
    expect(httpDate('x'.repeat(65))).toBeUndefined();
    expect(written(new Date(at))).toBe('Fri, 15 Jan 2027 08:00:00 GMT');
});

test('an id is taken only as the URL parser writes it, and a host only as a name', () => {
    expect(canonical('https://xn--caf-dma.example/a?b=c#d', false, false)).toEqual({
        scheme: 'https',
        host: 'xn--caf-dma.example',
        port: undefined,
    });
    for (const wrong of [
        'https://0x7f.1/',
        'https://a..b/',
        'https://A.example/',
        'https://a.example:443/',
        'https://a.example/%2E/',
        'https://a.example/a b',
        'https://a.example',
    ]) {
        expect(canonical(wrong, true, true), wrong).toBeUndefined();
    }
    expect(hostOf('https://%41.example:0443/')).toBe('a.example');
    expect(hostOf('http://a.example:8080')).toBe('a.example:8080');
    expect(hostOf('ftp://a.example/')).toBeUndefined();
    expect(hostName('a-b.example.')).toBe(true);
    expect(hostName('a.123')).toBe(false);
    expect(split('//a/b?c')).toEqual({ scheme: undefined, authority: 'a', path: '/b', query: 'c' });
});
