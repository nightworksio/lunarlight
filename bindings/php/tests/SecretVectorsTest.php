<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;

/**
 * Every vector under `vectors/secret/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is told by what its input holds; the shapes are written at the
 * head of `crates/lunarlight-secret/tests/vectors.rs`.
 */
final class SecretVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'secret';

    protected function answer(Input $input): array
    {
        return match (true) {
            $input->has('redaction') => ['ok' => Secret::redaction($input->maybe('redaction'))],
            $input->has('expires') => ['ok' => ['expired' => self::expired($input)]],
            $input->has('name') => ['ok' => ['secret' => Withholder::isSecret($input->text('name'))]],
            $input->has('lines') => ['ok' => array_map(self::withheld(...), $input->texts('lines'))],
            $input->has('said') => [
                'ok' => Withholder::standard()->excerpt($input->text('said'), $input->number('most')),
            ],
            default => ['ok' => self::takenOut($input)],
        };
    }

    /**
     * What the withholder makes of `line`, in the order the vectors write it.
     *
     * @return array<string, mixed>
     */
    private static function withheld(string $line): array
    {
        $standard = Withholder::standard();
        $worded = Withholder::marking('(set, not shown)');
        self::assertNotNull($worded);

        return [
            'withheld' => $standard->withheld($line),
            'text' => $standard->withheldText($line),
            'query' => $standard->withoutQuery($line),
            'credentials' => $standard->withoutCredentials($line),
            'none' => $standard->withheldBy($line, static fn(string $name): bool => false),
            'all' => $standard->withheldBy($line, static fn(string $name): bool => true),
            'secret' => Withholder::isSecret($line),
            'login' => Withholder::login($line),
            'worded' => $worded->withheldText($line),
            'marker' => Withholder::marking($line) !== null,
        ];
    }

    /**
     * Whether a secret issued until the input's `expires`, or for no time where that is null, has
     * expired at its `at`.
     */
    private static function expired(Input $input): bool
    {
        $secret = Secret::named('TOKEN', 'hunter2');
        $expires = $input->maybe('expires');
        $held = $expires === null ? $secret : $secret->withExpires(new DateTimeImmutable($expires));

        return $held->expiredAt(new DateTimeImmutable($input->text('at')));
    }

    /** The text with the known secrets taken out, each by its redaction or by the bare marker. */
    private static function takenOut(Input $input): string
    {
        $named = $input->any('named') === true;
        $secrets = array_map(
            static fn(Input $known): Secret => new Secret($known->text('value'), $known->maybe('name')),
            $input->objects('secrets'),
        );

        return SecretText::withoutSecrets(
            $input->text('text'),
            $secrets,
            static fn(Secret $secret): string => $named ? $secret->redacted() : Secret::REDACTED,
        );
    }
}
