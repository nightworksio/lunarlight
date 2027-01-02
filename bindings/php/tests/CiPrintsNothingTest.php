<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Ci;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Ci\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made holding a credential, printed every way PHP prints an
 * object and refused by `serialize`.
 */
final class CiPrintsNothingTest extends TestCase
{
    private const string TOKEN = 'n0t-a-real-one-4u';

    private const string PATH = 'a-signed-path-9z';

    /**
     * Every class of ci the extension registers, as each other component's `made()` lists its own.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        $asking = static fn(): Ci\Asking => Ci\Asking::github(
            new Secret('https://token.example/' . self::PATH),
            new Secret(self::TOKEN),
        );

        return [
            Ci\Ask::class => [static fn(): object => new Ci\Ask('a', 'T', 'c'), self::TOKEN],
            Ci\Asking::class => [$asking, self::TOKEN, self::PATH],
            Ci\IdTokenError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => $asking()->read(
                    new Response(200, body: '{"value":"' . self::TOKEN . '"}'),
                )),
                self::TOKEN,
                self::PATH,
            ],
            Ci\IdToken::class => [null, self::TOKEN],
            Ci\Log::class => [null, self::TOKEN],
            Ci\LogLine::class => [
                static function (): object {
                    $line = new Ci\LogLine();
                    $line->written(self::TOKEN, false);

                    return $line;
                },
                self::TOKEN,
            ],
            Ci\Annotation::class => [
                static fn(): object => new Ci\Annotation(Ci\Level::Error, self::TOKEN)->title(self::PATH),
                self::TOKEN,
                self::PATH,
            ],
            Ci\OutputError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Ci\Log::output('n', self::TOKEN, 'n')),
                self::TOKEN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }
}
