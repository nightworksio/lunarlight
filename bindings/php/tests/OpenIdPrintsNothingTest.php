<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\OpenId\Refused;
use Lunarlight\OpenId\Rules;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;

/**
 * Nothing a class of `Lunarlight\OpenId\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made holding a credential wherever it can hold one, printed
 * every way PHP prints an object and refused by `serialize`. What a token is held to shows the redaction of what it holds; a token shows its
 * issuer and nothing of whom it is about; a refusal of a token says nothing the token says. The
 * credentials here are made up, and spelled in two halves so that no scanner reads them as real
 * ones.
 */
final class OpenIdPrintsNothingTest extends TestCase
{
    private const string SECRET = 'nonce_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without its prefix. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of openid the extension registers objects of, as each other component's `made()`
     * lists its own.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        $token = self::idToken();

        return [
            // A token that is no token, refused before anything it says is read.
            Refused::class => [
                static function (): object {
                    try {
                        self::rules(['https://issuer.example.test'], ['audience'])
                            ->check(self::SECRET, '{"keys":[]}');
                    } catch (Throwable $refused) {
                        return $refused;
                    }
                    self::fail('a token that is no token was taken');
                },
                self::SHOWN,
            ],
            Rules::class => [
                static fn(): object => new Rules(
                    ['https://issuer.example.test'],
                    ['audience'],
                    null,
                    self::SECRET,
                    ['RS256'],
                    [],
                    ['sub' => self::SECRET],
                )->withAccessToken(self::SECRET)->withCode(self::SECRET)->withRequiredHashes(),
                self::SHOWN,
            ],
            'Lunarlight\\OpenId\\Screened' => [
                static fn(): object => $token['rules']->screen($token['token'], $token['clock']),
                $token['subject'],
            ],
            'Lunarlight\\OpenId\\IdToken' => [
                static fn(): object => $token['rules']->check($token['token'], $token['jwks'], $token['clock']),
                $token['subject'],
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /**
     * A token of the openid vectors' that the rules accept, with its keys, its time and who it is
     * about, which only a method of what is made of it says.
     *
     * @return array{rules: Rules, token: string, jwks: string, clock: Stopped, subject: string}
     */
    public static function idToken(): array
    {
        $input = Vector::read(Files::repository('vectors/openid/check/accepted.json'))->input;

        return [
            'rules' => self::rules($input->texts('issuers'), $input->texts('audiences')),
            'token' => $input->text('token'),
            'jwks' => Vector::json($input->any('jwks')),
            'clock' => Stopped::at($input->text('now')),
            'subject' => 'repo:org/plugin:ref:refs/heads/main',
        ];
    }

    /**
     * The rules of a token of `issuers` for `audiences`, signed by RSA, which ask nothing else.
     *
     * @param list<string> $issuers
     * @param list<string> $audiences
     */
    public static function rules(array $issuers, array $audiences): Rules
    {
        return new Rules($issuers, $audiences, null, null, ['RS256'], [], []);
    }
}
