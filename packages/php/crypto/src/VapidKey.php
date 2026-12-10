<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use JsonSerializable;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use Stringable;

/**
 * An application server's VAPID key (RFC 8292): a private key on P-256 and the public point it
 * carries.
 *
 * The public half is what a browser subscribes with, as the `applicationServerKey` of
 * `pushManager.subscribe`, and what each request names as `k`, so a key without it is no VAPID
 * key. It is read from the key itself, never worked out here, and the implementation that signs
 * checks the two halves are one pair. Printing it and encoding it as JSON show the redaction of the
 * private key's secret, and a dump shows the public half beside it; none shows the private key's
 * bytes, and it cannot be serialised.
 */
final readonly class VapidKey implements JsonSerializable, Stringable
{
    use HoldsSecret;

    private function __construct(
        private PrivateKey $private,
        private PublicKey $public,
        #[SensitiveParameter]
        private string $written,
    ) {
        $this->secret = $private->exposePkcs8();
    }

    /**
     * The key whose private half is `private`, which carries its public point: a JWK, PEM or
     * PKCS#8 written with it, as most tools write a key they made.
     *
     * @throws VapidError as `curve` where it is not on P-256, and as `unpaired` where it carries no
     *                    public point
     */
    public static function of(PrivateKey $private): self
    {
        if ($private->kind() !== KeyKind::EcP256) {
            throw new VapidError(VapidReason::Curve);
        }
        $point = $private->ecPoint() ?? throw new VapidError(VapidReason::Unpaired);

        return new self($private, PublicKey::ec(Curve::P256, $point), Base64Url::encoded($point));
    }

    /**
     * The key of the pair a Web Push library hands out: the public point and the private scalar,
     * each in base64url, the scalar a secret. The pair is written into PKCS#8 with its point, so
     * that the implementation that signs refuses halves that are not one key's.
     *
     * @throws KeyError as `encoding` where either is not base64url, as `unsupported` where the
     *                  point is compressed, and as `invalid` where the point or the scalar is not
     *                  as long as one on P-256; a refusal of the scalar names its secret
     */
    public static function fromBase64Url(#[SensitiveParameter] string $public, Secret $private): self
    {
        $point = Base64Url::decoded($public) ?? throw new KeyError(Reason::Encoding);
        $key = PublicKey::ec(Curve::P256, $point);
        $name = $private->name;
        $scalar = Base64Url::decoded($private->expose()) ?? throw new KeyError(Reason::Encoding, $name);
        if (\strlen($scalar) !== Curve::P256->length()) {
            throw new KeyError(Reason::Invalid, $name);
        }

        return new self(PrivateKey::ec(Curve::P256, $scalar, $point, $name), $key, Base64Url::encoded($point));
    }

    /** The private key, for the implementation that signs with it. */
    public function private(): PrivateKey
    {
        return $this->private;
    }

    /** The public half. */
    public function public(): PublicKey
    {
        return $this->public;
    }

    /**
     * The public point in base64url without padding: the `applicationServerKey` a browser
     * subscribes with, and the `k` of each request.
     */
    public function applicationServerKey(): string
    {
        return $this->written;
    }

    /**
     * The public half and the private key's name, never its bytes.
     *
     * @return array{public: string, private: string}
     */
    public function __debugInfo(): array
    {
        return ['public' => $this->written, 'private' => $this->redacted()];
    }
}
