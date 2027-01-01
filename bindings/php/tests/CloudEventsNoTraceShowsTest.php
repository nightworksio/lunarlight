<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\CloudEvents;
use Lunarlight\Http;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\CloudEvents\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class CloudEventsNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a document that is no event' => [static fn(): mixed => CloudEvents\Event::fromJson(self::SECRET)],
            'a batch of no events to answer' => [static fn(): mixed => CloudEvents\Event::eachOfBatch(self::SECRET)],
            'a batch that is none' => [static fn(): mixed => CloudEvents\Event::batchFromJson(self::SECRET)],
            'an extension of a control character' => [
                static fn(): mixed => new CloudEvents\Event('1', '/', 't')->withExtension('a', self::SECRET . "\n"),
            ],
            'an event whose data is not JSON' => [
                static fn(): mixed => new CloudEvents\Event('1', '/', 't')->withJson(self::SECRET),
            ],
            'a message whose body is no event' => [
                static fn(): mixed => CloudEvents\Received::read(
                    Http\Headers::received([['content-type', CloudEvents\Message::EVENT_JSON]]),
                    self::SECRET,
                ),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
