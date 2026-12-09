<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use Lunarlight\Secret\Withholder;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/secret/`, whose shapes are written at the head of
 * `crates/lunarlight-secret/tests/vectors.rs`. A case's kind is told by its first directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'secret';

    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'setting' => ['ok' => ['secret' => Withholder::isSecret($input->text('name'))]],
            'withheld' => ['ok' => array_map(self::withheld(...), $input->texts('lines'))],
            'excerpt' => [
                'ok' => Withholder::standard()->excerpt($input->text('said'), max($input->number('most'), 0)),
            ],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        };
    }

    /**
     * What this package makes of `line`, in the order the vectors write it.
     *
     * @return array<string, mixed>
     */
    private static function withheld(string $line): array
    {
        $standard = Withholder::standard();
        $worded = Withholder::marking('(set, not shown)') ?? $standard;

        return [
            'withheld' => $standard->withheld($line),
            'text' => $standard->withheldText($line),
            'query' => $standard->withoutQuery($line),
            'credentials' => $standard->withoutCredentials($line),
            'none' => $standard->withheldBy($line, static fn(): bool => false),
            'all' => $standard->withheldBy($line, static fn(): bool => true),
            'secret' => Withholder::isSecret($line),
            'login' => Withholder::login($line),
            'worded' => $worded->withheldText($line),
            'marker' => Withholder::marking($line) !== null,
        ];
    }
}
