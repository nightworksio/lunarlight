<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Cassette\Recorder;
use Lunarlight\Clock\Clock;
use Lunarlight\Gateway\Slack;
use Lunarlight\Http\Jar;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Session;
use Lunarlight\Http\Step;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\Redact\Learned;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Engine;
use Random\Randomizer;
use stdClass;
use WeakReference;

/**
 * A class that keeps a value of PHP's, a callable or a clock, tells PHP's cycle collector of it: an
 * object whose callable keeps the object itself is freed by `gc_collect_cycles()`, with what it
 * holds, and does not wait for the end of a long-running worker.
 */
final class CyclesTest extends TestCase
{
    /** @return array<string, array{Closure(stdClass): object}> each made keeping `box`, which keeps it back */
    public static function kept(): array
    {
        return [
            'a formatter, by its functions' => [
                static fn(stdClass $box): object => new Formatter('en', null, [
                    'held' => static fn(): mixed => $box,
                ]),
            ],
            'a learned, by its clock' => [static fn(stdClass $box): object => new Learned(4)->timed(self::clock($box))],
            'a recorder, by its client' => [
                static fn(stdClass $box): object => new Recorder(
                    static fn(Request $request): Response => $box->held instanceof Response
                        ? $box->held
                        : new Response(204),
                ),
            ],
            'a step, by what it found' => [static fn(stdClass $box): object => Step::done($box)],
            'a session of a gateway, by its randomizer' => [
                static fn(stdClass $box): object => new Slack\Session(
                    Secret::of('slack-app-token'),
                    new Slack\Settings(),
                    new Randomizer(self::engine($box)),
                ),
            ],
            'a jar, by its clock' => [static fn(stdClass $box): object => new Jar(self::clock($box))],
            'a session, by its clock' => [
                static fn(stdClass $box): object => Session::handed(new Jar(self::clock($box)), 'X-Session'),
            ],
        ];
    }

    /** @param Closure(stdClass): object $made */
    #[DataProvider('kept')]
    public function testAnObjectThatKeepsItselfIsCollected(Closure $made): void
    {
        $weak = self::cycle($made);
        gc_collect_cycles();

        self::assertNull($weak->get());
    }

    /**
     * What `made` makes, kept back by what it keeps, and known only by a weak reference.
     *
     * @param Closure(stdClass): object $made
     *
     * @return WeakReference<object>
     */
    private static function cycle(Closure $made): WeakReference
    {
        $box = new stdClass();
        $object = $made($box);
        $box->held = $object;

        return WeakReference::create($object);
    }

    /** An engine that keeps `box`. */
    private static function engine(stdClass $box): Engine
    {
        return new readonly class ($box) implements Engine {
            public function __construct(public stdClass $box)
            {
            }

            public function generate(): string
            {
                return 'eight by';
            }
        };
    }

    /** A clock that keeps `box`. */
    private static function clock(stdClass $box): Clock
    {
        return new readonly class ($box) implements Clock {
            public function __construct(public stdClass $box)
            {
            }

            public function now(): DateTimeImmutable
            {
                return new DateTimeImmutable('2026-01-01T00:00:00Z');
            }
        };
    }
}
