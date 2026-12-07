<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Bare;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HostName;
use Lunarlight\Http\HostNameError;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\InnerList;
use Lunarlight\Http\Item;
use Lunarlight\Http\Reference;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;

/**
 * Each vector of `vectors/http/date/`, `retry-after/`, `structured/dictionary/`, `host/` and
 * `resolve/`, answered as the Rust crate's `tests/vectors.rs` describes them. The rest of the crate
 * is Rust's alone.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'http';

    /** The vector that is answered, which says what kind of answer a host name's case wants. */
    private string $case = '';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            Vector::paths(self::COMPONENT),
            static fn(string $case): bool => str_starts_with($case, 'date/')
                || str_starts_with($case, 'retry-after/')
                || str_starts_with($case, 'structured/dictionary/')
                || str_starts_with($case, 'host/')
                || str_starts_with($case, 'resolve/'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->case = $path;
        parent::testTheVectorIsAnswered($path);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        if ($input->has('name')) {
            return $this->host($input);
        }
        if ($input->has('reference')) {
            return ['ok' => Reference::resolve($input->text('base'), $input->text('reference'))];
        }
        if ($input->has('text')) {
            return ['ok' => HttpDate::seconds($input->text('text'))];
        }
        if ($input->has('headers')) {
            $headers = [];
            foreach ($input->list('headers') as $pair) {
                self::assertIsArray($pair);
                [$name, $value] = $pair;
                self::assertIsString($name);
                self::assertIsString($value);
                $headers[] = [$name, $value];
            }
            $wait = Headers::retryAfter($headers);

            return ['ok' => $wait === null ? null : (int) floor(round($wait * 1e9) / 1e6)];
        }
        try {
            $members = Structured::dictionary($input->text('field'));
        } catch (StructuredError $error) {
            return ['ok' => ['malformed' => $error->at]];
        }
        $shown = [];
        foreach ($members as $key => $member) {
            $shown[] = [(string) $key, self::member($member)];
        }

        return ['ok' => ['members' => $shown]];
    }

    /**
     * The answer to a vector below `host/`: what the name reads as, the fault it is refused for,
     * or whether it names the same host as another.
     *
     * @return array<string, mixed>
     */
    private function host(Input $input): array
    {
        $text = $input->text('name');
        if (str_contains($this->case, '/host/same/')) {
            return ['ok' => HostName::of($text)->same(HostName::of($input->text('other')))];
        }
        try {
            $name = HostName::of($text);
        } catch (HostNameError $refused) {
            return str_contains($this->case, '/host/refused/')
                ? ['ok' => ['kind' => $refused->kind, 'at' => $refused->at]]
                : ['error' => $refused->kind];
        }
        self::assertStringContainsString('/host/read/', $this->case);

        return ['ok' => ['folded' => $name->folded(), 'rooted' => $name->rooted(), 'labels' => $name->labels()]];
    }

    /** @return array<string, mixed> */
    private static function member(Item|InnerList $member): array
    {
        return $member instanceof Item
            ? self::item($member)
            : ['inner' => array_map(self::item(...), $member->items), 'parameters' => self::parameters($member->parameters)];
    }

    /** @return array<string, mixed> */
    private static function item(Item $item): array
    {
        return ['item' => self::bare($item->bare), 'parameters' => self::parameters($item->parameters)];
    }

    /**
     * @param array<string, Bare> $parameters
     *
     * @return list<array{string, array<string, mixed>}>
     */
    private static function parameters(array $parameters): array
    {
        $shown = [];
        foreach ($parameters as $key => $bare) {
            $shown[] = [(string) $key, self::bare($bare)];
        }

        return $shown;
    }

    /** @return array<string, mixed> */
    private static function bare(Bare $bare): array
    {
        if ($bare->kind === 'bytes') {
            self::assertIsString($bare->value);

            return ['bytes' => array_map(\ord(...), str_split($bare->value))];
        }

        return [$bare->kind => $bare->value];
    }
}
