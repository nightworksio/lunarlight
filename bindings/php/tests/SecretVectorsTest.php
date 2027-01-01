<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\BoundError;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Printing;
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
            $input->has('hosts') => self::boundRead($input),
            $input->has('pieces') => ['ok' => self::whole($input)],
            $input->has('address') => ['ok' => self::textOf($input->objects('address'))->withoutCredentials()],
            $input->has('path') => ['ok' => Withholder::standard()->pathWithoutCredentials($input->text('path'))],
            $input->has('texts') => ['ok' => array_map(static fn(string $text): array => [
                'address' => new SecretText([$text])->withoutCredentials(),
                'path' => Withholder::standard()->pathWithoutCredentials($text),
            ], $input->texts('texts'))],
            $input->has('repeated') => ['ok' => self::repeated($input)],
            $input->has('bound') => ['ok' => self::boundSent($input)],
            $input->has('redaction') => ['ok' => Secret::redaction($input->maybe('redaction'))],
            $input->has('expires') => ['ok' => ['expired' => self::expired($input)]],
            $input->has('presented') => [
                'ok' => ['matches' => new Secret($input->text('held'))->matches($input->text('presented'))],
            ],
            $input->has('name') => ['ok' => ['secret' => Withholder::isSecret($input->text('name'))]],
            $input->has('lines') => ['ok' => array_map(self::withheld(...), $input->texts('lines'))],
            $input->has('strict') => ['ok' => array_map(self::strictly(...), $input->texts('strict'))],
            $input->has('said') => [
                'ok' => Withholder::standard()->excerpt($input->text('said'), $input->number('most')),
            ],
            default => ['ok' => self::takenOut($input)],
        };
    }

    /**
     * How much is shown of a long text of each piece of the input's `repeated`, alone and behind a
     * word of `bytes` times `front`: as the path of a URL, as a path and as lines of prose.
     *
     * @return list<array<string, array<string, int>>>
     */
    private static function repeated(Input $input): array
    {
        $bytes = $input->number('bytes');
        $behind = str_repeat($input->text('front'), $bytes);
        $shown = static fn(string $text): array => [
            'address' => strlen(new SecretText(['https://a/' . $text])->withoutCredentials()),
            'path' => strlen(Withholder::standard()->pathWithoutCredentials($text)),
            'withheld' => strlen(Withholder::standard()->withheldText($text)),
        ];

        return array_map(static function (string $piece) use ($bytes, $behind, $shown): array {
            $alone = str_repeat($piece, intdiv($bytes, strlen($piece)));

            return ['alone' => $shown($alone), 'behind' => $shown($behind . $alone)];
        }, $input->texts('repeated'));
    }

    /**
     * The hosts the input's `hosts` bind a secret to, each once in the form it is matched in, or
     * the refusal of the first that is no host: where it stands, its fault and the byte it is at.
     *
     * @return array<string, mixed>
     */
    private static function boundRead(Input $input): array
    {
        try {
            return ['ok' => new Bound($input->texts('hosts'))->hosts];
        } catch (BoundError $refused) {
            return [
                'error' => $refused->kind(),
                'place' => $refused->place,
                'reason' => $refused->reason->value,
                'at' => $refused->at,
            ];
        }
    }

    /**
     * Why a secret of the input's `name` and `value`, bound in turn to each of its `bound`, may not
     * be sent to its `host`, and whether any printing of the secret, of what it is bound to, of
     * what a request keeps of it or of the refusal shows the value. With `derived`, it is the
     * secret `derived()` makes from that one, its value the value followed by `-derived`, that is
     * asked and shown.
     *
     * @return array<string, mixed>
     */
    private static function boundSent(Input $input): array
    {
        $value = $input->text('value');
        $secret = self::boundInTurn(new Secret($value, $input->maybe('name')), $input);
        if ($input->any('derived') === true) {
            $secret = $secret->derived($value . '-derived');
        }
        $refused = $secret->misdirected($input->maybe('host'), $input->any('secure') === true);
        $shown = (string) $secret . (string) $refused;
        foreach (array_filter([$secret, $secret->bound(), $secret->carried(), $refused]) as $held) {
            $shown .= implode('', Printing::printed($held));
        }

        return [
            'refused' => $refused === null
                ? null
                : ['kind' => $refused->kind(), 'secret' => $refused->secret, 'host' => $refused->host],
            'printed' => str_contains($shown, $value),
        ];
    }

    /**
     * The text of `pieces`, each plain or a secret.
     *
     * @param list<Input> $pieces
     */
    private static function textOf(array $pieces): SecretText
    {
        return new SecretText(array_map(
            static fn(Input $piece): string|Secret => $piece->has('plain')
                ? $piece->text('plain')
                : self::boundInTurn(new Secret($piece->text('value'), $piece->maybe('name')), $piece),
            $pieces,
        ));
    }

    /** `secret` bound in turn to each of the input's `bound`. */
    private static function boundInTurn(Secret $secret, Input $input): Secret
    {
        foreach ($input->objects('bound') as $binding) {
            $bound = Bound::of($binding->texts('hosts'));
            $secret = $secret->boundTo($binding->any('plain') === true ? $bound->overPlain() : $bound);
        }

        return $secret;
    }

    /**
     * The secret the text of the input's `pieces` is as a whole, or, with `derived`, the one of
     * that value made from it, and whether any printing of it shows its value.
     *
     * @return array<string, mixed>
     */
    private static function whole(Input $input): array
    {
        $text = self::textOf($input->objects('pieces'));
        $derived = $input->maybe('derived');
        $secret = $derived === null ? $text->whole() : $text->derived($derived);
        $bound = $secret->bound();

        return [
            'value' => $secret->expose(),
            'name' => $secret->name,
            'bound' => $bound === null ? null : ['hosts' => $bound->hosts, 'plain' => $bound->takesPlain],
            'printed' => str_contains(
                $secret . implode('', Printing::printed($secret)),
                $secret->expose(),
            ),
        ];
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
     * What a strict withholder makes of `line`, in the order the vectors write it.
     *
     * @return array<string, mixed>
     */
    private static function strictly(string $line): array
    {
        $strict = Withholder::standard()->strict();
        $worded = Withholder::marking('(set, not shown)')?->strict();
        self::assertNotNull($worded);

        return [
            'withheld' => $strict->withheld($line),
            'all' => $strict->withheldBy($line, static fn(string $name): bool => true),
            'credentials' => $strict->withoutCredentials($line),
            'path' => $strict->pathWithoutCredentials($line),
            'worded' => $worded->withheldText($line),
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
