<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Utf8;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Http\Headers;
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
    private Scheme $scheme;

    private Key|PrivateKey $key;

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
        // The part of the extension that signs, which a build may leave out while it carries
        // the verifier, as `LUNARLIGHT_WEBHOOK_SIGN_VERSION` names it.
        $this->native = Extension::answers('webhook_sign') ? $this->native() : null;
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
            $key instanceof PrivateKey
                ? new NativePrivateKey($key->expose(), $key->id)
                : new NativeKey($key->expose(), $key->id),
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
     * @throws Unsigned where the scheme signs nothing, the key does not fit it, the delivery lacks
     *                  what it signs, or a header it would write cannot be written as one header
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
        $headers += $settings ?? [];
        // The id, the key's id and a scheme of one's own are the caller's words, written as they
        // are: each header is held to the rule every request's headers are, so none writes a second.
        foreach ($headers as $name => $value) {
            if (Headers::unwritable((string) $name, $value) !== null) {
                throw new Unsigned(UnsignedReason::Unwritable);
            }
        }

        return $headers;
    }

    /**
     * `at` as the scheme writes its time, or nothing where it signs none: the whole second, or
     * millisecond, it is in, rounded down. Before 1970 the count is below zero, which no scheme
     * writes, however little of a second it is short by; `getTimestamp()` rounds down, so any
     * moment before 1970 is below zero there.
     *
     * @throws Unsigned before 1970
     */
    private static function time(Scheme $scheme, DateTimeInterface $at): string
    {
        if ($scheme->time === null) {
            return '';
        }
        if ($at->getTimestamp() < 0) {
            throw new Unsigned(UnsignedReason::Time);
        }
        $micro = $at->getTimestamp() * 1_000_000 + (int) $at->format('u');

        return (string) intdiv($micro, intdiv(1_000_000, $scheme->time->perSecond));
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
        #[SensitiveParameter]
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
        // The id is one setting of `key=<id>,algorithm=…`, so a `,` in it would start another and a `=`
        // name one, and the header would read as settings the key does not have.
        if ($scheme->settings !== null && $key->id !== null && strpbrk($key->id, ',=') !== false) {
            throw new Unsigned(UnsignedReason::Unwritable);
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
     * The Ed25519 signature of `message` by `key`, as `lunarlight-crypto` signs it.
     *
     * @throws Unsigned where it is a key of another kind, as the Rust crate refuses it
     */
    private static function ed25519(PrivateKey $key, #[SensitiveParameter] string $message): string
    {
        return Ed25519::signed($key->key(), $message) ?? throw new Unsigned(UnsignedReason::UnusableKey);
    }

    /**
     * The headers the scheme writes `signature`, made at `time`, in.
     *
     * @return array<string, string>
     *
     * @throws Unsigned
     */
    private function carrying(#[SensitiveParameter] string $time, #[SensitiveParameter] string $signature): array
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
