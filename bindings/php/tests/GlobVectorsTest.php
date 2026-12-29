<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Glob\Candidate;
use Lunarlight\Glob\Capture;
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use Lunarlight\Glob\Limits;
use Lunarlight\Glob\Options;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;
use stdClass;

/**
 * Every vector under `vectors/glob/`, answered by the extension's classes as the crate's own runner
 * answers it, `overlap/` among them. A case's kind is told by its first directory; the shapes are
 * written at the head of `crates/lunarlight-glob/tests/vectors.rs`. Every part of an input is read
 * before a glob is, as a glob refused ends the answer.
 */
final class GlobVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'glob';

    protected function answer(Input $input): array
    {
        $kind = strstr((string) $this->dataName(), '/', true);

        try {
            return ['ok' => match ($kind) {
                'begins' => self::begun($input->texts('texts'), self::glob($input, $input->text('glob'))),
                'match' => self::matched($input->texts('paths'), self::glob($input, $input->text('glob'))),
                'characters' => self::glob($input, $input->text('glob'))->literalCharacters(),
                'overlap' => self::overlap($input),
                'captures', 'word' => self::captures($input),
                'fill' => self::fill($input),
                'below' => self::below($input->text('path')),
                'kept' => self::kept($input->text('path')),
                default => throw new RuntimeException("no kind of case {$kind}"),
            }];
        } catch (GlobError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** `text`, read with the options of the vector, each left out as the crate's default. */
    private static function glob(Input $input, string $text): Glob
    {
        $limits = new Limits()
            ->bytes(self::number($input, 'most_bytes') ?? Limits::MOST_BYTES)
            ->product(self::number($input, 'most_product') ?? Limits::MOST_PRODUCT)
            ->slot(self::number($input, 'most_slot') ?? Limits::MOST_SLOT);
        $options = new Options()
            ->deep(self::flag($input, 'deep') ?? true)
            ->confined(self::flag($input, 'confined') ?? false)
            ->classes(self::flag($input, 'classes') ?? false)
            ->questions(self::flag($input, 'questions') ?? true)
            ->escapes(self::flag($input, 'escapes') ?? false)
            ->segments(self::flag($input, 'segments') ?? true)
            ->strict(self::flag($input, 'strict') ?? false)
            ->slots(self::flag($input, 'slots') ?? false)
            ->limits($limits);

        return new Glob($text, $options);
    }

    private static function flag(Input $input, string $name): ?bool
    {
        $flag = $input->any($name);

        return $flag === null || \is_bool($flag) ? $flag : throw new RuntimeException("{$name} is not a flag");
    }

    private static function number(Input $input, string $name): ?int
    {
        return $input->has($name) ? $input->number($name) : null;
    }

    /**
     * Those of `texts` a path the glob matches could begin with.
     *
     * @param list<string> $texts
     * @return list<string>
     */
    private static function begun(array $texts, Glob $glob): array
    {
        return array_values(array_filter($texts, $glob->couldMatch(...)));
    }

    /**
     * @param list<string> $paths
     * @return array<string, mixed>
     */
    private static function matched(array $paths, Glob $glob): array
    {
        return [
            'base' => $glob->base(),
            'depth' => $glob->depth(),
            'literal' => $glob->isLiteral(),
            'matched' => array_values(array_filter($paths, $glob->matches(...))),
        ];
    }

    /** Whether the two globs of the vector overlap, the same either way round. */
    private static function overlap(Input $input): bool
    {
        $globs = array_map(static fn(string $text): Glob => self::glob($input, $text), $input->texts('globs'));
        $one = $globs[0] ?? throw new RuntimeException('an overlap is of two globs');
        $other = $globs[1] ?? throw new RuntimeException('an overlap is of two globs');
        self::assertCount(2, $globs);
        self::assertSame($one->overlaps($other), $other->overlaps($one));

        return $one->overlaps($other);
    }

    /** What each wildcard of the glob took of each path, under the path: an object, whatever the paths are. */
    private static function captures(Input $input): stdClass
    {
        $paths = $input->texts('paths');
        $accepts = $input->any('accepts');
        $glob = self::glob($input, $input->text('glob'));
        $predicate = $accepts === null ? null : self::predicate($accepts);
        $taken = [];
        foreach ($paths as $path) {
            $captures = $glob->captures($path, $predicate);
            // A path the predicate lets match is one the glob matches, and without a predicate the
            // two are the same paths.
            $matched = $glob->matches($path);
            self::assertTrue($captures === null || $matched, $path);
            self::assertTrue($accepts !== null || ($captures !== null) === $matched, $path);
            $taken[$path] = $captures === null ? null : array_map(
                static fn(Capture $capture): array => self::taken($path, $capture),
                $captures->all(),
            );
        }

        return (object) $taken;
    }

    /**
     * What `capture` took, as a vector writes it, held to where it says it took it of `path`.
     *
     * @return array<string, string>
     */
    private static function taken(string $path, Capture $capture): array
    {
        self::assertSame($capture->text, substr($path, $capture->start, $capture->end - $capture->start));
        $taken = ['wildcard' => $capture->wildcard->value, 'text' => $capture->text];

        return $capture->name === null ? $taken : [...$taken, 'name' => $capture->name];
    }

    /**
     * A predicate that has a slot of each name `accepts` holds take only the texts it lists for the
     * name, where what follows is a text it lists for that, each any where it is left out; a slot of
     * any other name takes any text.
     *
     * @return Closure(Candidate): bool
     */
    private static function predicate(mixed $accepts): Closure
    {
        if (!$accepts instanceof stdClass) {
            throw new RuntimeException('accepts is not an object');
        }
        $held = [];
        foreach ((array) $accepts as $name => $accepted) {
            if (!$accepted instanceof stdClass) {
                throw new RuntimeException("accepts.{$name} is not an object");
            }
            $listed = (array) $accepted;
            $held[(string) $name] = [self::listed($listed['texts'] ?? null), self::listed($listed['after'] ?? null)];
        }

        return static function (Candidate $candidate) use ($held): bool {
            [$texts, $after] = $held[$candidate->name] ?? [null, null];

            return ($texts === null || \in_array($candidate->text, $texts, true))
                && ($after === null || \in_array($candidate->after, $after, true));
        };
    }

    /** @return ?list<string> */
    private static function listed(mixed $texts): ?array
    {
        if ($texts === null) {
            return null;
        }
        if (!\is_array($texts) || !array_is_list($texts)) {
            throw new RuntimeException('a list of texts was expected');
        }

        return array_map(
            static fn(mixed $text): string => \is_string($text) ? $text : throw new RuntimeException('not a text'),
            $texts,
        );
    }

    /** The path the glob writes back from what it, or the glob `from`, took of the vector's path. */
    private static function fill(Input $input): ?string
    {
        $path = $input->text('path');
        $values = self::values($input->any('values'));
        $from = $input->maybe('from');
        $glob = self::glob($input, $input->text('glob'));
        $captures = ($from === null ? $glob : self::glob($input, $from))->captures($path);
        if ($captures === null) {
            return null;
        }
        $written = $glob->fill($captures, $values);
        // What is written is a path the glob matches.
        self::assertTrue($glob->matches($written), $written);

        return $written;
    }

    /** @return array<array-key, string> each slot's value under its name */
    private static function values(mixed $values): array
    {
        if ($values === null) {
            return [];
        }
        if (!$values instanceof stdClass) {
            throw new RuntimeException('values is not an object');
        }

        return array_map(
            static fn(mixed $value): string => \is_string($value) ? $value : throw new RuntimeException('not a text'),
            (array) $values,
        );
    }

    /** Nothing, where the path stays below its root. */
    private static function below(string $path): null
    {
        Glob::staysBelow($path);

        return null;
    }

    /**
     * The segments the path keeps, which joined are kept as themselves.
     *
     * @return list<string>
     */
    private static function kept(string $path): array
    {
        $kept = Glob::keptBelow($path);
        self::assertSame($kept, Glob::keptBelow(implode('/', $kept)), $path);

        return $kept;
    }
}
