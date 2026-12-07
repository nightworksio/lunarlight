<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Native\Webhook\Key as NativeKey;
use Lunarlight\Native\Webhook\PrivateKey as NativePrivateKey;
use Lunarlight\Native\Webhook\Sent as NativeSent;
use Lunarlight\Native\Webhook\Signer as NativeSigner;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Internal\Algorithm;
use Lunarlight\Webhook\Internal\Carried;
use Lunarlight\Webhook\Internal\Delivery;
use SensitiveParameter;

/**
 * The sending side: a delivery signed under a vendor's scheme, as that vendor would sign it.
 *
 * It is the other side of {@see Verifier}: whatever this signs, that accepts with the same key, at
 * the same time. A tool that sends webhooks of its own signs them with one of the general schemes,
 * such as {@see Scheme::stamped()} or {@see Vendor::StandardWebhooks}, so its receivers verify them
 * with what they have; a test signs a delivery as a vendor would, to hold its receiver to it.
 *
 * ```php
 * $signer = new Signer(Scheme::stamped('X-Acme-Signature'), Secret::named('ACME_SIGNING_SECRET', $secret));
 * $headers = $signer->sign($body);
 * ```
 */
final readonly class Signer
{
    /** The PEM block a PKCS#8 private key is written in. */
    private const string BEGIN = '-----BEGIN PRIVATE KEY-----';

    private const string END = '-----END PRIVATE KEY-----';

    private Scheme $scheme;

    private Key|PrivateKey $key;

    /**
     * The part of the extension that signs, which a build may leave out while it carries the
     * verifier, as `LUNARLIGHT_WEBHOOK_SIGN_VERSION` names it.
     */
    private const string PART = 'webhook_sign';

    /**
     * The extension's own, where it signs at this package's version, under this scheme with this
     * key. An extension built without signing is passed over as one without the component is.
     */
    private ?NativeSigner $native;

    /**
     * @param Key|PrivateKey|Secret $key a secret both sides hold, as the receiver is handed it, a
     *                                   {@see Key} where the vendor names its keys, or a private key
     */
    public function __construct(Vendor|Scheme $vendor, Key|PrivateKey|Secret $key)
    {
        $this->scheme = $vendor instanceof Vendor ? $vendor->scheme() : $vendor;
        $this->key = $key instanceof Secret ? new Key($key) : $key;
        $this->native = Extension::answers(self::PART) ? $this->native() : null;
    }

    /**
     * The extension's signer of the same scheme and key. There is none for a scheme made of other
     * parts than the engine's, nor for a key that is not UTF-8: the engine's keys are text, and such
     * a key is signed with here.
     */
    private function native(): ?NativeSigner
    {
        $scheme = $this->scheme->native();
        $key = $this->key;
        $text = $key->expose() . $key->id;
        if ($scheme === null || !Utf8::is($text)) {
            return null;
        }

        return new NativeSigner(
            $scheme,
            $key instanceof PrivateKey ? new NativePrivateKey($key->expose(), $key->id) : new NativeKey($key->expose(), $key->id),
        );
    }

    /**
     * The headers that sign a delivery of `body`, each value by its name, in the order they are sent.
     * They can be handed to {@see Verifier::verify()} as they are.
     *
     * Where a vendor sends a signature in two headers, both are written: Forgejo writes Gitea's beside
     * its own. A Twilio key with an id is a shared key, which Twilio signs with HMAC-SHA256 and names
     * in a header of settings.
     *
     * @param string $body the body, byte for byte as it is sent
     * @param ?DateTimeInterface $at when it is signed, which is when it is sent: a receiver refuses one
     *                               signed too long before it arrives. This moment, where it is left out.
     * @param ?string $id the id a scheme that signs one signs, such as Standard Webhooks' `webhook-id`.
     *                    A receiver tells a delivery sent again by it, so it is the same each time.
     * @param ?Sent $sent the method and the address it is sent to, for a scheme that signs them
     *
     * @return array<string, string>
     *
     * @throws Unsigned where the scheme signs nothing, the key does not fit it, or the delivery lacks
     *                  what it signs
     */
    public function sign(
        #[SensitiveParameter]
        string $body,
        ?DateTimeInterface $at = null,
        #[SensitiveParameter]
        ?string $id = null,
        ?Sent $sent = null,
    ): array {
        if ($this->native !== null && ($sent === null || Utf8::is($sent->method . $sent->expose()))) {
            return $this->native->sign(
                $body,
                $at,
                $id,
                $sent === null ? null : new NativeSent($sent->method, $sent->expose()),
            );
        }
        $scheme = $this->scheme;
        if ($scheme->algorithm === Algorithm::Token) {
            throw new Unsigned(UnsignedReason::Presented);
        }
        $time = self::time($scheme, $at ?? new DateTimeImmutable());
        if ($sent === null && $scheme->signsAddress()) {
            throw new Unsigned(UnsignedReason::Unaddressed);
        }
        if ($scheme->id !== null && ($id === null || $id === '' || str_contains($id, '.'))) {
            throw new Unsigned(UnsignedReason::NoId);
        }
        $id = $scheme->id === null ? null : $id;
        $delivery = new Delivery($scheme, [], $body, $sent ?? new Sent('', ''));
        [$signature, $settings] = $this->signature($delivery, $time, $id);
        $written = match ($scheme->encoding) {
            Encoding::Hex => bin2hex($signature),
            Encoding::Base64 => base64_encode($signature),
            Encoding::Text => throw new Unsigned(UnsignedReason::Encoding),
        };
        $headers = $this->carrying($time, $written);
        if ($scheme->time?->header !== null) {
            $headers[$scheme->time->header] = $time;
        }
        if ($scheme->id !== null && $id !== null) {
            $headers[$scheme->id] = $id;
        }

        return $headers + ($settings ?? []);
    }

    /**
     * `at` as the scheme writes its time, or nothing where it signs none. The part of a second, or
     * of a millisecond, is dropped toward 1970, as the Rust crate drops it.
     *
     * @throws Unsigned before 1970
     */
    private static function time(Scheme $scheme, DateTimeInterface $at): string
    {
        if ($scheme->time === null) {
            return '';
        }
        $micro = $at->getTimestamp() * 1_000_000 + (int) $at->format('u');
        $count = intdiv($micro, intdiv(1_000_000, $scheme->time->perSecond));

        return $count < 0 ? throw new Unsigned(UnsignedReason::Time) : (string) $count;
    }

    /**
     * The signature, and the header of settings that names the key, where the scheme has one.
     *
     * @return array{string, ?array<string, string>}
     *
     * @throws Unsigned
     */
    private function signature(
        #[SensitiveParameter]
        Delivery $delivery,
        string $time,
        #[SensitiveParameter]
        ?string $id,
    ): array {
        $scheme = $this->scheme;
        $key = $this->key;
        $hmac = \in_array($scheme->algorithm, [Algorithm::HmacSha1, Algorithm::HmacSha256], true);
        if ($key instanceof PrivateKey) {
            if ($hmac) {
                throw new Unsigned(UnsignedReason::WrongKey);
            }
            $content = $delivery->covered($time, $id, $key->id) ?? throw new Unsigned(UnsignedReason::NoKeyId);
            $message = $scheme->algorithm === Algorithm::Ed25519 ? $content : hash('sha256', $content, true);

            return [self::ed25519($key, $message), null];
        }
        if (!$hmac) {
            throw new Unsigned(UnsignedReason::WrongKey);
        }
        $secret = $scheme->secretOf($key);
        if ($secret === '') {
            throw new Unsigned(UnsignedReason::UnusableKey);
        }
        // A key with an id is named in the header of settings, where the scheme has one, and signs
        // with the hash that names.
        $settings = $scheme->settings === null || $key->id === null
            ? null
            : [$scheme->settings => "key={$key->id},algorithm=HMAC_SHA256"];
        $hash = $settings === null && $scheme->algorithm === Algorithm::HmacSha1 ? 'sha1' : 'sha256';
        $content = $delivery->covered($time, $id, $key->id) ?? throw new Unsigned(UnsignedReason::NoKeyId);

        return [hash_hmac($hash, $content, $secret, true), $settings];
    }

    /**
     * The Ed25519 signature of `message` by the key `key` holds.
     *
     * @throws Unsigned where it holds none
     */
    private static function ed25519(PrivateKey $key, #[SensitiveParameter] string $message): string
    {
        $der = self::unarmoured($key->expose());
        $read = $der === null
            ? false
            : openssl_pkey_get_private(self::BEGIN . "\n" . chunk_split(base64_encode($der), 64, "\n") . self::END);
        $details = $read === false ? false : openssl_pkey_get_details($read);
        $ed25519 = $details === false ? null : ($details['ed25519'] ?? null);
        $seed = \is_array($ed25519) ? ($ed25519['priv_key'] ?? null) : null;
        if (!\is_string($seed) || \strlen($seed) !== SODIUM_CRYPTO_SIGN_SEEDBYTES) {
            throw new Unsigned(UnsignedReason::UnusableKey);
        }
        $pair = sodium_crypto_sign_seed_keypair($seed);
        $secret = sodium_crypto_sign_secretkey($pair);
        $signature = sodium_crypto_sign_detached($message, $secret);
        sodium_memzero($pair);
        sodium_memzero($secret);

        return $signature;
    }

    /**
     * The DER of the one `PRIVATE KEY` block that is the whole of `text`, with only whitespace around
     * it. Text before or after the block, or a second block, would let a file hold another key than
     * the one that is read; a block with headers, which is how an encrypted key is written, is refused
     * for its colon.
     */
    private static function unarmoured(#[SensitiveParameter] string $text): ?string
    {
        $text = trim($text, " \t\n\r\f\v");
        if (!str_starts_with($text, self::BEGIN) || !str_ends_with($text, self::END)) {
            return null;
        }
        $inner = substr($text, \strlen(self::BEGIN), -\strlen(self::END));
        if (str_contains($inner, '-----')) {
            return null;
        }
        $encoded = preg_replace('/[\t\n\f\r ]/', '', $inner) ?? '';
        $der = base64_decode($encoded, true);

        return $der === false || $der === '' || base64_encode($der) !== $encoded ? null : $der;
    }

    /**
     * The headers the scheme writes `signature`, made at `time`, in.
     *
     * @return array<string, string>
     *
     * @throws Unsigned
     */
    private function carrying(string $time, #[SensitiveParameter] string $signature): array
    {
        $scheme = $this->scheme;
        $written = $scheme->prefix . $signature;

        return match ($scheme->carried) {
            Carried::Whole, Carried::Several, Carried::Labelled => [$scheme->header => $written],
            Carried::Either => [$scheme->header => $written, $scheme->or => $written],
            Carried::Stamped => Delivery::namesASignature($scheme->prefix)
                ? [$scheme->header => "t={$time},{$scheme->prefix}={$signature}"]
                : throw new Unsigned(UnsignedReason::Label),
            Carried::Paired => [$scheme->header => "{$time};{$signature}"],
            Carried::Field => throw new Unsigned(UnsignedReason::Presented),
        };
    }
}
