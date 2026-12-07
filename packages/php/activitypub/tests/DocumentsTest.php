<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Internal\Date;
use Lunarlight\ActivityPub\Internal\Structured;
use Lunarlight\ActivityPub\Internal\Url;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Media;
use Lunarlight\ActivityPub\NodeInfo\Located;
use Lunarlight\ActivityPub\NodeInfo\NodeInfo;
use Lunarlight\ActivityPub\WebFinger\Account;
use Lunarlight\ActivityPub\WebFinger\Jrd;
use Lunarlight\ActivityPub\WebFinger\Link;
use Lunarlight\ActivityPub\WebFinger\Resource;
use Lunarlight\ActivityPub\WebFinger\WebFinger;
use PHPUnit\Framework\TestCase;

final class DocumentsTest extends TestCase
{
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
        foreach (['ana', '@social.example', 'a b@social.example', 'ana@10.0.0.1', 'ana@x:123456', 'ana@-x', str_pad('a@', 2100, 'x')] as $wrong) {
            self::assertSame('bad_resource', self::kind(static fn() => Account::parse($wrong)), $wrong);
        }
        $url = Resource::parse('HTTPS://Social.Example:443/users/ana');
        self::assertSame(
            ['social.example', 'HTTPS://Social.Example:443/users/ana', 'HTTPS://Social.Example:443/users/ana', null],
            [$url->host, $url->uri(), $url->url, $url->account],
        );
        foreach (['https:///x', 'https:\\\\x', 'https://user@x.example/', 'https://10.0.0.1/', str_repeat('x', 2049)] as $wrong) {
            self::assertSame('bad_resource', self::kind(static fn() => Resource::parse($wrong)), $wrong);
        }
    }

    public function testAWebFingerRequestAsksForItsResourceAndRelationsAndAQueryIsReadAsAForm(): void
    {
        $request = WebFinger::request(Resource::parse('acct:anab@social.example'), ['self', "a b/\u{e9}*~"], 'tester/1.0', new Limits(10));
        self::assertSame(
            'https://social.example/.well-known/webfinger?resource=acct%3Aanab%40social.example&rel=self&rel=a+b%2F%C3%A9*%7E',
            $request->url,
        );
        self::assertSame(['application/jrd+json', 10], [$request->header('accept'), $request->most]);
        [$resource, $rels] = WebFinger::asked('&rel=a+b%2F%C3%A9&resource=acct%3Aana%40x.example&other=1&bare&rel=%zz%');
        self::assertSame(['acct:ana@x.example', ["a b/\u{e9}", '%zz%']], [$resource->uri(), $rels]);
        self::assertSame(["\u{fffd}"], WebFinger::asked('resource=acct:ana@x.example&rel=%FF')[1]);
        self::assertSame('missing', self::kind(static fn() => WebFinger::asked('rel=self')));
        self::assertSame('bad_resource', self::kind(static fn() => WebFinger::asked('resource=a@x.example&resource=a@x.example')));
    }

    public function testAJrdIsReadAskedForItsActorAndWhatItNamesAndWrittenWithItsKeysInOrder(): void
    {
        $account = Account::parse('ana@social.example');
        $jrd = Jrd::ofActor($account, 'https://social.example/users/ana')
            ->link(new Link('http://ostatus.org/schema/1.0/subscribe')->templated('https://social.example/follow?u={uri}'));
        self::assertSame('https://social.example/users/ana', $jrd->actor());
        self::assertTrue($jrd->names(Resource::ofAccount(Account::parse('ANA@social.example'))));
        self::assertFalse($jrd->names(Resource::parse('https://social.example/users/ANA')));
        self::assertSame(
            '{"subject":"acct:ana@social.example","aliases":["https://social.example/users/ana"],"links":[{"rel":"self","type":"application/activity+json","href":"https://social.example/users/ana"},{"rel":"http://ostatus.org/schema/1.0/subscribe","template":"https://social.example/follow?u={uri}"}]}',
            $jrd->toJson(),
        );
        self::assertSame('{"links":[]}', new Jrd()->toJson());
        self::assertEquals($jrd, Jrd::read($jrd->toJson()));
        self::assertSame('no_actor', self::kind(static fn() => new Jrd(null, [], [new Link('self')->to('x')])->actor()));
        self::assertSame('no_actor', self::kind(static fn() => new Jrd(null, [], [new Link('self')->typed(Media::ACTIVITY_JSON)])->actor()));
        foreach (['{"links":{}}', '{"links":[1]}', '{"links":[{}]}', '{"aliases":"x"}', '{"aliases":[1]}', '{"subject":1}'] as $wrong) {
            self::assertNotSame('ok', self::kind(static fn() => Jrd::read($wrong)), $wrong);
        }
    }

    public function testNodeInfoIsDiscoveredReadAndWritten(): void
    {
        $discovered = NodeInfo::discover('social.example', 'tester/1.0');
        self::assertSame(
            ['https://social.example/.well-known/nodeinfo', 'application/json'],
            [$discovered->url, $discovered->header('accept')],
        );
        $located = Located::read(NodeInfo::links('https://social.example/nodeinfo/2.1'));
        self::assertSame(['2.1', 'https://social.example/nodeinfo/2.1'], [$located->version, $located->fetch('a')->url]);
        $https = '{"links":[{"rel":"https://nodeinfo.diaspora.software/ns/schema/2.0","href":"x"},{"rel":"other"},{"href":"y"}]}';
        self::assertSame('2.0', Located::read($https)->version);
        foreach (['{}' => 'no_schema', '{"links":{}}' => 'shape', '{"links":[1]}' => 'shape', '{"links":[{"rel":"other","href":"x"}]}' => 'no_schema'] as $wrong => $why) {
            self::assertSame($why, self::kind(static fn() => Located::read($wrong)), $wrong);
        }
        $info = NodeInfo::read('{"version":"1.0","software":{"name":"x","homepage":"https://x.example"},"protocols":{"inbound":["a","b"],"outbound":["b","c"]},"usage":{"users":{"total":1},"localPosts":2},"metadata":"none"}');
        self::assertSame([['a', 'b', 'c'], null, 1, 2], [$info->protocols, $info->nodeName, $info->usage->users, $info->usage->localPosts]);
        self::assertSame(
            '{"version":"2.1","software":{"name":"x","homepage":"https://x.example"},"protocols":["a","b","c"],"services":{"inbound":[],"outbound":[]},"openRegistrations":false,"usage":{"users":{"total":1},"localPosts":2},"metadata":{}}',
            $info->toJson(),
        );
        foreach (['{"version":"2.1","software":{"name":"x"},"protocols":{"inbound":"a"}}', '{"version":"2.1","software":{"name":"x"},"protocols":1}'] as $wrong) {
            self::assertSame('shape', self::kind(static fn() => NodeInfo::read($wrong)), $wrong);
        }
    }

    public function testADocumentIsReadAsJsonWithinItsLimitsAsTheRustCrateReadsIt(): void
    {
        self::assertSame('ok', self::kind(static fn() => Jrd::read("\u{feff}" . '{"links":[]}')));
        $wrongs = ['', '{', '{"links":[1,]}', '{"a" 1}', '"\ud800"', '{"a":"\x"}', "{\"a\":\"\x01\"}", '{"a":01}', "{\"a\":\"\xff\"}", '{} x'];
        foreach ($wrongs as $wrong) {
            self::assertSame('not_json', self::kind(static fn() => Jrd::read($wrong)), $wrong);
        }
        self::assertSame('repeated', self::kind(static fn() => Jrd::read('{"links":[],"links":[]}')));
        self::assertSame('not_object', self::kind(static fn() => Jrd::read('[]')));
        self::assertSame('too_deep', self::kind(static fn() => Jrd::read('{"a":[[]]}', new Limits(depth: 2))));
        self::assertSame('ok', self::kind(static fn() => Jrd::read('{"a":[]}', new Limits(depth: 2))));
        self::assertSame('too_deep', self::kind(static fn() => Jrd::read('{}', new Limits(depth: -1))));
        self::assertSame('too_large', self::kind(static fn() => Jrd::read('{}', new Limits(bytes: 1))));
        self::assertSame('ok', self::kind(static fn() => Jrd::read('{}', new Limits(bytes: 2))));
    }

    public function testAStructuredDictionaryAndItsByteSequencesAreReadAsRfc9651WritesThem(): void
    {
        $read = Structured::dictionary('a=:AQ==:, b=?1;p=2, c="x\"y", d=token/x, e=-1.5, f=@1, g=%"%c3%a9", h=(1 "a" :AA==:);q, i, a=:Ag==:');
        self::assertIsArray($read);
        self::assertSame(['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'], array_column($read, 0));
        self::assertSame(['a', "\x02"], $read[0]);
        $wrongs = ['A=1', 'a=', 'a=:AQ=', 'a=1,', 'a=1 b=2', "a=\"\x01\"", 'a=1234567890123456', 'a=1.1234', 'a=%"%zz"', 'a=?2', 'a=(1', 'a=1;', '-a=1'];
        foreach ($wrongs as $wrong) {
            self::assertNull(Structured::dictionary($wrong), $wrong);
        }
        self::assertSame("\x01", Structured::lenient('AQ'));
        self::assertNull(Structured::lenient('A'));
        self::assertNull(Structured::lenient('A=AA'));
    }

    public function testDatesAreReadAsRfc2822AndHttpWriteThem(): void
    {
        $at = new DateTimeImmutable('2027-01-15T08:00:00Z')->getTimestamp() * 1000;
        self::assertSame($at, Date::rfc2822('Fri, 15 Jan 2027 08:00:00 GMT'));
        self::assertSame($at, Date::rfc2822('15 jan 27 09:00 +0100 (a (nested) comment)'));
        self::assertSame($at + 59_000, Date::rfc2822('Fri, 15 Jan 2027 03:00:60 EST'));
        self::assertSame(new DateTimeImmutable('1999-01-15T08:00:00Z')->getTimestamp() * 1000, Date::rfc2822('15 Jan 1999 08:00:00 A'));
        $wrongs = ['', 'Sat, 15 Jan 2027 08:00:00 GMT', '32 Jan 2027 08:00:00 GMT', '15 Jam 2027 08:00:00 GMT', '15 Jan 2027 08:00:00 GMT x', '15 Jan 7 08:00 GMT', '15 Jan 2027 24:00 GMT', 'Fri', '15 Jan 2027 08:00 +2600'];
        foreach ($wrongs as $wrong) {
            self::assertNull(Date::rfc2822($wrong), $wrong);
        }
        self::assertNull(Date::http('Friday, 15 Jan 2027 08:00:00 GMT'));
        self::assertSame($at, Date::http('Sat, 15 Jan 2027 08:00:00 GMT'));
        self::assertNull(Date::http(str_repeat('x', 65)));
        self::assertSame('Fri, 15 Jan 2027 08:00:00 GMT', Date::written(new DateTimeImmutable('2027-01-15T09:00:00+01:00')));
    }

    public function testAnIdIsTakenOnlyAsTheUrlParserWritesItAndAHostOnlyAsAName(): void
    {
        self::assertSame(['https', 'xn--caf-dma.example', null], Url::canonical('https://xn--caf-dma.example/a?b=c#d', false, false));
        $wrongs = ['https://0x7f.1/', 'https://a..b/', 'https://A.example/', 'https://a.example:443/', 'https://a.example/%2E/', 'https://a.example/a b', 'https://a.example'];
        foreach ($wrongs as $wrong) {
            self::assertNull(Url::canonical($wrong, true, true), $wrong);
        }
        self::assertSame('a.example', Url::hostOf('https://%41.example:0443/'));
        self::assertSame('a.example:8080', Url::hostOf('http://a.example:8080'));
        self::assertNull(Url::hostOf('ftp://a.example/'));
        self::assertTrue(Url::hostName('a-b.example.'));
        self::assertFalse(Url::hostName('a.123'));
        self::assertSame([null, 'a', '/b', 'c'], Url::split('//a/b?c'));
    }
}
