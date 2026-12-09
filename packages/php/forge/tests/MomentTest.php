<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Tests;

use DateTimeImmutable;
use Lunarlight\Forge\Api;
use Lunarlight\Forge\Moment;
use Lunarlight\Forge\Which;
use PHPUnit\Framework\TestCase;

final class MomentTest extends TestCase
{
    public function testAMomentIsReadAsTheRustCrateReadsOne(): void
    {
        foreach ([
            '2026-01-01T00:00:00Z' => '2026-01-01T00:00:00Z',
            '2026-01-01t00:00Z' => '2026-01-01T00:00:00Z',
            '2026-01-01 00Z' => '2026-01-01T00:00:00Z',
            '20260101T000000Z' => '2026-01-01T00:00:00Z',
            '2026-01-01T00:00:00,5+01' => '2025-12-31T23:00:00.5Z',
            '2026-01-01T00:00:60Z' => '2026-01-01T00:00:59Z',
            '2024-02-29T00:00:00Z' => '2024-02-29T00:00:00Z',
            '+002026-01-01T00:00:00Z' => '2026-01-01T00:00:00Z',
            '-009999-01-02T01:59:59Z' => '-009999-01-02T01:59:59Z',
            '9999-12-30T22:00:00.999999999Z' => '9999-12-30T22:00:00.999999999Z',
            '2026-01-01T00:00:00+25:59:59' => '2025-12-30T22:00:01Z',
            '2026-01-01T00:00:00-0130' => '2026-01-01T01:30:00Z',
            '2026-01-01T00:00:00+01:30:00.5' => '2025-12-31T22:29:59Z',
            '0000-01-01T00:00:00Z' => '0000-01-01T00:00:00Z',
            '-000001-12-31T23:59:59Z' => '-000001-12-31T23:59:59Z',
            '-000400-02-29T12:00:00Z' => '-000400-02-29T12:00:00Z',
            '0999-03-01T00:00:00Z' => '0999-03-01T00:00:00Z',
            '2026-01-01T10:00:00.081+01:00' => '2026-01-01T09:00:00.081Z',
            '2026-01-01T00:00:00Z[UTC]' => '2026-01-01T00:00:00Z',
            '2026-01-01T00:00:00Z[!Europe/Amsterdam][u-ca=iso8601]' => '2026-01-01T00:00:00Z',
            '2026-01-01T00:00:00Z[+01:00]' => '2026-01-01T00:00:00Z',
            '2026-01-01T00:00:00Z[u-ca=iso8601]' => '2026-01-01T00:00:00Z',
        ] as $written => $read) {
            self::assertSame($read, (string) Moment::parse($written), $written);
        }
        foreach ([
            '2026-01-01T00:00:61Z', '2026-02-29T00:00:00Z', '2026-13-01T00:00:00Z', '2026-04-31T00:00:00Z',
            '-000000-01-01T00:00:00Z', '-009999-01-02T01:59:58Z', '9999-12-30T22:00:01Z', '2026-01-01T00:00:00+26',
            '2026-01-01T00:00:00+01:60', '2026-01-01T00:00:00.1234567891Z', '2026-01-01T24:00:00Z',
            '2026-01-01T00:60:00Z', '2026-01-01T00:00:00', '2026-01-01Z', '2026-01-01T00:00:00.Z',
            '2026-01-01T00:00:00+01:0030', '2026-01-01T00:00:00Z[', '2026-01-01T00:00:00Z[+26:00]',
            '2026-01-01T00:00:00Z[UTC][!u-ca=iso8601]', '2026-01-01T00:00:00Z[UTC/]', '2026-01-01T00:00:00Z[1]',
            "2026-01-01T00:00:00Z\n",
        ] as $refused) {
            self::assertNull(Moment::parse($refused), $refused);
        }
    }

    public function testAMomentIsOneWithADate(): void
    {
        $at = new DateTimeImmutable('1969-12-31T23:59:59.25Z');
        $moment = Moment::of($at);
        self::assertSame(
            [-1, 250_000_000, '1969-12-31T23:59:59.25Z'],
            [$moment->seconds, $moment->nanos, (string) $moment],
        );
        self::assertEquals($at, $moment->toDateTime());
        self::assertStringEndsWith(
            '&updated_after=1969-12-31T23:59:59.25Z',
            Api::gitlab()->repository('a/b')->issues(Which::Open)->since($moment)->start()->url->expose(),
        );
        self::assertStringEndsWith(
            '&since=1969-12-31T23:59:59.25Z',
            Api::github()->repository('a/b')->issues(Which::All)->since($at)->start()->url->expose(),
        );
    }
}
