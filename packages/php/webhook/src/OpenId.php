<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeInterface;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Native\Webhook\OpenId as NativeOpenId;
use Lunarlight\Webhook\Internal\Headers;
use Lunarlight\Webhook\Internal\Json;
use Lunarlight\Webhook\Internal\Text;
use Lunarlight\Webhook\Internal\Time;
use SensitiveParameter;

/**
 * Deliveries that carry a signed token instead of a signature: Google Pub/Sub push, and whoever
 * else sends an OpenID Connect token.
 */
final readonly class OpenId
{
    /** The header the token is in. */
    private const string HEADER = 'authorization';

    /** The one algorithm that is accepted. A list would let the token choose. */
    private const string ALGORITHM = 'RS256';

    /** The most bytes a token is read from. */
    private const int MOST = 16 * 1024;

    /** The most bytes of a signature: those of the largest key. */
    private const int LONGEST_SIGNATURE = 1024;

    /** How many seconds the issuer's clock and this one may differ. */
    private const int SKEW = 60;

    /** The most seconds a claim may say either way of 1970: 2^53 - 1, the most that every language reads exactly. */
    private const int EXACT = (1 << 53) - 1;

    /**
     * @param list<string> $issuers the names the issuer calls itself by
     * @param string $audience what the subscription was told to name as the audience
     * @param string $email the account the token has to be issued to. Anyone can have a token issued
     *                      for any audience, so without it the sender is anyone.
     */
    public function __construct(
        private array $issuers,
        private string $audience,
        #[SensitiveParameter]
        private string $email,
    ) {}

    /** A Google Pub/Sub push, of a subscription with this audience and service account. */
    public static function google(string $audience, #[SensitiveParameter] string $email): self
    {
        return new self(['https://accounts.google.com', 'accounts.google.com'], $audience, $email);
    }

    /**
     * That the token a delivery carries is the expected one, signed by one of `keys`.
     *
     * The token says who sent the delivery and nothing of its body, so the proof is
     * {@see Proof::Presented}, and the same token comes with many deliveries. A message is known by
     * the id in its body.
     *
     * @param array<array<?string>|string> $headers each header's value, or its values, by its name
     * @param ?DateTimeInterface $now when the delivery was received. This moment, where it is left out.
     *
     * @throws Refused why the delivery is refused
     */
    public function verify(#[SensitiveParameter] array $headers, Jwks $keys, ?DateTimeInterface $now = null): Verified
    {
        $native = $keys->native();
        if ($native !== null && array_all([...$this->issuers, $this->audience, $this->email], Utf8::is(...))) {
            return Verified::handed(
                new NativeOpenId(array_values($this->issuers), $this->audience, $this->email)
                    ->verify($headers, $native, $now),
            );
        }
        $malformed = new Refused(Reason::Malformed, self::HEADER);
        [$scheme, $token] = Text::cut(Headers::one($headers, self::HEADER), ' ') ?? throw $malformed;
        $parts = explode('.', $token);
        if (strtolower($scheme) !== 'bearer' || \strlen($token) > self::MOST || \count($parts) !== 3) {
            throw $malformed;
        }
        $head = Json::read(Base64Url::decoded($parts[0]) ?? '') ?? throw $malformed;
        $claims = Json::read(Base64Url::decoded($parts[1]) ?? '') ?? throw $malformed;
        // Before the key is looked for, so no token can choose how it is checked.
        if (Json::text($head, 'alg') !== self::ALGORITHM || \array_key_exists('crit', $head)) {
            throw new Refused(Reason::Algorithm);
        }
        $key = $keys->pem(Json::text($head, 'kid') ?? throw new Refused(Reason::UnknownKey), self::ALGORITHM);
        $signature = Base64Url::decoded($parts[2]) ?? throw $malformed;
        if (\strlen($signature) > self::LONGEST_SIGNATURE) {
            throw $malformed;
        }
        if (openssl_verify("{$parts[0]}.{$parts[1]}", $signature, $key, OPENSSL_ALGO_SHA256) !== 1) {
            throw new Refused(Reason::WrongSignature);
        }
        $this->believe($claims, Time::seconds($now));

        return new Verified(Proof::Presented);
    }

    /**
     * @param array<mixed> $claims
     *
     * @throws Refused where the token says something else than what was expected
     */
    private function believe(#[SensitiveParameter] array $claims, int $now): void
    {
        if (!\in_array($claims['iss'] ?? null, $this->issuers, true)) {
            throw new Refused(Reason::WrongIssuer);
        }
        if (($claims['aud'] ?? null) !== $this->audience) {
            throw new Refused(Reason::WrongAudience);
        }
        if (($claims['email'] ?? null) !== $this->email || ($claims['email_verified'] ?? null) !== true) {
            throw new Refused(Reason::WrongAccount);
        }
        $expires = self::seconds($claims['exp'] ?? null);
        $issued = self::seconds($claims['iat'] ?? null);
        if ($expires === null || $now >= $expires + self::SKEW || $issued === null || $issued > $now + self::SKEW) {
            throw new Refused(Reason::OutsideTolerance);
        }
    }

    /**
     * The whole number of seconds a claim says, judged by its value and not by how it is written:
     * `1.0` and `1e9` are whole, and `-0` is zero.
     *
     * @internal {@see IdTokenRules} reads a token's times and numbers with it too.
     */
    public static function seconds(#[SensitiveParameter] mixed $value): ?int
    {
        // Within the bound a number is an integer exactly where cutting its fraction off changes nothing.
        return (\is_int($value) || \is_float($value)) && abs($value) <= self::EXACT
            && (float) (int) $value === (float) $value
            ? (int) $value
            : null;
    }
}
