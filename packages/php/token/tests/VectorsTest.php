<?php

declare(strict_types=1);

namespace Lunarlight\Token\Tests;

use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Token\Expect;
use Lunarlight\Token\Hash;
use Lunarlight\Token\Keys;
use Lunarlight\Token\Mint;
use Lunarlight\Token\Signing;
use Lunarlight\Token\Token;
use Lunarlight\Token\TokenError;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use RuntimeException;

/**
 * Each vector of `vectors/token/`, answered as its README describes them: the first directory of
 * its case says what is asked.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'token';

    #[Override]
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind()) {
                'mint' => self::mint($input),
                'read', 'once' => self::read($input),
                'hash' => self::hash($input),
                'random' => self::random($input),
                default => throw new RuntimeException("no kind of case {$this->kind()}"),
            }];
        } catch (TokenError $error) {
            return ['error' => $error->kind()];
        }
    }

    /** @return array<string, string> */
    private static function mint(Input $input): array
    {
        // Every field is read before anything is asked, as a refusal leaves the rest unasked.
        $signing = $input->object('signing');
        [$id, $key] = [$signing->text('id'), self::jwk($signing)];
        $mint = new Mint($input->text('purpose'), $input->number('lasts'), $input->maybe('subject'));
        $clock = self::clock($input);
        $random = Bytes::of(self::unhex($input->text('nonce')));
        $minted = self::signing($id, $key)->mint($clock, $mint, $random);

        return [
            'token' => $minted->token->expose(),
            'hash' => (string) $minted->hash,
            'issued' => self::written($minted->issued),
            'expires' => self::written($minted->expires),
        ];
    }

    /** @return array<string, ?string> */
    private static function read(Input $input): array
    {
        // Every field is read before anything is asked, as a refusal leaves the rest unasked.
        $entries = array_map(
            static fn(Input $entry): array => [$entry->text('id'), self::jwk($entry)],
            $input->objects('keys'),
        );
        $expect = new Expect($input->text('purpose'));
        if ($input->has('leeway')) {
            $expect = $expect->leeway($input->number('leeway'));
        }
        $clock = self::clock($input);
        $token = $input->text('token');
        $written = $input->has('written') ? $input->any('written') === true : null;
        $keys = Keys::none();
        foreach ($entries as [$id, $key]) {
            $shared = $key->shared();
            $public = $key->public();
            $keys = match (true) {
                $shared !== null => $keys->hmac($id, $shared),
                $public !== null => $keys->ed25519($id, $public),
                default => throw new RuntimeException("{$id} is no key that reads"),
            };
        }
        $claims = $keys->read($clock, $token, $expect);
        if ($written !== null) {
            $claims = $claims->once($written);
        }

        return [
            'key_id' => $claims->keyId,
            'purpose' => $claims->purpose,
            'issued' => self::written($claims->issued),
            'expires' => self::written($claims->expires),
            'subject' => $claims->subject,
            'hash' => (string) $claims->hash(),
            'until' => self::written($claims->spend->until),
        ];
    }

    private static function hash(Input $input): string|bool
    {
        $token = $input->text('token');
        $written = $input->maybe('written');
        if ($written === null) {
            $hash = Hash::of($token);
            self::assertTrue(Hash::read((string) $hash)->equals($hash));

            return (string) $hash;
        }

        return Hash::read($written)->holds($token);
    }

    /** @return array<string, string> */
    private static function random(Input $input): array
    {
        $token = Token::random(Bytes::of(self::unhex($input->text('drawn'))));

        return ['token' => $token->expose(), 'hash' => (string) $token->hash()];
    }

    /** The key `key`, by `id`, that signs. */
    private static function signing(string $id, Jwk $key): Signing
    {
        $shared = $key->shared();
        $private = $key->private();

        return match (true) {
            $shared !== null => Signing::hmac($id, $shared),
            $private !== null => Signing::ed25519($id, $private),
            default => throw new RuntimeException("{$id} is no key that signs"),
        };
    }

    private static function jwk(Input $entry): Jwk
    {
        return Jwk::read(json_encode($entry->any('jwk'), JSON_THROW_ON_ERROR));
    }

    private static function clock(Input $input): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable($input->text('now')));
    }

    private static function unhex(string $hex): string
    {
        return (string) hex2bin($hex);
    }

    /** An instant as a vector writes it: to the second, in UTC. */
    private static function written(DateTimeImmutable $at): string
    {
        return $at->format('Y-m-d\TH:i:s\Z');
    }
}
