<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use DateTimeInterface;
use DateTimeZone;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\Token\Codes;
use Lunarlight\Token\Expect;
use Lunarlight\Token\Hash;
use Lunarlight\Token\KeptCode;
use Lunarlight\Token\Keys;
use Lunarlight\Token\Mint;
use Lunarlight\Token\Signing;
use Lunarlight\Token\Token;
use Lunarlight\Token\TokenError;
use Lunarlight\Token\Totp;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use Random\Randomizer;
use RuntimeException;

/**
 * The shared vectors of `vectors/token/`, answered by the extension. What each holds is in
 * `vectors/token/README.md`.
 */
final class TokenVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'token';

    /** The kind of the vector being answered: the first two directories of its case. */
    private string $kind = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $below = explode('/', Vector::kindOf(self::COMPONENT, $path) . '/' . basename(\dirname($path)));
        $this->kind = implode('/', array_unique($below));
        parent::testTheVectorIsAnswered($path);
    }

    /**
     * Every field of a case is read before anything is asked of the extension, so a refusal leaves
     * none of it unread; what is asked, is asked in the order the crate's own runner asks it.
     */
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match (true) {
                str_starts_with($this->kind, 'mint/') => self::minted($input),
                str_starts_with($this->kind, 'read/'), $this->kind === 'once' => self::read($input),
                $this->kind === 'hash/of' => self::hashed($input->text('token')),
                $this->kind === 'hash/read' => self::held($input),
                $this->kind === 'hash/hex' => self::heldByItsDigits($input),
                $this->kind === 'random' => self::random($input),
                $this->kind === 'code/mint' => self::code($input),
                $this->kind === 'code/holds' => self::holds($input),
                $this->kind === 'totp/code' => self::totpCode($input),
                $this->kind === 'totp/check' => self::totpCheck($input),
                $this->kind === 'totp/uri' => self::totpUri($input),
                $this->kind === 'totp/base32' => self::base32($input),
                default => throw new RuntimeException("{$this->kind} is no kind of case token answers"),
            }];
        } catch (TokenError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /**
     * A step as a case writes it. One that is no whole number is never handed to PHP's `int`, so
     * it is handed over as one below zero, which the extension refuses as the crate refuses a step
     * past its last.
     */
    private static function step(mixed $step): int
    {
        return \is_int($step) ? $step : -1;
    }

    /** @return array<string, string> */
    private static function minted(Input $input): array
    {
        $given = $input->object('signing');
        [$id, $jwk] = [$given->text('id'), $given->any('jwk')];
        $mint = new Mint(
            $input->text('purpose'),
            $input->number('lasts'),
            $input->maybe('subject'),
            $input->maybe('issuer'),
            $input->maybe('audience'),
        );
        [$random, $clock] = [self::drawn($input->text('nonce')), self::clock($input)];
        $minted = self::signing($id, $jwk)->mint($mint, $random, $clock);

        return [
            'token' => $minted->token()->expose(),
            'hash' => (string) $minted->hash,
            'issued' => self::written($minted->issued),
            'expires' => self::written($minted->expires),
        ];
    }

    /** @return array<string, mixed> */
    private static function read(Input $input): array
    {
        $entries = array_map(
            static fn(Input $entry): array => [$entry->text('id'), $entry->any('jwk')],
            $input->objects('keys'),
        );
        $expect = new Expect(
            $input->text('purpose'),
            $input->has('leeway') ? $input->number('leeway') : null,
            $input->maybe('issuer'),
            $input->maybe('audience'),
        );
        [$token, $clock] = [Secret::of($input->text('token')), self::clock($input)];
        $written = $input->has('written') ? $input->any('written') === true : null;
        $keys = new Keys();
        foreach ($entries as [$id, $jwk]) {
            self::assertIsString($id);
            $key = self::jwk($jwk)->verifying();
            $keys = $key instanceof SharedKey ? $keys->hmac($id, $key) : $keys->ed25519($id, $key);
        }
        $claims = $keys->read($token, $expect, $clock);
        $claims = $written === null ? $claims : $claims->once($written);

        return [
            'key_id' => $claims->keyId,
            'purpose' => $claims->purpose,
            'issued' => self::written($claims->issued),
            'expires' => self::written($claims->expires),
            'subject' => $claims->subject,
            'issuer' => $claims->issuer,
            'hash' => (string) $claims->hash,
            'until' => self::written($claims->spend->until),
        ];
    }

    private static function hashed(string $token): string
    {
        $hash = Hash::of(Secret::of($token));
        self::assertTrue(Hash::read((string) $hash)->equals($hash));

        return (string) $hash;
    }

    private static function held(Input $input): bool
    {
        [$written, $token] = [$input->text('written'), $input->text('token')];

        return Hash::read($written)->holds(Secret::of($token));
    }

    private static function heldByItsDigits(Input $input): bool
    {
        [$hex, $token] = [$input->text('hex'), $input->text('token')];

        return Hash::readHex($hex)->holds(Secret::of($token));
    }

    /** @return array<string, string> */
    private static function random(Input $input): array
    {
        $token = Token::random(self::drawn($input->text('drawn')));

        return ['token' => $token->expose(), 'hash' => (string) $token->hash];
    }

    /** @return array<string, string> */
    private static function code(Input $input): array
    {
        [$key, $digits] = self::keyed($input);
        [$purpose, $subject] = [$input->text('purpose'), $input->text('subject')];
        $random = self::drawn($input->text('drawn'));
        $codes = self::codes($key, $digits);
        $minted = $codes->mint($purpose, $subject, $random);
        $typed = Secret::of($minted->code()->expose());
        self::assertTrue($codes->kept($purpose, $subject, $typed)->equals($minted->kept));

        return ['code' => $minted->code()->expose(), 'kept' => (string) $minted->kept];
    }

    private static function holds(Input $input): bool
    {
        [$key, $digits] = self::keyed($input);
        [$purpose, $subject] = [$input->text('purpose'), $input->text('subject')];
        [$kept, $presented] = [$input->text('kept'), Secret::of($input->text('presented'))];
        $codes = self::codes($key, $digits);

        return $codes->holds(KeptCode::read($kept), $purpose, $subject, $presented);
    }

    /** @return array{SharedKey, ?int} the key of a case's codes, and the digits it names */
    private static function keyed(Input $input): array
    {
        $key = self::jwk($input->any('key'))->shared();
        self::assertNotNull($key);

        return [$key, $input->has('digits') ? $input->number('digits') : null];
    }

    private static function codes(SharedKey $key, ?int $digits): Codes
    {
        $codes = new Codes($key);

        return $digits === null ? $codes : $codes->digits($digits);
    }

    private static function totpCode(Input $input): string
    {
        [$secret, $digits] = self::secret($input);
        $step = self::step($input->any('step'));

        return self::totp($secret, $digits)->code($step)->expose();
    }

    private static function totpCheck(Input $input): ?int
    {
        [$secret, $digits] = self::secret($input);
        [$presented, $clock] = [Secret::of($input->text('presented')), self::clock($input)];
        $after = $input->has('after') ? self::step($input->any('after')) : null;

        return self::totp($secret, $digits)->check($presented, $after, $clock);
    }

    private static function totpUri(Input $input): string
    {
        [$secret, $digits] = self::secret($input);
        [$issuer, $account] = [$input->text('issuer'), $input->text('account')];

        return self::totp($secret, $digits)->uri($issuer, $account)->expose();
    }

    private static function base32(Input $input): string
    {
        $written = self::totp(...self::secret($input))->base32()->expose();
        self::assertSame($written, Totp::fromBase32($written)->base32()->expose());

        return $written;
    }

    /** @return array{string, ?int} the secret of a case in base32, and the digits it names */
    private static function secret(Input $input): array
    {
        return [$input->text('secret'), $input->has('digits') ? $input->number('digits') : null];
    }

    private static function totp(string $secret, ?int $digits): Totp
    {
        $totp = Totp::fromBase32($secret);

        return $digits === null ? $totp : $totp->digits($digits);
    }

    private static function signing(string $id, mixed $jwk): Signing
    {
        $key = self::jwk($jwk)->signing();
        if ($key instanceof SharedKey) {
            return Signing::hmac($id, $key);
        }
        self::assertInstanceOf(PrivateKey::class, $key);

        return Signing::ed25519($id, $key);
    }

    private static function jwk(mixed $jwk): Jwk
    {
        return Jwk::readSecret(new Secret(json_encode($jwk, JSON_THROW_ON_ERROR)));
    }

    /** The source that draws the bytes a vector names, and no more. */
    private static function drawn(string $hex): Randomizer
    {
        return new Randomizer(new Handed(Decoded::hex($hex)));
    }

    private static function clock(Input $input): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable($input->text('now')));
    }

    /** An instant as a vector writes it: to the second, in UTC. */
    private static function written(DateTimeInterface $at): string
    {
        $utc = DateTimeImmutable::createFromInterface($at)->setTimezone(new DateTimeZone('UTC'));

        return $utc->format('Y-m-d\TH:i:s\Z');
    }
}
