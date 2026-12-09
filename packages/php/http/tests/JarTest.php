<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use DateTimeImmutable;
use InvalidArgumentException;
use LogicException;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\Jar;
use Lunarlight\Http\JarError;
use Lunarlight\Http\JarKind;
use Lunarlight\Http\Response;
use Lunarlight\Http\Scope;
use Lunarlight\Http\SetCookie;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\TestCase;

final class JarTest extends TestCase
{
    private const string LOGIN = 'http://127.0.0.1:8080/api/v2/auth/login';

    private const string QUEUE = 'http://127.0.0.1:8080/api/v2/torrents/info';

    private const string OTHER = 'http://127.0.0.1:9696/api/v1/indexer';

    public function testACookieSetByOneServiceIsNeverSentToAnotherAndComesBackToItsOwn(): void
    {
        $jar = new Jar(self::clock());
        self::assertSame(Scope::Origin, $jar->keptBy());
        self::assertSame([], $jar->store(self::LOGIN, self::answered('SID=a-session-token; path=/')));
        self::assertNull(self::sent($jar, self::OTHER));
        self::assertNull(self::sent($jar, 'https://127.0.0.1:8080/'));
        self::assertSame('SID=a-session-token', self::sent($jar, self::QUEUE));
        self::assertSame('SID=[REDACTED]', (string) $jar->header(self::QUEUE));
    }

    public function testByHostACookieGoesToEveryPortBothSchemesAndByItsDomainTheHostsUnderIt(): void
    {
        $jar = (new Jar(self::clock()))->scope(Scope::Host);
        self::assertSame(Scope::Host, $jar->keptBy());
        $jar->store(self::LOGIN, self::answered('SID=a; path=/'));
        self::assertSame('SID=a', self::sent($jar, self::OTHER));
        self::assertSame('SID=a', self::sent($jar, 'https://127.0.0.1/'));
        self::assertNull(self::refused($jar, 'https://api.example.com/', 'w=1; Domain=.Example.com'));
        self::assertSame('w=1', self::sent($jar, 'https://www.example.com/'));
        self::assertNull(self::sent($jar, 'https://notexample.com/'));
        $origin = new Jar(self::clock());
        self::assertNull(self::refused($origin, 'https://api.example.com/', 'w=1; Domain=example.com'));
        self::assertNull(self::sent($origin, 'https://www.example.com/'));
        self::assertSame('w=1', self::sent($origin, 'https://api.example.com/'));
    }

    public function testADomainTheHostIsNotWithinAPublicSuffixOrAnAddressUnderAnotherIsRefused(): void
    {
        $set = 'https://api.example.co.uk/';
        foreach ([Scope::Origin, Scope::Host] as $scope) {
            $jar = (new Jar(self::clock()))->scope($scope)->publicSuffixes(['.CO.uk']);
            $refused = $jar->store(
                $set,
                self::answered('a=1; Domain=other.example', 'b=1; Domain=co.uk', 'c=1; Domain=uk'),
            );
            self::assertSame(
                [JarKind::Domain, JarKind::PublicSuffix, JarKind::PublicSuffix],
                array_map(static fn(JarError $error): JarKind => $error->reason, $refused),
            );
            self::assertNull(self::refused($jar, $set, 'a=1; Domain=example.co.uk'));
            self::assertSame(1, $jar->len());
        }
        $host = (new Jar(self::clock()))->scope(Scope::Host);
        self::assertSame('public_suffix', self::refused($host, 'http://localhost/', 'a=1; Domain=localhost.'));
        self::assertNull(self::refused($host, 'http://localhost/', 'a=1; Domain=localhost'));
        self::assertNull(self::sent($host, 'http://a.localhost/'));
        self::assertSame('domain', self::refused($host, 'http://10.0.0.1/', 'b=1; Domain=0.0.1'));
        self::assertSame('public_suffix', self::refused($host, 'http://a.0x7f/', 'b=1; Domain=0x7f'));
        self::assertSame('public_suffix', self::refused($host, 'http://[::1]/', 'b=1; Domain=1]'));
        self::assertNull(self::refused($host, 'http://b.a.example./', 'b=1; Domain=a.example.'));
    }

    public function testSecureSameSiteAndThePrefixesHoldWhatTheyPromise(): void
    {
        $jar = (new Jar(self::clock()))->scope(Scope::Host);
        self::assertSame('secure', self::refused($jar, 'http://a.example/', 's=1; Secure'));
        self::assertNull(self::refused($jar, 'https://a.example/', 's=1; Secure'));
        self::assertNull(self::sent($jar, 'http://a.example/'));
        self::assertSame('overwrite', self::refused($jar, 'http://a.example/x', 's=2; Path=/x'));
        self::assertNull(self::refused($jar, 'http://b.example/', 's=2'));
        self::assertSame('same_site', self::refused($jar, 'https://a.example/', 'n=1; SameSite=None'));
        self::assertSame('prefix', self::refused($jar, 'https://a.example/', '__Secure-a=1'));
        self::assertSame(
            'prefix',
            self::refused($jar, 'https://a.example/', '__Host-a=1; Secure; Path=/; Domain=a.example'),
        );
        self::assertNull(self::refused($jar, 'https://a.example/', '__Host-a=1; Secure; Path=/'));
        $origin = new Jar(self::clock());
        self::assertNull(self::refused($origin, 'https://a.example/', 's=1; Secure'));
        self::assertNull(self::refused($origin, 'http://a.example/', 's=2'));
    }

    public function testAControlCharacterALongCookieOrAUrlThatIsNoHttpOneIsRefused(): void
    {
        $jar = new Jar(self::clock());
        self::assertSame('character', self::refused($jar, 'https://a.example/', "a=1\x01"));
        self::assertSame('character', self::refused($jar, 'https://a.example/', "a=1; Domain=a\x7F.example"));
        self::assertNull(self::refused($jar, 'https://a.example/', "a=1\t2\u{e9}"));
        $jar->set('https://a.example/', SetCookie::new('a', Secret::of(str_repeat('v', 4095))));
        self::assertSame(1, $jar->len());
        $long = SetCookie::new('a', Secret::of(str_repeat('v', 4096)));
        try {
            $jar->set('https://a.example/', $long);
            self::fail('a long cookie was kept');
        } catch (JarError $refused) {
            self::assertSame(JarKind::TooLong, $refused->reason);
            self::assertSame("a cookie's name and value are 4096 bytes at most together", $refused->getMessage());
        }
        self::assertSame('url', self::refused($jar, 'ftp://a.example/', 'a=1'));
        self::assertSame('url', self::refused($jar, 'https://:443/', 'a=1'));
        self::assertNull($jar->header('mailto:a@a.example'));
        foreach (JarKind::cases() as $kind) {
            self::assertNotSame('', $kind->says());
        }
        self::assertSame(
            'a `__Secure-` cookie is secure, and a `__Host-` one secure, with no domain and the path `/`',
            JarKind::Prefix->says(),
        );
    }

    public function testAPathHoldsItselfAndWhatIsBelowItTheLongestFirst(): void
    {
        $jar = new Jar(self::clock());
        $url = 'https://a.example/docs/web/page';
        $jar->set($url, self::cookie('deep=1'));
        $jar->set($url, self::cookie('root=1; Path=/'));
        $jar->set($url, self::cookie('slash=1; Path=/docs/'));
        self::assertSame('deep=1; slash=1; root=1', self::sent($jar, 'https://a.example/docs/web/x'));
        self::assertSame('slash=1; root=1', self::sent($jar, 'https://a.example/docs/webby'));
        self::assertSame('root=1', self::sent($jar, 'https://a.example'));
        $jar->set('https://a.example', self::cookie('top=1'));
        self::assertSame('root=1; top=1', self::sent($jar, 'https://user@a.example/x'));
    }

    public function testACookieLivesAsItsMaxAgeOrItsExpiresSaysHeldTo400Days(): void
    {
        $clock = self::clock();
        $jar = new Jar($clock);
        $url = 'https://a.example/';
        $jar->set($url, self::cookie('m=1; Max-Age=10; Expires=Wed, 09 Jun 2100 10:18:14 GMT'));
        $jar->set($url, self::cookie('far=1; Expires=Wed, 09 Jun 2100 10:18:14 GMT'));
        $jar->set($url, self::cookie('s=1'));
        $clock->advance(9_000);
        self::assertSame('m=1; far=1; s=1', self::sent($jar, $url));
        $clock->advance(1_000);
        self::assertSame('far=1; s=1', self::sent($jar, $url));
        $clock->advance(400 * 86_400_000 - 10_000);
        self::assertSame('s=1', self::sent($jar, $url));
        $jar->set($url, self::cookie('s=; Max-Age=0'));
        self::assertTrue($jar->isEmpty());
        $written = new Jar($clock);
        $written->set($url, SetCookie::new('w', Secret::of('1'))->maxAge(4_294_967_295));
        $clock->advance(400 * 86_400_000 - 1);
        self::assertSame(1, $written->len());
        $clock->advance(1);
        self::assertSame(0, $written->len());
        $last = new Jar(new StoppedClock(new DateTimeImmutable('@253402207200')));
        $last->set($url, self::cookie('a=1; Max-Age=5'));
        self::assertSame(1, $last->len());
    }

    public function testATimeIsReadToTheMicrosecond(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('@1700000000.900000'));
        $jar = new Jar($clock);
        $jar->set('https://a.example/', self::cookie('a=1; Max-Age=1'));
        $clock->advance(999);
        self::assertSame(1, $jar->len());
        $clock->advance(1);
        self::assertSame(0, $jar->len());
    }

    public function testALimitBelowOneIsRefused(): void
    {
        foreach ([[0, 1], [1, 0], [-1, 3000]] as [$perKey, $total]) {
            try {
                (new Jar(self::clock()))->limits($perKey, $total);
                self::fail("a jar held {$perKey} and {$total}");
            } catch (InvalidArgumentException $refused) {
                self::assertSame('a jar holds a whole number of cookies above 0', $refused->getMessage());
            }
        }
        self::assertSame(1, (new Jar(self::clock()))->limits(1, 1)->__debugInfo()['perKey']);
    }

    public function testPastItsLimitsTheCookieUsedLongestAgoGoesAndOfTwoUsedAtOnceTheOneMadeFirst(): void
    {
        $jar = (new Jar(self::clock()))->limits(2, 3);
        $a = 'https://a.example/';
        $b = 'https://b.example/';
        $jar->set($a, self::cookie('one=1'));
        $jar->set($a, self::cookie('two=1'));
        self::sent($jar, $a);
        $jar->set($a, self::cookie('three=1'));
        self::assertSame('two=1; three=1', self::sent($jar, $a));
        $jar->set($a, self::cookie('two=2'));
        self::assertSame('two=2; three=1', self::sent($jar, $a));
        $jar->set($b, self::cookie('four=1'));
        $jar->set($b, self::cookie('five=1'));
        self::assertSame('three=1', self::sent($jar, $a));
        self::assertSame(3, $jar->len());
        $jar->clear();
        self::assertTrue($jar->isEmpty());
        self::assertSame(50, (new Jar(self::clock()))->__debugInfo()['perKey']);
    }

    public function testNothingItSaysShowsANameOrAValueAndItIsNotSerialised(): void
    {
        $jar = (new Jar(self::clock()))->publicSuffixes(['co.uk']);
        $jar->set('https://a.example/', self::cookie('session-of-alice=s3cr3t'));
        $jar->publicSuffixes(['shire.example']);
        $shown = print_r($jar, true) . var_export($jar, true) . print_r((array) $jar, true)
            . var_export($jar->__debugInfo(), true) . json_encode($jar);
        foreach (['alice', 's3cr3t', 'a.example', 'shire'] as $hidden) {
            self::assertStringNotContainsString($hidden, $shown);
        }
        self::assertSame(
            ['scope' => Scope::Origin, 'perKey' => 50, 'total' => 3000, 'suffixes' => 1, 'held' => 1],
            $jar->__debugInfo(),
        );
        try {
            serialize($jar);
            self::fail('the jar was serialised');
        } catch (LogicException $refused) {
            self::assertStringContainsString('not serialised', $refused->getMessage());
        }
        $this->expectException(LogicException::class);
        unserialize('O:19:"Lunarlight\Http\Jar":0:{}');
    }

    private static function clock(): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable('@1700000000'));
    }

    private static function cookie(string $text): SetCookie
    {
        return SetCookie::parse($text) ?? self::fail("{$text} is no cookie");
    }

    private static function refused(Jar $jar, string $url, string $text): ?string
    {
        try {
            $jar->set($url, self::cookie($text));

            return null;
        } catch (JarError $refused) {
            return $refused->kind;
        }
    }

    private static function sent(Jar $jar, string $url): ?string
    {
        return $jar->header($url)?->expose();
    }

    private static function answered(string ...$cookies): Response
    {
        return new Response(
            200,
            array_values(array_map(static fn(string $cookie): array => ['Set-Cookie', $cookie], $cookies)),
            '',
        );
    }
}
