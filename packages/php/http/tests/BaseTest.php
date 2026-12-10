<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use LogicException;
use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\BaseFault;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Reference;
use PHPUnit\Framework\TestCase;

/** The cases of the Rust crate's own tests of a base, answered the same. */
final class BaseTest extends TestCase
{
    public function testHttpsIsABaseWhereverItPoints(): void
    {
        foreach ([
            'https://api.example', 'https://api.example/', 'https://Git.Example:443/api/v4/', 'https://[::1]:8443/x',
            'https://10.0.0.1',
        ] as $text) {
            foreach (Plain::cases() as $plain) {
                $base = Base::new($text, $plain);
                self::assertSame($text, (string) $base);
                self::assertSame($text, $base->asStr());
                self::assertFalse($base->isPlain());
            }
        }
    }

    public function testPlainHttpGoesOnlyWhereItIsAllowed(): void
    {
        $loopback = [
            'http://localhost:8080/realms/test', 'http://LOCALHOST/token', 'http://127.0.0.1/token',
            'http://[::1]:9000/token',
        ];
        $elsewhere = [
            'http://server.example.com/token', 'http://localhost.example.com/token', 'http://127.0.0.2/token',
            'http://keycloak:8080/realms/test',
        ];
        foreach ($loopback as $text) {
            self::assertSame(BaseFault::Plain, self::fault($text, Plain::Refused), $text);
            self::assertTrue(Base::new($text, Plain::Loopback)->isPlain());
            self::assertNull(self::fault($text, Plain::Allowed), $text);
        }
        foreach ($elsewhere as $text) {
            self::assertSame(BaseFault::Plain, self::fault($text, Plain::Refused), $text);
            self::assertSame(BaseFault::Plain, self::fault($text, Plain::Loopback), $text);
            self::assertNull(self::fault($text, Plain::Allowed), $text);
        }
        self::assertSame(BaseFault::Plain, self::fault('http://localhost'));
    }

    public function testEachFaultIsNamed(): void
    {
        foreach ([
            ['https://api.example/a b', BaseFault::Character],
            ['https://bücher.example', BaseFault::Character],
            ["https://api.example/\x7F", BaseFault::Character],
            ['', BaseFault::Scheme],
            ['ftp://api.example', BaseFault::Scheme],
            ['HTTPS://api.example', BaseFault::Scheme],
            ['https:/api.example', BaseFault::Scheme],
            ['api.example/v1', BaseFault::Scheme],
            ['https://user@api.example', BaseFault::Login],
            ['https://:pass@api.example', BaseFault::Login],
            ['http://user:pass@localhost', BaseFault::Login],
            ['https://', BaseFault::Host],
            ['https:///v1', BaseFault::Host],
            ['https://[]/v1', BaseFault::Host],
            ['https://[::1', BaseFault::Host],
            ['https://[', BaseFault::Host],
            ['https://[::1]x', BaseFault::Host],
            ['https://api.example:', BaseFault::Host],
            ['https://api.example:80a', BaseFault::Host],
            ['https://api.example:80:80', BaseFault::Host],
            ['https://api.example/?tenant=a', BaseFault::Query],
            ['https://api.example/#top', BaseFault::Fragment],
            ['https://api.example/?a#top', BaseFault::Fragment],
        ] as [$text, $expected]) {
            self::assertSame($expected, self::fault($text, Plain::Allowed), $text);
        }
    }

    public function testAnEndpointKeepsItsQuery(): void
    {
        $endpoint = Base::endpoint('http://localhost:8080/token?tenant=a', Plain::Loopback);
        self::assertSame('tenant=a', $endpoint->query());
        self::assertSame('/token', $endpoint->path());
        self::assertFalse($endpoint->isOrigin());
        self::assertSame('https://api.example/token?', (string) Base::endpoint('https://api.example/token?'));
        try {
            Base::endpoint('https://api.example/token?a#b');
            self::fail('the endpoint was taken');
        } catch (BaseError $error) {
            self::assertSame(BaseFault::Fragment, $error->fault);
        }
    }

    public function testABaseIsAnOriginWhereItHasNoPath(): void
    {
        self::assertTrue(Base::new('https://registry.example')->isOrigin());
        self::assertTrue(Base::new('https://registry.example/')->isOrigin());
        self::assertFalse(Base::new('https://registry.example/v2')->isOrigin());
        self::assertNull(Base::new('https://registry.example/v2')->query());
    }

    public function testAUrlIsBelowABaseOfItsOriginAndPath(): void
    {
        $base = Base::new('https://Git.Example:443/api/v4/');
        self::assertSame('https://git.example', $base->origin());
        self::assertSame('/api/v4/', $base->path());
        foreach ([
            ['https://git.example/api/v4/projects', true],
            ['https://GIT.example:443/api/v4/projects?page=2', true],
            ['https://user@git.example/api/v4/x', true],
            ['https://git.example/api/v4/', true],
            ['https://git.example/api/v4', false],
            ['https://git.example/api/v40/x', false],
            ['https://git.example/api/x', false],
            ['http://git.example/api/v4/x', false],
            ['https://git.example:8443/api/v4/x', false],
            ['https://other.example/api/v4/x', false],
            ['/api/v4/x', false],
        ] as [$url, $below]) {
            self::assertSame($below, $base->holds($url), $url);
        }
        $root = Base::new('https://api.github.com');
        self::assertTrue($root->holds('https://api.github.com/repos'));
        self::assertFalse($root->holds('https://api.github.com'));
    }

    public function testAnOriginIsWrittenOneWay(): void
    {
        foreach ([
            ['HTTPS://Blobs.Example:443/x?y', 'https://blobs.example'],
            ['http://h.example:8080/', 'http://h.example:8080'],
            ['http://h.example:80/', 'http://h.example'],
            ['http://h.example:0080', 'http://h.example'],
            ['https://h.example:000', 'https://h.example:0'],
            ['https://user:pass@h.example/', 'https://h.example'],
            ['https://a@b@h.example/', 'https://h.example'],
            ['https://[::1]:5000/v2/', 'https://[::1]:5000'],
            ['ftp://h.example/', null],
            ['/relative', null],
            ['https:no-authority', null],
            ['https://:8080', null],
            ['https://h.example:x', null],
        ] as [$url, $origin]) {
            self::assertSame($origin, Base::originOf($url), $url);
        }
    }

    public function testAnErrorNamesItsFaultAndNeverTheText(): void
    {
        try {
            Base::new('https://user:hunter2@api.example');
            self::fail('the base was taken');
        } catch (BaseError $error) {
            self::assertSame(['login', 'the URL has a login in it'], [$error->kind, $error->getMessage()]);
            self::assertStringNotContainsString('hunter2', (string) $error);
        }
        foreach (BaseFault::cases() as $fault) {
            self::assertStringStartsWith('the URL ', $fault->says());
            self::assertSame($fault->value, new BaseError($fault)->kind);
        }
        self::assertSame(
            ['plain' => true, 'origin' => 'http://localhost'],
            Base::endpoint('http://localhost/x?', Plain::Loopback)->__debugInfo(),
        );
        self::assertSame(
            ['scheme' => 'https', 'authority' => 11, 'path' => 2, 'query' => null, 'fragment' => 0],
            Reference::split('https://u:hunter2@a/x#')->__debugInfo(),
        );
    }

    public function testAUrlLedToShowsItsOriginAlone(): void
    {
        $shown = Base::led('https://blobs.example/a?sig=s3cr3t');
        self::assertSame(['https://blobs.example[REDACTED]', 'https://blobs.example/a?sig=s3cr3t'], [
            $shown->redacted(),
            $shown->expose(),
        ]);
        foreach (['data:text/plain,x', 'https://u:p@blobs.example/a', 'https://Blobs.example/a'] as $whole) {
            self::assertSame(['[REDACTED]', $whole], [Base::led($whole)->redacted(), Base::led($whole)->expose()]);
        }
        self::assertSame('https://blobs.example:8443[REDACTED]', Base::led('https://blobs.example:8443/')->redacted());
    }

    public function testNoExportNorSerialisingShowsTheText(): void
    {
        $base = Base::endpoint('https://push.example/send/c4p4b1l1ty?t=1');
        self::assertSame('https://push.example/send/c4p4b1l1ty?t=1', (string) $base);
        foreach ([var_export($base, true), print_r((array) $base, true), (string) json_encode($base)] as $shown) {
            self::assertStringNotContainsString('c4p4b1l1ty', $shown);
        }
        try {
            serialize($base);
            self::fail('serialised');
        } catch (LogicException) {
        }
        $this->expectException(LogicException::class);
        unserialize(\sprintf('O:%d:"%s":0:{}', \strlen(Base::class), Base::class));
    }

    private static function fault(string $text, Plain $plain = Plain::Refused): ?BaseFault
    {
        try {
            Base::new($text, $plain);
        } catch (BaseError $error) {
            return $error->fault;
        }

        return null;
    }

    public function testAPortIs16BitsWithAnyZerosBeforeIt(): void
    {
        foreach (['0', '65535', '065535', '0000000000000000000080', '00'] as $port) {
            self::assertSame('/v1', Base::new("https://api.example:{$port}/v1", Plain::Refused)->path(), $port);
        }
        foreach (['65536', '99999', '100000', '4294967297', str_repeat('9', 40)] as $port) {
            self::assertNull(Base::originOf("https://api.example:{$port}/"), $port);
            try {
                Base::new("https://api.example:{$port}/v1", Plain::Refused);
                self::fail("{$port} was taken");
            } catch (BaseError $refused) {
                self::assertSame('host', $refused->kind, $port);
            }
        }
    }
}
