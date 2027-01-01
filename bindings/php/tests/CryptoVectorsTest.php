<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\BoxPrivateKey;
use Lunarlight\Crypto\BoxPublicKey;
use Lunarlight\Crypto\Bucket;
use Lunarlight\Crypto\BundleError;
use Lunarlight\Crypto\ChainError;
use Lunarlight\Crypto\Cipher;
use Lunarlight\Crypto\Coded;
use Lunarlight\Crypto\Coding;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Digest;
use Lunarlight\Crypto\DrawError;
use Lunarlight\Crypto\Framing;
use Lunarlight\Crypto\Hash;
use Lunarlight\Crypto\JwsError;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\MadeError;
use Lunarlight\Crypto\Parts;
use Lunarlight\Crypto\PasswordError;
use Lunarlight\Crypto\PemError;
use Lunarlight\Crypto\Sealing;
use Lunarlight\Crypto\SealingKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subscription;
use Lunarlight\Crypto\UnbundleError;
use Lunarlight\Crypto\VapidError;
use Lunarlight\Crypto\X509Error;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\DerAnswers;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\JoseAnswers;
use Lunarlight\Tests\Support\KeyAnswers;
use Lunarlight\Tests\Support\PasswordAnswers;
use Lunarlight\Tests\Support\Pkcs12Answers;
use Lunarlight\Tests\Support\VapidAnswers;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\Tests\Support\X509Answers;
use Random\Randomizer;
use RuntimeException;

/**
 * Every vector under `vectors/crypto/` the extension carries, answered by its classes as the crate's
 * own runner answers it. A case's kind is the directories its path begins with; the shapes are
 * written at the head of `crates/lunarlight-crypto/tests/vectors.rs`. Bytes are base64 unless a
 * vector says hex, and a refusal is its kind's name. What a case says is drawn is handed by a
 * randomizer over those bytes alone, which has none once they run out.
 */
final class CryptoVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'crypto';

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();
        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'hash/') => self::hashed($input),
                str_starts_with($case, 'hmac/') => self::hmac($input),
                str_starts_with($case, 'hmac-holds/') => self::hmacHolds($input),
                str_starts_with($case, 'digest/') => self::written(self::digest($input)),
                str_starts_with($case, 'parts/') => self::written(self::parts($input)),
                str_starts_with($case, 'bucket/') => Bucket::of(
                    $input->text('experiment'),
                    $input->text('subject'),
                    $input->number('count'),
                ),
                str_starts_with($case, 'rollout/') => Bucket::rollout(
                    $input->text('name'),
                    $input->text('subject'),
                    $input->number('percent'),
                ),
                str_starts_with($case, 'seal/') => base64_encode(self::sealed($input)),
                str_starts_with($case, 'open/') => self::opened($input),
                str_starts_with($case, 'open-earlier/') => self::openedEarlier($input),
                str_starts_with($case, 'seal-under/') => base64_encode(self::sealedUnder($input)),
                str_starts_with($case, 'open-under/') => self::openedUnder($input),
                str_starts_with($case, 'box-seal/') => base64_encode(self::boxed($input)),
                str_starts_with($case, 'box-open/') => self::boxOpened($input),
                str_starts_with($case, 'box-public/') => base64_encode(
                    new BoxPrivateKey(Decoded::base64($input->text('private')))->public()->bytes(),
                ),
                str_starts_with($case, 'agree/') => self::agreed($input),
                str_starts_with($case, 'agreement-public/') => base64_encode(
                    new AgreementPrivateKey(Decoded::base64($input->text('private')))->public()->bytes(),
                ),
                str_starts_with($case, 'push-seal/') => base64_encode(self::pushed($input)),
                str_starts_with($case, 'push-open/') => self::pushOpened($input),
                str_starts_with($case, 'coded-seal/') => base64_encode(self::coded($input)),
                str_starts_with($case, 'coded-open/') => self::codedOpened($input),
                str_starts_with($case, 'coded-read/') => self::header($input),
                self::of($case, KeyAnswers::KINDS) => KeyAnswers::answer($case, $input),
                self::of($case, DerAnswers::KINDS) => DerAnswers::answer($case, $input),
                self::of($case, JoseAnswers::KINDS) => JoseAnswers::answer($case, $input),
                self::of($case, X509Answers::KINDS) => X509Answers::answer($case, $input),
                self::of($case, VapidAnswers::KINDS) => VapidAnswers::answer($case, $input),
                self::of($case, PasswordAnswers::KINDS) => PasswordAnswers::answer($case, $input),
                self::of($case, Pkcs12Answers::KINDS) => Pkcs12Answers::answer($case, $input),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (
            KeyError|CryptoError|DrawError|PemError|JwsError|X509Error
            |ChainError|MadeError|VapidError|PasswordError|BundleError|UnbundleError $refused
        ) {
            return ['error' => $refused->kind()];
        }
    }

    /**
     * Whether `case` is of one of `kinds`, by how its name starts.
     *
     * @param list<string> $kinds
     */
    private static function of(string $case, array $kinds): bool
    {
        return array_any($kinds, static fn(string $kind): bool => str_starts_with($case, $kind));
    }

    /** The value of `seal/`, sealed with the salt and the nonce it says are drawn. */
    private static function sealed(Input $input): string
    {
        [$key, $sealing] = self::sealing($input);
        $plain = Decoded::base64($input->text('plain'));
        $drawn = self::drawn($input->text('drawn'));

        return $key->seal($sealing, $plain, $drawn);
    }

    /** What the value of `open/` holds, in base64. */
    private static function opened(Input $input): string
    {
        [$key, $sealing] = self::sealing($input);

        return self::base64($key->open($sealing, Decoded::base64($input->text('sealed'))));
    }

    /** What the value of `open-earlier/` holds, in base64. */
    private static function openedEarlier(Input $input): string
    {
        [$key, $sealing] = self::sealing($input);

        return self::base64($key->openEarlier($sealing, Decoded::base64($input->text('sealed'))));
    }

    /** The value of `seal-under/`, sealed with the salt and the nonce it says are drawn. */
    private static function sealedUnder(Input $input): string
    {
        $key = Decoded::base64($input->text('key'));
        $bound = Decoded::base64($input->text('bound'));
        $plain = Decoded::base64($input->text('plain'));
        $drawn = self::drawn($input->text('drawn'));

        return new SealingKey($key)->seal($bound, $plain, $drawn);
    }

    /** What the value of `open-under/` holds, in base64. */
    private static function openedUnder(Input $input): string
    {
        $key = Decoded::base64($input->text('key'));
        $bound = Decoded::base64($input->text('bound'));
        $sealed = Decoded::base64($input->text('sealed'));

        return self::base64(new SealingKey($key)->open($bound, $sealed));
    }

    /**
     * The key and the sealing of `seal/` and `open/`, by the cipher a case names, or none.
     *
     * @return array{SharedKey, Sealing}
     */
    private static function sealing(Input $input): array
    {
        $cipher = $input->maybe('cipher');
        $sealing = new Sealing(
            $input->text('purpose'),
            Decoded::base64($input->text('bound')),
            $cipher === null ? null : Cipher::from($cipher),
        );

        return [new SharedKey(Decoded::base64($input->text('under'))), $sealing];
    }

    /** The box of `box-seal/`, its key pair's private half the bytes it says are drawn. */
    private static function boxed(Input $input): string
    {
        $to = Decoded::base64($input->text('to'));
        $plain = Decoded::base64($input->text('plain'));
        $drawn = self::drawn($input->text('drawn'));

        return new BoxPublicKey($to)->seal($plain, $drawn);
    }

    /** What the box of `box-open/` holds, in base64. */
    private static function boxOpened(Input $input): string
    {
        $private = Decoded::base64($input->text('private'));
        $sealed = Decoded::base64($input->text('sealed'));

        return self::base64(new BoxPrivateKey($private)->open($sealed));
    }

    /** The secret of `agree/`, in base64, the private key read before the point. */
    private static function agreed(Input $input): string
    {
        $private = Decoded::base64($input->text('private'));
        $public = Decoded::base64($input->text('public'));

        return self::base64(new AgreementPrivateKey($private)->agree(new AgreementPublicKey($public)));
    }

    /** The message of `push-seal/`, the browser's key read before its secret. */
    private static function pushed(Input $input): string
    {
        $public = Decoded::base64($input->text('public'));
        $auth = Decoded::base64($input->text('auth'));
        $plain = Decoded::base64($input->text('plain'));
        $padding = $input->number('padding');
        $drawn = self::drawn($input->text('drawn'));
        $subscription = new Subscription(new AgreementPublicKey($public), new AuthSecret($auth));

        return $subscription->seal($plain, $padding, $drawn);
    }

    /** What the message of `push-open/` holds, in base64, the private key read before the secret. */
    private static function pushOpened(Input $input): string
    {
        $private = Decoded::base64($input->text('private'));
        $auth = Decoded::base64($input->text('auth'));
        $sealed = Decoded::base64($input->text('sealed'));
        $key = new AgreementPrivateKey($private);

        return self::base64($key->openPush(new AuthSecret($auth), $sealed));
    }

    /** The body of `coded-seal/`, coded under the salt it says is drawn. */
    private static function coded(Input $input): string
    {
        $key = new SharedKey(Decoded::base64($input->text('under')));
        $coding = new Coding($input->number('record_size'), Decoded::base64($input->text('key_id')));
        $plain = Decoded::base64($input->text('plain'));

        return $key->sealCoded($coding, $plain, self::drawn($input->text('drawn')));
    }

    /** What the body of `coded-open/` holds, in base64. */
    private static function codedOpened(Input $input): string
    {
        $under = Decoded::base64($input->text('under'));
        $sealed = Decoded::base64($input->text('sealed'));

        return self::base64(new SharedKey($under)->openCoded($sealed));
    }

    /**
     * The header of `coded-read/`, or null where it is none.
     *
     * @return array{salt: string, record_size: int, key_id: string, records: string}|null
     */
    private static function header(Input $input): ?array
    {
        $read = Coded::read(Decoded::base64($input->text('sealed')));

        return $read === null ? null : [
            'salt' => base64_encode($read->salt),
            'record_size' => $read->coding->recordSize,
            'key_id' => base64_encode($read->coding->keyId),
            'records' => base64_encode($read->records),
        ];
    }

    /** A randomizer that hands the bytes `hex` writes, and none after. */
    private static function drawn(string $hex): Randomizer
    {
        return new Randomizer(new Handed(Decoded::hex($hex)));
    }

    /** What `secret` holds, in base64. */
    private static function base64(Secret $secret): string
    {
        return base64_encode($secret->expose());
    }


    /** The digest of `hash/`, by the hash it names in its case alone, or null where none has the name. */
    private static function hashed(Input $input): ?string
    {
        $hash = Hash::tryFrom($input->text('hash'));
        $message = self::message($input);

        return $hash === null ? null : bin2hex($hash->digest($message));
    }

    /** The HMAC of `hmac/`, cut to `length` bytes where the vector says so. */
    private static function hmac(Input $input): string
    {
        [$hash, $key, $message] = self::keyed($input);
        $tag = $key->hmac($hash, $message);
        if (\strlen($tag) !== $hash->length()) {
            throw new RuntimeException("an HMAC over {$hash->value} is {$hash->length()} bytes");
        }
        $length = $input->any('length');

        return bin2hex(\is_int($length) ? substr($tag, 0, $length) : $tag);
    }

    /** Whether the tag of `hmac-holds/` is the HMAC. */
    private static function hmacHolds(Input $input): bool
    {
        $tag = Decoded::hex($input->text('tag'));
        [$hash, $key, $message] = self::keyed($input);

        return $key->hmacHolds($hash, $message, $tag);
    }

    /**
     * The hash, the key and the message of `hmac/` and `hmac-holds/`.
     *
     * @return array{Hash, SharedKey, string}
     */
    private static function keyed(Input $input): array
    {
        $hash = Hash::from($input->text('hash'));
        $message = self::message($input);

        return [$hash, new SharedKey(Decoded::hex($input->text('key'))), $message];
    }

    /** The digest of `digest/`, of bytes in hex or of a text's bytes. */
    private static function digest(Input $input): Digest
    {
        return Digest::of(self::message($input));
    }

    /** The digest of `parts/`, under its tag or none. */
    private static function parts(Input $input): Digest
    {
        $framing = Framing::from($input->text('framing'));
        $tag = $input->maybe('tag');
        $parts = $tag === null ? Parts::untagged($framing) : new Parts($framing, $tag);
        foreach ($input->texts('parts') as $part) {
            $parts->part($part);
        }

        return $parts->digest();
    }

    /**
     * A digest as `parts/` and `digest/` write one, whole and half.
     *
     * @return array{hex: string, half: string}
     */
    private static function written(Digest $digest): array
    {
        return ['hex' => $digest->hex(), 'half' => $digest->halfHex()];
    }

    /** The bytes a vector hands over: `hex`, or the bytes of `text`. */
    private static function message(Input $input): string
    {
        return $input->has('hex') ? Decoded::hex($input->text('hex')) : $input->text('text');
    }
}
