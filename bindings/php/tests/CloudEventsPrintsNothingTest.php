<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\CloudEvents;
use Lunarlight\Http\Headers;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\CloudEvents\` holds can be printed past what it is (AGENTS.md rule
 * 3), as NothingPrintsTest holds every other class the extension registers: each made, printed every
 * way PHP prints an object and refused by `serialize`. A source, an extension and the data may each
 * hold a credential: a dump shows an event's id and type, and its data by its kind and its length. A
 * refusal names an attribute and never its value. The credential here is made up.
 */
final class CloudEventsPrintsNothingTest extends TestCase
{
    /** A ticket a producer put where a value goes. */
    private const string TICKET = 'tkt_n0t-a-real-one-7c';

    /**
     * Every class of cloudevents the extension registers objects of, as
     * {@see NothingPrintsTest::made()} lists those of the other components.
     *
     * @return array<string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        return [
            CloudEvents\CloudEventError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => self::event()->withSubject(self::TICKET . "\n"),
                ),
                self::TICKET,
            ],
            CloudEvents\Limits::class => [static fn(): object => new CloudEvents\Limits(), self::TICKET],
            CloudEvents\Event::class => [static fn(): object => self::event(), self::TICKET],
            CloudEvents\Data::class => [static fn(): object => self::data(), self::TICKET],
            CloudEvents\Message::class => [
                static fn(): object => CloudEvents\Message::binary(self::event()),
                self::TICKET,
            ],
            CloudEvents\Received::class => [
                static fn(): object => CloudEvents\Received::read(
                    Headers::received([['content-type', CloudEvents\Message::EVENT_JSON]]),
                    self::event()->toJson(),
                ),
                self::TICKET,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** An event that holds the ticket wherever a value of its own goes. */
    private static function event(): CloudEvents\Event
    {
        return new CloudEvents\Event('1', '/' . self::TICKET, 'com.example.order.placed')
            ->withSubject(self::TICKET)
            ->withExtension('ticket', self::TICKET)
            ->withJson('"' . self::TICKET . '"');
    }

    /** The data of that event. */
    private static function data(): CloudEvents\Data
    {
        return self::event()->data() ?? throw new RuntimeException('the event has data');
    }
}
