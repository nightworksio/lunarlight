<?php

declare(strict_types=1);

namespace Lunarlight\Glob\Tests;

use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use Lunarlight\Glob\Options;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/glob/`, whose shapes are written at the head of
 * `crates/lunarlight-glob/tests/vectors.rs`. A case's kind is told by its first directory.
 *
 * The cases of `characters/` and `overlap/`, and those of `match/` that read a glob over a name,
 * strictly or within limits of the caller's, are passed over: this package does not answer them,
 * and the extension carries no `glob`, so no PHP engine does. Each is named, so the list empties
 * as the package goes.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'glob';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = [
        'characters/',
        'overlap/',
        'match/name-',
        'match/strict-',
        'match/limit-',
    ];

    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind()) {
                'match' => self::matched($input),
                'below' => self::below($input),
                default => throw new RuntimeException("no kind of case {$this->kind()}"),
            }];
        } catch (GlobError $error) {
            // What a refused glob leaves unread was known, as Rust reads it all.
            $input->any('paths');

            return ['error' => $error->kind()];
        }
    }

    /** @return array<string, mixed> */
    private static function matched(Input $input): array
    {
        $options = Options::new()
            ->deep(self::flag($input, 'deep', true))
            ->confined(self::flag($input, 'confined', false))
            ->classes(self::flag($input, 'classes', false))
            ->escapes(self::flag($input, 'escapes', false));
        $glob = Glob::with($input->text('glob'), $options);

        return [
            'base' => $glob->base(),
            'depth' => $glob->depth(),
            'literal' => $glob->isLiteral(),
            'matched' => array_values(array_filter($input->texts('paths'), $glob->matches(...))),
        ];
    }

    private static function below(Input $input): null
    {
        Glob::staysBelow($input->text('path'));

        return null;
    }

    /** The flag `name` of `input`, or `otherwise` where it is left out. */
    private static function flag(Input $input, string $name, bool $otherwise): bool
    {
        $flag = $input->any($name) ?? $otherwise;

        return \is_bool($flag) ? $flag : throw new RuntimeException("{$name} is not a flag");
    }
}
