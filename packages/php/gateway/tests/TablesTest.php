<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Lunarlight\Gateway\Discord;
use Lunarlight\Gateway\Limits;
use Lunarlight\Gateway\Slack;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/**
 * Every bound, every code and every word is the Rust crate's table, so the two cannot drift. A
 * wait is written there in milliseconds, as it is here.
 */
final class TablesTest extends TestCase
{
    /** @return iterable<string, array{string, string, class-string}> */
    public static function constants(): iterable
    {
        foreach ([
            'GATEWAY',
            'DOMAIN',
            'MOST_SENT',
            'RATE_WINDOW',
            'MOST_PAYLOAD_BYTES',
            'RESUMING_CLOSE',
            'ENDING_CLOSE',
            'DISPATCH', 'HEARTBEAT', 'IDENTIFY', 'RESUME', 'RECONNECT', 'INVALID_SESSION', 'HELLO', 'HEARTBEAT_ACK',
            'HELLO_WITHIN', 'BEAT', 'SHORTEST_BEAT', 'AFRESH_FROM', 'AFRESH_SPREAD', 'FATAL', 'UNRESUMABLE',
        ] as $name) {
            yield "discord {$name}" => ['discord', $name, Discord\Session::class];
        }
        foreach ([
            'API', 'DOMAIN', 'OPEN', 'MOST_ANSWER_BYTES', 'CLOSE', 'HELLO_WITHIN', 'RENEW_BEFORE', 'LINK_DISABLED',
            'REFUSED',
        ] as $name) {
            yield "slack {$name}" => ['slack', $name, Slack\Session::class];
        }
    }

    /** @param class-string $class */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $platform, string $name, string $class): void
    {
        self::assertSame(self::rust($platform, $name), new ReflectionClassConstant($class, $name)->getValue());
    }

    public function testTheShortestLifetimeIsTheRustCratesInMicroseconds(): void
    {
        $millis = self::rust('slack', 'SHORTEST_LIFETIME');
        self::assertIsInt($millis);
        self::assertSame(
            $millis * 1000,
            new ReflectionClassConstant(Slack\Session::class, 'SHORTEST_LIFETIME')->getValue(),
        );
    }

    public function testARefusalIsAsLongAsTheRustCratesLongest(): void
    {
        $most = self::rust('slack', 'MOST_CODE');
        self::assertIsInt($most);
        self::assertSame(
            "/^[a-z_]{1,{$most}}$/D",
            new ReflectionClassConstant(Slack\Session::class, 'CODE')->getValue(),
        );
    }

    public function testTheDefaultLimitsAreTheRustCrates(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('gateway')['LIMITS'] ?? null,
            ['bytes' => $limits->mostBytes(), 'depth' => $limits->mostDepth()],
        );
        self::assertSame(
            Tables::of('gateway')['LIMITS'] ?? null,
            ['bytes' => Limits::BYTES, 'depth' => Limits::DEPTH],
            'the default limits are named',
        );
    }

    /** The constant `name` of the Rust crate's module of `platform`. */
    private static function rust(string $platform, string $name): mixed
    {
        $tables = Tables::of('gateway')[$platform] ?? null;
        self::assertIsArray($tables);

        return $tables[$name] ?? null;
    }
}
