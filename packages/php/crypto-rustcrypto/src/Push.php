<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto;

use Closure;
use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subscription;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use Throwable;

/**
 * Bodies sealed in RFC 8188's `aes128gcm` content coding, and Web Push's messages in it as RFC 8291
 * has them, with OpenSSL, byte for byte as the Rust implementation of the ports writes them.
 *
 * A body is a header (the salt, the record size as four bytes big-endian, the length of the key id
 * and the key id) and records of AES-128-GCM, each a part of the body and its delimiter, `0x02` in
 * the last and `0x01` in every other, split as few as hold it. The key and the nonce are derived
 * from the keying material under the salt by HKDF-SHA256, the record's number put into the nonce's
 * last bytes. A push message's keying material is derived from the secret a key pair made for it
 * agrees with the browser's key, under the browser's `auth` secret; its key id is that key pair's
 * public half and its record size {@see self::PUSH_RECORD_SIZE}.
 */
final class Push
{
    /** The record size a push message's header names. */
    public const int PUSH_RECORD_SIZE = 4096;

    /** The most bytes a push message and its padding may have together. */
    public const int MOST_PUSH_BYTES = 3993;

    /** The least record size the coding allows. */
    public const int FEWEST_RECORD_BYTES = 18;

    /** The bytes of a salt and of a tag. */
    private const int SALT = 16;

    private const int TAG = 16;

    /** How many times a scalar is drawn before the source is taken to give none. */
    private const int SCALAR_DRAWS = 4;

    /**
     * `plain` sealed as a push message for `to`, followed by `padding` zero bytes. The message
     * key's scalar is drawn first from `random`, 32 bytes read big-endian, drawn again where it is
     * zero or not below the curve's order, at most four times; then the 16 bytes of the salt.
     * `random` hands back as many bytes as it is asked for, or throws; it is the host's where none
     * is given.
     *
     * @param ?Closure(int): string $random
     *
     * @throws CryptoError as `too_long` past {@see self::MOST_PUSH_BYTES}, which is asked first;
     *                     `refused` for a browser key off the curve; `unsealable` where `random` gives no
     *                     bytes or four draws give no scalar
     */
    public static function sealedPush(
        Subscription $to,
        #[SensitiveParameter]
        string $plain,
        int $padding = 0,
        ?Closure $random = null,
    ): string {
        if ($padding < 0 || \strlen($plain) > self::MOST_PUSH_BYTES - $padding) {
            throw new CryptoError(Failure::TooLong);
        }
        $browser = Agreement::public($to->public->bytes) ?? throw new CryptoError(Failure::Refused);
        $unsealable = new CryptoError(Failure::Unsealable, $to->auth->name());
        $scalar = self::scalar($random) ?? throw $unsealable;
        $salt = self::drawn($random, self::SALT) ?? throw $unsealable;
        $private = Agreement::private($scalar) ?? throw $unsealable;
        $message = Agreement::half($private);
        $secret = Agreement::agree($private, $browser) ?? throw $unsealable;
        $keying = self::keying($to->auth, $secret, $to->public, $message);

        return self::coded($keying, $salt, self::PUSH_RECORD_SIZE, $message->bytes, $plain, $padding);
    }

    /**
     * What the push message `sealed` holds, for the browser whose private key is `key` and whose
     * `auth` secret is `auth`.
     *
     * @throws CryptoError as `unsealed` where it was sealed for another browser, changed since, or
     *                     is no coded body; `refused` where `key` is not a scalar of the curve
     */
    public static function openedPush(
        AgreementPrivateKey $key,
        AuthSecret $auth,
        #[SensitiveParameter]
        string $sealed,
    ): Secret {
        $refused = new CryptoError(Failure::Refused, $key->name());
        $private = Agreement::private($key->secret()->expose()) ?? throw $refused;
        $browser = Agreement::half($private);
        $header = self::header($sealed);
        $opened = null;
        if ($header !== null) {
            [$salt, $recordSize, $keyId, $body] = $header;
            try {
                $message = AgreementPublicKey::of($keyId);
                $public = Agreement::public($message->bytes);
                $secret = $public === null ? null : Agreement::agree($private, $public);
                $opened = $secret === null
                    ? null
                    : self::opened(self::keying($auth, $secret, $browser, $message), $salt, $recordSize, $body);
            } catch (KeyError) {
                $opened = null;
            }
        }

        return $opened === null ? throw new CryptoError(Failure::Unsealed, $key->name()) : Secret::of($opened);
    }

    /**
     * `plain` coded under the keying material `key` in records of `recordSize` bytes under the key
     * id `keyId`, with a salt of 16 bytes drawn from `random`.
     *
     * @param ?Closure(int): string $random
     *
     * @throws CryptoError as `uncodable` for a record size below 18 or past 2^32 - 1 or a key id past
     *                     255 bytes, which is asked before anything is drawn, and as `unsealable` where
     *                     no bytes are drawn
     */
    public static function sealedCoded(
        SharedKey $key,
        int $recordSize,
        #[SensitiveParameter]
        string $keyId,
        #[SensitiveParameter]
        string $plain,
        ?Closure $random = null,
    ): string {
        if ($recordSize < self::FEWEST_RECORD_BYTES || $recordSize > 0xFFFF_FFFF || \strlen($keyId) > 255) {
            throw new CryptoError(Failure::Uncodable);
        }
        $salt = self::drawn($random, self::SALT) ?? throw new CryptoError(Failure::Unsealable, $key->name());

        return self::coded($key->secret()->expose(), $salt, $recordSize, $keyId, $plain, 0);
    }

    /**
     * What the coded body `sealed` holds under the keying material `key`.
     *
     * @throws CryptoError as `unsealed` where it was coded under other keying material, changed
     *                     since, cut short, or is no coded body
     */
    public static function openedCoded(SharedKey $key, #[SensitiveParameter] string $sealed): Secret
    {
        $header = self::header($sealed);
        $opened = $header === null ? null : self::opened($key->secret()->expose(), $header[0], $header[1], $header[3]);

        return $opened === null ? throw new CryptoError(Failure::Unsealed, $key->name()) : Secret::of($opened);
    }

    /**
     * `count` bytes from `random`, the host's where it is null, or nothing where it gives none.
     *
     * @param ?Closure(int): string $random
     * @param positive-int $count
     */
    private static function drawn(?Closure $random, int $count): ?string
    {
        try {
            $bytes = $random === null ? random_bytes($count) : $random($count);
        } catch (Throwable) {
            return null;
        }

        return \is_string($bytes) && \strlen($bytes) === $count ? $bytes : null;
    }

    /**
     * A scalar drawn from `random`, drawn again where it is none of the curve's, at most four times.
     *
     * @param ?Closure(int): string $random
     */
    private static function scalar(?Closure $random): ?string
    {
        for ($draw = 0; $draw < self::SCALAR_DRAWS; ++$draw) {
            $scalar = self::drawn($random, 32);
            if ($scalar === null || Agreement::takes($scalar)) {
                return $scalar;
            }
        }

        return null;
    }

    /** The keying material of a push message between `browser` and `message` from their secret. */
    private static function keying(
        AuthSecret $auth,
        #[SensitiveParameter]
        string $secret,
        AgreementPublicKey $browser,
        AgreementPublicKey $message,
    ): string {
        $info = "WebPush: info\0{$browser->bytes}{$message->bytes}";

        return hash_hkdf('sha256', $secret, 32, $info, $auth->secret()->expose());
    }

    /** @return array{string, string} the content key and the first nonce under `keying` and `salt` */
    private static function keys(#[SensitiveParameter] string $keying, #[SensitiveParameter] string $salt): array
    {
        return [
            hash_hkdf('sha256', $keying, 16, "Content-Encoding: aes128gcm\0", $salt),
            hash_hkdf('sha256', $keying, 12, "Content-Encoding: nonce\0", $salt),
        ];
    }

    /** The nonce of record `number`: its number, big-endian, put by exclusive or into the last bytes. */
    private static function nonce(#[SensitiveParameter] string $first, int $number): string
    {
        return substr($first, 0, 4) . (substr($first, 4) ^ pack('J', $number));
    }

    /**
     * `plain` coded under `keying`, its last record followed by `padding` zero bytes.
     *
     * @param int<18, max> $recordSize
     */
    private static function coded(
        #[SensitiveParameter]
        string $keying,
        #[SensitiveParameter]
        string $salt,
        int $recordSize,
        #[SensitiveParameter]
        string $keyId,
        #[SensitiveParameter]
        string $plain,
        int $padding,
    ): string {
        [$key, $first] = self::keys($keying, $salt);
        $parts = $plain === '' ? [''] : str_split($plain, $recordSize - self::TAG - 1);
        $out = $salt . pack('N', $recordSize) . \chr(\strlen($keyId)) . $keyId;
        $last = \count($parts) - 1;
        foreach ($parts as $number => $part) {
            $record = $part . ($number === $last ? "\x02" . str_repeat("\0", $padding) : "\x01");
            $tag = '';
            $out .= openssl_encrypt($record, 'aes-128-gcm', $key, OPENSSL_RAW_DATA, self::nonce($first, $number), $tag)
                . $tag;
        }

        return $out;
    }

    /** @return ?array{string, int<18, max>, string, string} the salt, the record size, the key id and the records */
    private static function header(#[SensitiveParameter] string $sealed): ?array
    {
        if (\strlen($sealed) < self::SALT + 5) {
            return null;
        }
        $recordSize = unpack('N', $sealed, self::SALT)[1] ?? 0;
        $length = \ord($sealed[self::SALT + 4]);
        $keyId = substr($sealed, self::SALT + 5, $length);
        if (!\is_int($recordSize) || $recordSize < self::FEWEST_RECORD_BYTES || \strlen($keyId) !== $length) {
            return null;
        }

        return [substr($sealed, 0, self::SALT), $recordSize, $keyId, substr($sealed, self::SALT + 5 + $length)];
    }

    /**
     * What the records `body` hold under `keying`, or nothing where a tag or a delimiter does not hold.
     *
     * @param int<18, max> $recordSize
     */
    private static function opened(
        #[SensitiveParameter]
        string $keying,
        #[SensitiveParameter]
        string $salt,
        int $recordSize,
        #[SensitiveParameter]
        string $body,
    ): ?string {
        if ($body === '') {
            return null;
        }
        [$key, $first] = self::keys($keying, $salt);
        $records = str_split($body, $recordSize);
        $last = \count($records) - 1;
        $plain = '';
        foreach ($records as $number => $record) {
            if (\strlen($record) < self::TAG) {
                return null;
            }
            $text = openssl_decrypt(
                substr($record, 0, -self::TAG),
                'aes-128-gcm',
                $key,
                OPENSSL_RAW_DATA,
                self::nonce($first, $number),
                substr($record, -self::TAG),
            );
            $text = $text === false ? '' : rtrim($text, "\0");
            if ($text === '' || $text[-1] !== ($number === $last ? "\x02" : "\x01")) {
                return null;
            }
            $plain .= substr($text, 0, -1);
        }

        return $plain;
    }
}
