<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Gateway;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Gateway\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class GatewayNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a frame that is no JSON, holding a token' => [
                static function (): mixed {
                    $session = new Gateway\Discord\Session(
                        Secret::of(self::SECRET),
                        new Gateway\Discord\Identify(0),
                        new Gateway\Discord\Settings(),
                    );
                    $session->start(new DateTimeImmutable());

                    return $session->received(new DateTimeImmutable(), '{"token": "' . self::SECRET);
                },
            ],
            'an app-level token its header cannot carry' => [
                static fn(): mixed => new Gateway\Slack\Session(
                    Secret::of(self::SECRET . "\n"),
                    new Gateway\Slack\Settings(),
                ),
            ],
            'an acknowledgement with no connection, carrying a token' => [
                static fn(): mixed => new Gateway\Slack\Session(Secret::of('xapp-1'), new Gateway\Slack\Settings())
                    ->acknowledge('e-1', '{"token": "' . self::SECRET . '"}'),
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
