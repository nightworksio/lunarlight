<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Native\Redact\Alike;
use Lunarlight\Native\Redact\Gate;
use Lunarlight\Native\Redact\Redactor;
use Lunarlight\Native\Redact\Spelling;
use Lunarlight\Native\Webhook\Jwks;
use Lunarlight\Native\Webhook\Key;
use Lunarlight\Native\Webhook\OpenId;
use Lunarlight\Native\Webhook\Sent;
use Lunarlight\Native\Webhook\Verifier;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Throwable;

/**
 * Nothing the extension holds can be printed (AGENTS.md rule 3): by `var_dump`, `print_r`,
 * `var_export`, `serialize` or `json_encode`, nor by the trace of an exception thrown
 * while it is handed one. The credentials here are made up, and spelled in two halves so
 * that no scanner reads them as real ones.
 */
final class SecretsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): object}> */
    public static function holders(): array
    {
        return [
            'a key' => [static fn(): object => new Key(self::SECRET, 'first')],
            'a sent request' => [
                static fn(): object => new Sent('POST', 'https://user:' . self::SECRET . '@example.test/hook'),
            ],
            'a verifier' => [static fn(): object => new Verifier('stripe', self::SECRET)],
            'a verifier of keys' => [static fn(): object => new Verifier('stripe', new Key(self::SECRET))],
            'a pushed token' => [
                static fn(): object => new OpenId(
                    ['https://issuer.example.test'],
                    'audience',
                    self::SECRET . '@example.test',
                ),
            ],
            'a redactor' => [static fn(): object => new Redactor(known: ['token' => self::SECRET])],
            'a redactor of a list of values' => [
                static fn(): object => new Redactor(known: ['token' => [self::SECRET, 'other']]),
            ],
            'a gate' => [static fn(): object => new Gate([self::SECRET])],
            'its stream' => [static function (): object {
                $stream = (new Redactor(known: ['token' => self::SECRET]))->stream();
                $stream->push('half of ' . substr(self::SECRET, 0, 8));

                return $stream;
            }],
        ];
    }

    /** @param Closure(): object $made */
    #[DataProvider('holders')]
    public function testNoPrintingShowsWhatItHolds(Closure $made): void
    {
        $holder = $made();
        foreach (['var_dump', 'print_r', 'var_export', 'debug_zval_dump'] as $printer) {
            ob_start();
            $printer($holder);
            self::assertStringNotContainsString(substr(self::SECRET, 6), (string) ob_get_clean(), $printer);
        }
        self::assertStringNotContainsString(substr(self::SECRET, 6), (string) json_encode($holder), 'json_encode');
        self::assertStringNotContainsString(substr(self::SECRET, 6), print_r((array) $holder, true), '(array)');
        try {
            $serialised = serialize($holder);
        } catch (Throwable $refused) {
            $serialised = $refused->getMessage();
        }
        self::assertStringNotContainsString(substr(self::SECRET, 6), $serialised, 'serialize');
    }

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a vendor there is not' => [static fn(): mixed => new Verifier('nobody', self::SECRET)],
            'a key that is no key' => [static fn(): mixed => new Verifier('stripe', self::SECRET, [self::SECRET])],
            'a known value in a list that has no text' => [
                static fn(): mixed => new Redactor(
                    known: ['token' => [self::SECRET, (object) ['token' => self::SECRET]]],
                ),
            ],
            'a secret of a gate that is not UTF-8' => [static fn(): mixed => new Gate([self::SECRET, "\xFF"])],
            'a value that is no JSON' => [
                static fn(): mixed => (new Alike(true, [32], true))->difference(self::SECRET, "\xFF"),
            ],
            'a spelling there is not' => [static fn(): mixed => Spelling::of('nothing', self::SECRET)],
            'a known value that has no text' => [
                static fn(): mixed => new Redactor(known: [self::SECRET => (object) ['token' => self::SECRET]]),
            ],
            'a body without its headers' => [
                static fn(): mixed => (new Verifier('stripe', self::SECRET))->verify([], self::SECRET),
            ],
            'keys that are no JSON' => [static fn(): mixed => Jwks::read('{"keys": "' . self::SECRET . '"')],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        $previous = ini_set('zend.exception_ignore_args', '0');
        try {
            $refused();
            self::fail('it was not refused');
        } catch (Throwable $thrown) {
            for ($exception = $thrown; $exception !== null; $exception = $exception->getPrevious()) {
                self::assertStringNotContainsString(substr(self::SECRET, 6), $exception->getMessage());
                self::assertStringNotContainsString(substr(self::SECRET, 6), $exception->getTraceAsString());
                foreach ($exception->getTrace() as $frame) {
                    if (str_starts_with($frame['class'] ?? '', 'Lunarlight\\Native\\')) {
                        self::assertStringNotContainsString(
                            substr(self::SECRET, 6),
                            print_r($frame['args'] ?? [], true),
                        );
                    }
                }
                self::assertStringNotContainsString(substr(self::SECRET, 6), (string) $exception);
            }
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }
    }
}
