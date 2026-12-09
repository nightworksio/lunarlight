<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\ActivityPub\Activity;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Actor;
use Lunarlight\ActivityPub\Fetch;
use Lunarlight\ActivityPub\Ids;
use Lunarlight\ActivityPub\Internal\Date;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Media;
use Lunarlight\ActivityPub\NodeInfo\Located;
use Lunarlight\ActivityPub\NodeInfo\NodeInfo;
use Lunarlight\ActivityPub\Rules;
use Lunarlight\ActivityPub\WebFinger\Account;
use Lunarlight\ActivityPub\WebFinger\Jrd;
use Lunarlight\ActivityPub\WebFinger\Link;
use Lunarlight\ActivityPub\WebFinger\Resource;
use Lunarlight\ActivityPub\WebFinger\WebFinger;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Json\JsonObject;
use PHPUnit\Framework\TestCase;

final class DocumentsTest extends TestCase
{
    private const string PEM = "-----BEGIN PUBLIC "
        . "KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n";

    /** The kind of the refusal `run` meets, or `ok` where it meets none. */
    private static function kind(Closure $run): string
    {
        try {
            $run();

            return 'ok';
        } catch (ActivityPubError $refused) {
            return $refused->kind;
        }
    }

    public function testAnAccountIsAUserAtAHostNameAndAResourceAnAccountOrAUrlOnAHostName(): void
    {
        $account = Account::parse('@Ana@Social.Example:8443');
        self::assertSame(
            ['Ana', 'social.example:8443', 'acct:Ana@social.example:8443'],
            [$account->user, $account->host, $account->uri()],
        );
        foreach ([
            'ana',
            '@social.example',
            'a b@social.example',
            'ana@10.0.0.1',
            'ana@x:123456',
            'ana@-x',
            str_pad('a@', 2100, 'x'),
        ] as $wrong) {
            self::assertSame('bad_resource', self::kind(static fn() => Account::parse($wrong)), $wrong);
        }
        $url = Resource::parse('HTTPS://Social.Example:443/users/ana');
        self::assertSame(
            ['social.example', 'HTTPS://Social.Example:443/users/ana', 'HTTPS://Social.Example:443/users/ana', null],
            [$url->host, $url->uri(), $url->url, $url->account],
        );
        foreach ([
            'https:///x',
            'https:\\\\x',
            'https://user@x.example/',
            'https://10.0.0.1/',
            str_repeat('x', 2049),
        ] as $wrong) {
            self::assertSame('bad_resource', self::kind(static fn() => Resource::parse($wrong)), $wrong);
        }
    }

    public function testAWebFingerRequestAsksForItsResourceAndRelationsAndAQueryIsReadAsAForm(): void
    {
        $request = WebFinger::request(
            Resource::parse('acct:anab@social.example'),
            ['self', "a b/\u{e9}*~"],
            'tester/1.0',
            new Limits()->bytes(10),
        );
        self::assertSame(
            'https://social.example/.well-known/webfinger?resource=acct%3Aanab%40social.example&rel=self&rel=a+b%2F%C3'
                . '%A9*%7E',
            $request->url->expose(),
        );
        self::assertSame(['application/jrd+json', 10], [$request->header('accept')?->expose(), $request->mostBytes]);
        [$resource, $rels] = WebFinger::asked(
            '&rel=a+b%2F%C3%A9&resource=acct%3Aana%40x.example&other=1&bare&rel=%zz%',
        );
        self::assertSame(['acct:ana@x.example', ["a b/\u{e9}", '%zz%']], [$resource->uri(), $rels]);
        self::assertSame(["\u{fffd}"], WebFinger::asked('resource=acct:ana@x.example&rel=%FF')[1]);
        self::assertSame('missing', self::kind(static fn() => WebFinger::asked('rel=self')));
        self::assertSame(
            'bad_resource',
            self::kind(static fn() => WebFinger::asked('resource=a@x.example&resource=a@x.example')),
        );
    }

    public function testAJrdIsReadAskedForItsActorAndWhatItNamesAndWrittenWithItsKeysInOrder(): void
    {
        $account = Account::parse('ana@social.example');
        $jrd = Jrd::ofActor($account, 'https://social.example/users/ana')
            ->link(
                new Link('http://ostatus.org/schema/1.0/subscribe')->templated('https://social.example/follow?u={uri}'),
            );
        self::assertSame('https://social.example/users/ana', $jrd->actor());
        self::assertTrue($jrd->names(Resource::ofAccount(Account::parse('ANA@social.example'))));
        self::assertFalse($jrd->names(Resource::parse('https://social.example/users/ANA')));
        self::assertSame(
            '{"subject":"acct:ana@social.example","aliases":["https://social.example/users/ana"],"links":[{"rel":"self'
                . '","type":"application/activity+json","href":"https://social.example/users/ana"},{"rel":"http://osta'
                . 'tus.org/schema/1.0/subscribe","template":"https://social.example/follow?u={uri}"}]}',
            $jrd->toJson(),
        );
        self::assertSame('{"links":[]}', new Jrd()->toJson());
        self::assertEquals($jrd, Jrd::read($jrd->toJson()));
        self::assertSame(
            'no_actor',
            self::kind(static fn() => new Jrd(null, [], [new Link('self')->to('x')])->actor()),
        );
        self::assertSame(
            'no_actor',
            self::kind(static fn() => new Jrd(null, [], [new Link('self')->typed(Media::ACTIVITY_JSON)])->actor()),
        );
        foreach ([
            '{"links":{}}', '{"links":[1]}', '{"links":[{}]}', '{"aliases":"x"}', '{"aliases":[1]}', '{"subject":1}',
        ] as $wrong) {
            self::assertNotSame('ok', self::kind(static fn() => Jrd::read($wrong)), $wrong);
        }
    }

    public function testNodeInfoIsDiscoveredReadAndWritten(): void
    {
        $discovered = NodeInfo::discover('social.example', 'tester/1.0');
        self::assertSame(
            ['https://social.example/.well-known/nodeinfo', 'application/json'],
            [$discovered->url->expose(), $discovered->header('accept')?->expose()],
        );
        $located = Located::read(NodeInfo::links('https://social.example/nodeinfo/2.1'));
        self::assertSame(
            ['2.1', 'https://social.example/nodeinfo/2.1'],
            [$located->version, $located->fetch('a')->url->expose()],
        );
        $https = '{"links":[{"rel":"https://nodeinfo.diaspora.software/ns/schema/2.0","href":"x"},{"rel":"other"},{"hr'
            . 'ef":"y"}]}';
        self::assertSame('2.0', Located::read($https)->version);
        foreach ([
            '{}' => 'no_schema',
            '{"links":{}}' => 'shape',
            '{"links":[1]}' => 'shape',
            '{"links":[{"rel":"other","href":"x"}]}' => 'no_schema',
        ] as $wrong => $why) {
            self::assertSame($why, self::kind(static fn() => Located::read($wrong)), $wrong);
        }
        $info = NodeInfo::read(
            '{"version":"1.0","software":{"name":"x","homepage":"https://x.example"},"protocols":{"inbound":["a","b"],'
                . '"outbound":["b","c"]},"usage":{"users":{"total":1},"localPosts":2},"metadata":"none"}',
        );
        self::assertSame(
            [['a', 'b', 'c'], null, 1, 2],
            [$info->protocols, $info->nodeName, $info->usage->users, $info->usage->localPosts],
        );
        self::assertSame(
            '{"version":"2.1","software":{"name":"x","homepage":"https://x.example"},"protocols":["a","b","c"],"servic'
                . 'es":{"inbound":[],"outbound":[]},"openRegistrations":false,"usage":{"users":{"total":1},"localPosts'
                . '":2},"metadata":{}}',
            $info->toJson(),
        );
        foreach ([
            '{"version":"2.1","software":{"name":"x"},"protocols":{"inbound":"a"}}',
            '{"version":"2.1","software":{"name":"x"},"protocols":1}',
        ] as $wrong) {
            self::assertSame('shape', self::kind(static fn() => NodeInfo::read($wrong)), $wrong);
        }
    }

    public function testADocumentIsReadAsJsonWithinItsLimitsAsTheRustCrateReadsIt(): void
    {
        self::assertSame('ok', self::kind(static fn() => Jrd::read("\u{feff}" . '{"links":[]}')));
        $wrongs = [
            '',
            '{',
            '{"links":[1,]}',
            '{"a" 1}',
            '"\ud800"',
            '{"a":"\x"}',
            "{\"a\":\"\x01\"}",
            '{"a":01}',
            "{\"a\":\"\xff\"}",
            '{} x',
        ];
        foreach ($wrongs as $wrong) {
            self::assertSame('not_json', self::kind(static fn() => Jrd::read($wrong)), $wrong);
        }
        self::assertSame('repeated', self::kind(static fn() => Jrd::read('{"links":[],"links":[]}')));
        self::assertSame('not_object', self::kind(static fn() => Jrd::read('[]')));
        self::assertSame('too_deep', self::kind(static fn() => Jrd::read('{"a":[[]]}', new Limits()->depth(2))));
        self::assertSame('ok', self::kind(static fn() => Jrd::read('{"a":[]}', new Limits()->depth(2))));
        self::assertSame('too_deep', self::kind(static fn() => Jrd::read('{}', new Limits()->depth(-1))));
        self::assertSame('too_large', self::kind(static fn() => Jrd::read('{}', new Limits()->bytes(1))));
        self::assertSame('ok', self::kind(static fn() => Jrd::read('{}', new Limits()->bytes(2))));
    }

    public function testADocumentNamesItsContextAndHoldsItsMembersInTheirTypes(): void
    {
        $streams = '"@context":["https://example.org/a","https://www.w3.org/ns/activitystreams"]';
        $follow = '"type":"Follow","actor":"https://a.example/ana"';
        self::assertSame('ok', self::kind(static fn() => Activity::read("{{$streams},{$follow}}")));
        self::assertSame(
            'context',
            self::kind(static fn() => Activity::read('{"@context":["https://example.org/a"],' . $follow . '}')),
        );
        self::assertSame(
            'shape',
            self::kind(static fn() => Activity::read("{{$streams},{$follow},\"object\":{\"actor\":5}}")),
        );
        self::assertSame('too_large', self::kind(static fn() => Jrd::read('', new Limits()->bytes(-1))));
        self::assertSame([256 * 1024, 32], [new Limits()->mostBytes(), new Limits()->mostDepth()]);
        $set = new Limits()->bytes(5)->depth(6);
        self::assertSame([5, 6], [$set->mostBytes(), $set->mostDepth()]);
        self::assertSame([5, 7], [$set->depth(7)->mostBytes(), $set->depth(7)->mostDepth()]);
        $usage = static fn(string $total): NodeInfo => NodeInfo::read(
            '{"version":"2.1","software":{"name":"x"},"protocols":[],"usage":{"users":{"total":' . $total . '}}}',
        );
        self::assertSame(Rules::MOST_COUNT, $usage((string) Rules::MOST_COUNT)->usage->users);
        foreach (['1.5', '9007199254740992', '12345678901234567'] as $wrong) {
            self::assertSame('shape', self::kind(static fn() => $usage($wrong)), $wrong);
        }
        self::assertSame('missing', self::kind(static fn() => NodeInfo::read('{"version":"2.1","protocols":[]}')));
        $profiled = 'application/ld+json; profile=%s' . Media::STREAMS . '%s';
        self::assertFalse(Media::isActivityJson(\sprintf($profiled, '', '')));
        self::assertTrue(Media::isActivityJson(\sprintf($profiled, '"', '"')));
        self::assertFalse(Media::isActivityJson("application/activity+json\xFF"));
        self::assertTrue(Media::isActivityJson(\sprintf($profiled, '', ''), MediaReading::Lenient));
        $unquoted = new Response(200, [['Content-Type', \sprintf($profiled, '', '')]], '{}');
        self::assertSame('not_activity_json', self::kind(static fn() => Fetch::answered($unquoted)));
        self::assertSame('{}', Fetch::answered($unquoted, new Rules(media: MediaReading::Lenient)));
        $typed = new Jrd(null, [], [new Link('self')->typed(\sprintf($profiled, '', ''))->to('x')]);
        self::assertSame('no_actor', self::kind(static fn() => $typed->actor()));
        self::assertSame('x', $typed->actor(MediaReading::Lenient));
    }

    public function testAnActorsSharedInboxAndKeysAreReadWhereEachIsWritten(): void
    {
        $context = '"@context":"https://www.w3.org/ns/activitystreams"';
        $actor = Actor::read(
            "{{$context},\"id\":\"https://a.example/ana\",\"type\":\"Person\","
            . '"inbox":"https://a.example/ana/inbox",'
            . '"sharedInbox":"https://a.example/root","endpoints":{"sharedInbox":"https://a.example/shared"}}',
            'https://a.example/ana',
        );
        self::assertSame('https://a.example/shared', $actor->delivered());
        $key = '"publicKey":{"id":"https://a.example/ana#main-key","publicKeyPem":' . json_encode(self::PEM) . '}';
        self::assertSame(
            'misnamed',
            self::kind(
                static fn() => Actor::key("{{$context},\"type\":\"Person\",{$key}}", 'https://a.example/ana#main-key'),
            ),
        );
        self::assertSame('no_key', self::kind(static fn() => Actor::key(
            "{{$context},\"id\":\"https://a.example/ana\",\"type\":\"Person\",{$key}}",
            'https://a.example/ana#other-key',
        )));
        self::assertSame(['a', 'b'], Actor::listed(new JsonObject(['publicKey' => [1 => 'a', 3 => 'b']])));
    }

    public function testAJrdHoldsEachAliasAndLinkItIsGivenAndAWebFingerOrNodeInfoRequestSaysWhoSendsIt(): void
    {
        self::assertSame(['a', 'b'], new Jrd()->alias('a')->alias('b')->aliases);
        self::assertSame('shape', self::kind(static fn() => Jrd::read('{"links":[1]}')));
        self::assertSame('missing', self::kind(static fn() => Jrd::read('{"links":[{}]}')));
        $request = WebFinger::request(Resource::parse('acct:ana@social.example'), [], 'tester/1.0');
        $shown = static fn(Request $request): array => array_map(
            static fn(array $header): array => [$header[0], $header[1]->expose()],
            $request->headers,
        );
        self::assertSame([['Accept', 'application/jrd+json'], ['User-Agent', 'tester/1.0']], $shown($request));
        self::assertSame(
            [['Accept', 'application/json'], ['User-Agent', 'tester/1.0']],
            $shown(NodeInfo::discover('social.example', 'tester/1.0')),
        );
    }

    public function testAnAccountOrAResourceIsReadUpToItsMostBytesAndNoLineBreak(): void
    {
        $host = '@social.example';
        $account = str_repeat('a', Account::MOST_RESOURCE - \strlen($host)) . $host;
        self::assertSame('ok', self::kind(static fn() => Account::parse($account)));
        self::assertSame('bad_resource', self::kind(static fn() => Account::parse("a{$account}")));
        self::assertSame('bad_resource', self::kind(static fn() => Account::parse("ana\n@social.example")));
        self::assertSame('bad_resource', self::kind(static fn() => Account::parse("ana@social.example:80\n")));
        $url = 'https://social.example/';
        $long = $url . str_repeat('a', Account::MOST_RESOURCE - \strlen($url));
        self::assertSame('ok', self::kind(static fn() => Resource::parse($long)));
        self::assertSame('bad_resource', self::kind(static fn() => Resource::parse("{$long}a")));
    }

    public function testARequestsDateIsReadAsRfc2822AndWrittenAsHttpWritesIt(): void
    {
        $at = new DateTimeImmutable('2027-01-15T08:00:00Z')->getTimestamp() * 1000;
        self::assertSame($at, Date::rfc2822('Fri, 15 Jan 2027 08:00:00 GMT'));
        self::assertSame($at, Date::rfc2822('15 jan 27 09:00 +0100 (a (nested) comment)'));
        self::assertSame($at + 59_000, Date::rfc2822('Fri, 15 Jan 2027 03:00:60 EST'));
        self::assertSame(
            new DateTimeImmutable('1999-01-15T08:00:00Z')->getTimestamp() * 1000,
            Date::rfc2822('15 Jan 1999 08:00:00 A'),
        );
        // A year of three digits is one past 1900, as RFC 2822 reads an obsolete one.
        self::assertSame($at, Date::rfc2822('15 Jan 127 08:00 GMT'));
        self::assertSame($at, Date::rfc2822('15 Jan 2027 08:00 GMT (an \\) escaped)'));
        $wrongs = [
            '', 'Sat, 15 Jan 2027 08:00:00 GMT', '32 Jan 2027 08:00:00 GMT', '15 Jam 2027 08:00:00 GMT',
            '15 Jan 2027 08:00:00 GMT x', '15 Jan 7 08:00 GMT', '15 Jan 2027 24:00 GMT', 'Fri',
            '15 Jan 2027 08:00 +2600', '15Jan 2027 08:00 GMT', 'Fri 15 Jan 2027 08:00 GMT', '15 Ja',
            '15 Jan 2027 08:00GMT', '15 Jan 2027 08:00 1', '15 Jan 2027 08:00 GMT (left open',
        ];
        foreach ($wrongs as $wrong) {
            self::assertNull(Date::rfc2822($wrong), $wrong);
        }
        self::assertSame(
            'Fri, 15 Jan 2027 08:00:00 GMT',
            Date::written(new DateTimeImmutable('2027-01-15T09:00:00+01:00')),
        );
    }

    public function testAnIdIsTakenOnlyAsTheUrlParserWritesItAndAHostOnlyAsAName(): void
    {
        $ids = new Ids();
        self::assertSame('https://xn--caf-dma.example', $ids->origin('https://xn--caf-dma.example/a?b=c#d'));
        $longest = 'https://' . str_repeat('a', 63) . '.example';
        self::assertSame($longest, $ids->origin("{$longest}/"));
        $any = new Ids(true, true);
        self::assertSame('http://a.example:8080', $any->origin('http://a.example:8080/'));
        self::assertNull($ids->origin('https://a.example:8443/'));
        self::assertNull($ids->origin('http://a.example/'));
        $wrongs = [
            'https://0x7f.1/', 'https://a..b/', 'https://A.example/', 'https://a.example:443/',
            'https://a.example/%2E/', 'https://a.example/a b', 'https://a.example', 'https://ana@a.example/',
            'wss://a.example/', 'https://10.0.0.1/', 'https://a.example./', 'https://a_b.example/',
            'https://-a.example/', 'https://a-.example/', 'https://' . str_repeat('a', 64) . '.example/',
            'https://' . str_repeat('a.', 127) . 'a/',
        ];
        foreach ($wrongs as $wrong) {
            self::assertNull($any->origin($wrong), $wrong);
        }
        self::assertTrue($ids->sameOrigin('https://a.example/1', 'https://a.example/2'));
        self::assertFalse($ids->sameOrigin('https://a.example/1', 'https://b.example/2'));
        self::assertFalse($ids->sameOrigin('https://A.example/1', 'https://A.example/1'));
        self::assertSame('a.example', Resource::parse('https://%41.example:0443/')->host);
        self::assertSame('a.example:8080', Resource::parse('http://a.example:8080')->host);
        self::assertSame('a-b.example.', Account::parse('ana@a-b.example.')->host);
        self::assertSame('bad_resource', self::kind(static fn() => Account::parse('ana@a.123')));
    }

    public function testIdsTakePlainHttpAndAPortEachWhereTheyAreAskedTo(): void
    {
        $ids = new Ids();
        self::assertSame([false, false], [$ids->http(), $ids->ports()]);
        self::assertSame([true, false], [$ids->withHttp()->http(), $ids->withHttp()->ports()]);
        self::assertSame([false, true], [$ids->withPorts()->http(), $ids->withPorts()->ports()]);
        self::assertSame([true, true], [$ids->withHttp()->withPorts()->http(), $ids->withPorts()->withHttp()->ports()]);
        self::assertSame('http://a.example:8080', $ids->withHttp()->withPorts()->origin('http://a.example:8080/'));
    }
}
