<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use Closure;
use Lunarlight\Clock\Clock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Claims;
use Lunarlight\Crypto\Coding;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Subscription as Keys;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidError;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Crypto\VapidReason;
use Lunarlight\CryptoRustCrypto\Ecdsa;
use Lunarlight\CryptoRustCrypto\Push;
use Lunarlight\Http\Request;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * The application server: its VAPID key and contact, with what signs, seals and tells the time,
 * which writes the whole request a push service takes for a message to a subscription.
 *
 * A push is one `POST` to the endpoint, and every part of it has to be right for the push service
 * to take it and the browser to read it, so it is written here whole, and nothing is sent: the
 * caller sends it through whatever client it has, and reads the answer with {@see Answer::read()}.
 * The token is signed with ECDSA through OpenSSL and the payload sealed under a key pair made for
 * each message, unless the caller hands in its own, so no two requests are the same.
 */
final readonly class Sender
{
    /** The most bytes of a push service's answer a request reads: it answers with headers and little else. */
    public const int MOST_ANSWER_BYTES = 16 * 1024;

    /** @var Closure(Algorithm, SharedKey|PrivateKey, string): string */
    private Closure $sign;

    /** @var Closure(Keys, string, int): string */
    private Closure $seal;

    /**
     * The sender with `key` and `contact`, whose tokens are counted from the time `clock` gives and
     * last `lifetime` seconds.
     *
     * `sign` makes the signature of a message, as an implementation of the ports makes it, ECDSA
     * through OpenSSL where none is given; `seal` seals the payload and its padding for a browser,
     * as RFC 8291 has it, `Push::sealedPush` where none is given.
     *
     * @param ?Closure(Algorithm, SharedKey|PrivateKey, string): string $sign
     * @param ?Closure(Keys, string, int): string $seal
     */
    public function __construct(
        private Clock $clock,
        private VapidKey $key,
        private Subject $contact,
        private int $lifetime = Vapid::LIFETIME,
        ?Closure $sign = null,
        ?Closure $seal = null,
    ) {
        $this->sign = $sign ?? self::signed(...);
        $this->seal = $seal ?? static fn(
            Keys $to,
            #[SensitiveParameter]
            string $plain,
            int $padding,
        ): string => Push::sealedPush($to, $plain, $padding);
    }

    /** The same sender, its tokens lasting `seconds`. */
    public function lasting(int $seconds): self
    {
        return new self($this->clock, $this->key, $this->contact, $seconds, $this->sign, $this->seal);
    }

    /** The key it signs with, whose public half a browser subscribes with. */
    public function key(): VapidKey
    {
        return $this->key;
    }

    /**
     * The request that pushes `message` to `to`: a `POST` to its endpoint with the `TTL`, the
     * `Urgency`, the `Topic` where there is one, and with a payload the body sealed in `aes128gcm`
     * with its `Content-Encoding`, and the VAPID `Authorization`. It reads at most
     * {@see Sender::MOST_ANSWER_BYTES} of the answer. What the caller asked is checked before
     * anything is sealed or signed.
     *
     * @throws WebPushError as `ttl`, `too_long`, `endpoint` where the endpoint's origin is longer
     *                      than a token names, `lifetime`, `sealing` and `signing`, in that order
     */
    public function request(Subscription $to, Message $message): Request
    {
        if ($message->ttl < 0 || $message->ttl > Message::MOST_TTL) {
            throw new WebPushError(Kind::Ttl);
        }
        $payload = $message->payload();
        if ($payload !== null
            && ($message->padding < 0 || \strlen($payload) > Coding::MOST_PUSH_BYTES - $message->padding)) {
            throw new WebPushError(Kind::TooLong);
        }
        try {
            $claims = Claims::of($to->endpoint->origin(), $this->contact, $this->clock->now(), $this->lifetime);
        } catch (VapidError $error) {
            throw new WebPushError($error->reason === VapidReason::Lifetime ? Kind::Lifetime : Kind::Endpoint);
        }
        try {
            $body = $payload === null ? null : ($this->seal)($to->keys, $payload, $message->padding);
        } catch (CryptoError $error) {
            throw new WebPushError(Kind::Sealing, crypto: $error);
        }
        try {
            $token = Vapid::token($this->sign, $this->key, $claims);
        } catch (CryptoError $error) {
            throw new WebPushError(Kind::Signing, crypto: $error);
        }
        $headers = [
            ['TTL', SecretText::of((string) $message->ttl)],
            ['Urgency', SecretText::of($message->urgency->name())],
        ];
        if ($message->topic !== null) {
            $headers[] = ['Topic', SecretText::of($message->topic->text)];
        }
        if ($body !== null) {
            $headers[] = ['Content-Encoding', SecretText::of('aes128gcm')];
            $headers[] = ['Content-Type', SecretText::of('application/octet-stream')];
        }
        $headers[] = ['Authorization', SecretText::of(Vapid::authorization($token, $this->key))];

        return new Request('POST', $to->endpoint->url(), $headers, $body, self::MOST_ANSWER_BYTES);
    }

    /**
     * What a dump shows: the key by its public half, the contact and the lifetime, and never the
     * private half.
     *
     * @return array{key: VapidKey, contact: string, lifetime: int}
     */
    public function __debugInfo(): array
    {
        return ['key' => $this->key, 'contact' => $this->contact->text, 'lifetime' => $this->lifetime];
    }

    /**
     * The ECDSA signature of `message` by `key`, as {@see Ecdsa::signed()} makes it.
     *
     * @throws CryptoError as `refused` where the key is not an EC key of the algorithm's curve
     */
    private static function signed(
        Algorithm $algorithm,
        SharedKey|PrivateKey $key,
        #[SensitiveParameter]
        string $message,
    ): string {
        $signature = $key instanceof PrivateKey ? Ecdsa::signed($algorithm, $key, $message) : null;

        return $signature ?? throw new CryptoError(Failure::Refused, $key->name());
    }
}
