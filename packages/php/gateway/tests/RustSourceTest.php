<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Lunarlight\Gateway\Discord;
use Lunarlight\Gateway\Slack;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;

/** Every bound, every code and every word is the Rust crate's, so the two cannot drift. */
final class RustSourceTest extends TestCase
{
    private const string CRATE = 'crates/lunarlight-gateway/src/';

    /** What a millisecond is of each unit a Rust `Duration` is written in. */
    private const array UNITS = [
        'Duration::from_millis' => 1,
        'Duration::from_secs' => 1000,
        'Duration::from_mins' => 60_000,
    ];

    /** @return iterable<string, array{string, string, class-string, string}> */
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
            yield "discord {$name}" => ['discord.rs', $name, Discord\Session::class, $name];
        }
        foreach ([
            'API', 'DOMAIN', 'OPEN', 'MOST_ANSWER_BYTES', 'CLOSE', 'HELLO_WITHIN', 'RENEW_BEFORE', 'LINK_DISABLED',
            'REFUSED',
        ] as $name) {
            yield "slack {$name}" => ['slack.rs', $name, Slack\Session::class, $name];
        }
    }

    /** @param class-string $class */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $file, string $rust, string $class, string $php): void
    {
        self::assertSame(
            self::value(RustConstants::in(self::CRATE . $file, $rust)),
            new ReflectionClassConstant($class, $php)->getValue(),
        );
    }

    public function testTheShortestLifetimeIsTheRustCratesInMicroseconds(): void
    {
        $millis = self::value(RustConstants::in(self::CRATE . 'slack.rs', 'SHORTEST_LIFETIME'));
        self::assertIsInt($millis);
        self::assertSame(
            $millis * 1000,
            new ReflectionClassConstant(Slack\Session::class, 'SHORTEST_LIFETIME')->getValue(),
        );
    }

    public function testARefusalIsAsLongAsTheRustCratesLongest(): void
    {
        [$most] = RustConstants::in(self::CRATE . 'slack.rs', 'MOST_CODE');
        self::assertSame(
            "/^[a-z_]{1,{$most}}$/D",
            new ReflectionClassConstant(Slack\Session::class, 'CODE')->getValue(),
        );
    }

    /**
     * What the parts of a Rust constant come to: a duration in milliseconds, a product, a word or
     * a number, or a list.
     *
     * @param list<string|int> $parts
     *
     * @return int|string|list<string|int>
     */
    private static function value(array $parts): int|string|array
    {
        $unit = self::UNITS[$parts[0] ?? ''] ?? null;
        if ($unit !== null) {
            // A number written with `_` between its digits is read as a number and the names after it.
            return (int) str_replace('_', '', implode('', \array_slice($parts, 1))) * $unit;
        }
        if (\count($parts) === 2 && \is_int($parts[0]) && $parts[1] === 1024) {
            return $parts[0] * $parts[1];
        }

        return \count($parts) === 1 ? $parts[0] : $parts;
    }
}
