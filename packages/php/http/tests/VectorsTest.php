<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Bare;
use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HostName;
use Lunarlight\Http\HostNameError;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\InnerList;
use Lunarlight\Http\Item;
use Lunarlight\Http\Link;
use Lunarlight\Http\LinkError;
use Lunarlight\Http\MediaType;
use Lunarlight\Http\Percent;
use Lunarlight\Http\PercentError;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Reference;
use Lunarlight\Http\Response;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;

/**
 * Each vector of `vectors/http/date/`, `retry-after/`, `structured/dictionary/`, `host/`,
 * `resolve/`, `base/`, `rate-limit/`, `link/`, `percent/` and `media/`, answered as the Rust
 * crate's `tests/vectors.rs` describes them. The rest of the crate is Rust's alone.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'http';

    /** The vector that is answered, which says what kind of answer a host name's or a base's case wants. */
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
                || str_starts_with($case, 'resolve/')
                || str_starts_with($case, 'base/')
                || str_starts_with($case, 'rate-limit/')
                || str_starts_with($case, 'link/')
                || str_starts_with($case, 'percent/')
                || str_starts_with($case, 'media/'),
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
        if (str_contains($this->case, '/http/base/')) {
            return $this->base($input);
        }
        if (str_contains($this->case, '/http/rate-limit/')) {
            $response = new Response($input->number('status'), self::headers($input), '');
            $wait = $response->rateLimitWait();

            return ['ok' => ['limited' => $response->rateLimited(), 'wait' => self::millis($wait)]];
        }
        if (str_contains($this->case, '/http/link/')) {
            return self::links(new Response(200, self::headers($input), ''));
        }
        if (str_contains($this->case, '/http/media/')) {
            $media = MediaType::parse($input->text('text'));

            return ['ok' => $media === null ? null : [
                'essence' => $media->essence(),
                'type' => $media->type(),
                'subtype' => $media->subtype(),
                'suffix' => $media->suffix(),
                'json' => $media->isJson(),
                'xml' => $media->isXml(),
                'parameters' => $media->parameters(),
                'written' => $media->written(),
            ]];
        }
        if (str_contains($this->case, '/http/percent/')) {
            return $this->percent($input);
        }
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
            return ['ok' => self::millis(Headers::retryAfter(self::headers($input)))];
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

    /**
     * The answer to a vector below `base/`: what a text reads as under a policy for plain `http`,
     * whether a URL is below a base, or how an origin is written.
     *
     * @return array<string, mixed>
     */
    private function base(Input $input): array
    {
        if (str_contains($this->case, '/base/origin/')) {
            return ['ok' => Base::originOf($input->text('url'))];
        }
        if (str_contains($this->case, '/base/below/')) {
            return ['ok' => Base::new($input->text('base'), Plain::Allowed)->holds($input->text('url'))];
        }
        self::assertStringContainsString('/base/read/', $this->case);
        $text = $input->text('text');
        $plain = match ($written = $input->text('plain')) {
            'refused' => Plain::Refused,
            'loopback' => Plain::Loopback,
            'allowed' => Plain::Allowed,
            default => self::fail("no such plain: {$written}"),
        };
        try {
            $base = $input->any('endpoint') === true ? Base::endpoint($text, $plain) : Base::new($text, $plain);
        } catch (BaseError $refused) {
            return ['error' => $refused->kind];
        }

        return ['ok' => ['origin' => $base->origin(), 'path' => $base->path(), 'query' => $base->query()]];
    }

    /**
     * The answer to a vector below `percent/`: a text encoded, decoded leniently into its bytes, or
     * decoded strictly into text or refused.
     *
     * @return array<string, mixed>
     */
    private function percent(Input $input): array
    {
        $text = $input->text('text');
        if (str_contains($this->case, '/percent/encode/')) {
            return ['ok' => Percent::encode($text, $input->maybe('kept') ?? '')];
        }
        if (str_contains($this->case, '/percent/decode/')) {
            return ['ok' => array_map(\ord(...), str_split(Percent::decode($text)))];
        }
        self::assertStringContainsString('/percent/text/', $this->case);
        try {
            return ['ok' => Percent::decodeText($text)];
        } catch (PercentError $refused) {
            return ['ok' => ['kind' => $refused->kind, 'at' => $refused->at]];
        }
    }

    /**
     * The answer to a vector below `link/`: each link of the response, its target, its relations
     * and its parameters, or why they could not be read.
     *
     * @return array<string, mixed>
     */
    private static function links(Response $response): array
    {
        try {
            $links = $response->links();
        } catch (LinkError $refused) {
            return ['error' => $refused->kind];
        }

        return ['ok' => array_map(static fn(Link $link): array => [
            'target' => $link->target()->expose(),
            'relations' => $link->relations(),
            'parameters' => array_map(
                static fn(array $parameter): array => [$parameter[0], $parameter[1]->expose()],
                $link->parameters(),
            ),
        ], $links)];
    }

    /**
     * The headers of a vector, each name and value.
     *
     * @return list<array{string, string}>
     */
    private static function headers(Input $input): array
    {
        $headers = [];
        foreach ($input->list('headers') as $pair) {
            self::assertIsArray($pair);
            [$name, $value] = $pair;
            self::assertIsString($name);
            self::assertIsString($value);
            $headers[] = [$name, $value];
        }

        return $headers;
    }

    /** A wait in seconds as a vector holds it: its whole milliseconds, as Rust's `Duration` counts them. */
    private static function millis(?float $wait): ?int
    {
        return $wait === null ? null : (int) floor(round($wait * 1e9) / 1e6);
    }

    /** @return array<string, mixed> */
    private static function member(Item|InnerList $member): array
    {
        return $member instanceof Item
            ? self::item($member)
            : [
                'inner' => array_map(self::item(...), $member->items),
                'parameters' => self::parameters($member->parameters),
            ];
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
