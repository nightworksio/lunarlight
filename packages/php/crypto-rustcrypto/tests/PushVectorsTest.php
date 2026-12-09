<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto\Tests;

use Closure;
use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subscription;
use Lunarlight\CryptoRustCrypto\Agreement;
use Lunarlight\CryptoRustCrypto\Push;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Each vector of `vectors/crypto/agree/`, `agreement-public/`, `push-seal/`, `push-open/`,
 * `coded-seal/` and `coded-open/`, answered as the Rust crate's `tests/vectors.rs` describes them,
 * as the Rust adapter answers them for the crate.
 */
final class PushVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'crypto';

    /** The directories this package answers. */
    private const array OURS = ['agree', 'agreement-public', 'push-seal', 'push-open', 'coded-seal', 'coded-open'];

    /** The vector that is answered, whose place says what is asked of its input. */
    private string $case = '';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            Vector::paths(self::COMPONENT),
            static fn(string $case): bool => \in_array(explode('/', $case)[0], self::OURS, true),
            ARRAY_FILTER_USE_KEY,
        );
    }

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $below = '/vectors/' . self::COMPONENT . '/';
        $this->case = explode('/', substr($path, (int) strpos($path, $below) + \strlen($below)))[0];
        parent::testTheVectorIsAnswered($path);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        // Every field is read before any is made into a key, so a key refused first leaves none unread.
        $read = [];
        foreach (self::FIELDS[$this->case] as $name) {
            $read[$name] = match ($name) {
                'padding', 'record_size' => $input->number($name),
                'drawn' => (string) hex2bin($input->text($name)),
                default => (string) base64_decode($input->text($name), true),
            };
        }
        try {
            return ['ok' => base64_encode(self::answered($this->case, $read))];
        } catch (KeyError|CryptoError $error) {
            return ['error' => $error->kind];
        }
    }

    /** What each kind of case reads of its input. */
    private const array FIELDS = [
        'agree' => ['private', 'public'],
        'agreement-public' => ['private'],
        'push-seal' => ['public', 'auth', 'plain', 'padding', 'drawn'],
        'push-open' => ['private', 'auth', 'sealed'],
        'coded-seal' => ['under', 'record_size', 'key_id', 'plain', 'drawn'],
        'coded-open' => ['under', 'sealed'],
    ];

    /** @param array<string, string|int> $read */
    private static function answered(string $case, array $read): string
    {
        $text = static fn(string $name): string => (string) $read[$name];
        $number = static fn(string $name): int => (int) $read[$name];
        $private = static fn(): AgreementPrivateKey => AgreementPrivateKey::of(Secret::of($text('private')));
        $auth = static fn(): AuthSecret => AuthSecret::of(Secret::of($text('auth')));
        $shared = static fn(): SharedKey => SharedKey::of(Secret::of($text('under')));

        return match ($case) {
            'agree' => Agreement::agreed($private(), AgreementPublicKey::of($text('public')))->expose(),
            'agreement-public' => Agreement::agreementPublic($private())->bytes,
            'push-seal' => Push::sealedPush(
                new Subscription(AgreementPublicKey::of($text('public')), $auth()),
                $text('plain'),
                $number('padding'),
                self::drawing($text('drawn')),
            ),
            'push-open' => Push::openedPush($private(), $auth(), $text('sealed'))->expose(),
            'coded-seal' => Push::sealedCoded(
                $shared(),
                $number('record_size'),
                $text('key_id'),
                $text('plain'),
                self::drawing($text('drawn')),
            ),
            default => Push::openedCoded($shared(), $text('sealed'))->expose(),
        };
    }

    /** @return Closure(int): string what hands out the bytes `drawn`, in order, and no more */
    private static function drawing(string $drawn): Closure
    {
        return static function (int $count) use (&$drawn): string {
            if (\strlen($drawn) < $count) {
                throw new RuntimeException('no more bytes were drawn');
            }
            $bytes = substr($drawn, 0, $count);
            $drawn = substr($drawn, $count);

            return $bytes;
        };
    }
}
