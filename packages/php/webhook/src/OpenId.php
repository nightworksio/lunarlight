<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeInterface;
use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Json;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Native\Webhook\Jwks as NativeJwks;
use Lunarlight\Native\Webhook\OpenId as NativeOpenId;
use Lunarlight\Webhook\Internal\Headers;
use Lunarlight\Webhook\Internal\Text;
use Lunarlight\Webhook\Internal\Time;
use Lunarlight\Webhook\Internal\Token;
use SensitiveParameter;

/**
 * Deliveries that carry a signed token instead of a signature: Google Pub/Sub push, and whoever
 * else sends an OpenID Connect token.
 */
final readonly class OpenId
{
    /** The header the token is in. */
    private const string HEADER = 'authorization';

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
        #[SensitiveParameter]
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
     * @param JwkSet $keys the issuer's keys, as the crypto package reads them: a key it cannot read is
     *                     passed over, and a token that names one is refused as
     *                     {@see Reason::UnusableKey}
     * @param ?DateTimeInterface $now when the delivery was received. This moment, where it is left out.
     *
     * @throws Refused why the delivery is refused
     */
    public function verify(#[SensitiveParameter] array $headers, JwkSet $keys, ?DateTimeInterface $now = null): Verified
    {
        // The engine takes text, so the package checks what is not.
        return Extension::answers('webhook')
            && array_all([...$this->issuers, $this->audience, $this->email], Utf8::is(...))
            ? Verified::handed(
                new NativeOpenId(array_values($this->issuers), $this->audience, $this->email)
                    ->verify($headers, NativeJwks::read($keys->exposeJson()), $now),
            )
            : $this->own($headers, $keys, $now);
    }

    /**
     * The keys of the JWK set `json`, as the issuer publishes them, for {@see OpenId::verify()} and
     * {@see IdTokenRules::check()}: read by the crypto package, which passes over a key it cannot
     * read, and read by the extension first where it is loaded, so a set the engine cannot read is
     * refused by the engine.
     *
     * @throws Refused of {@see Reason::UnusableKey} where it is not a JSON object with a list of
     *                 `keys`, or is larger than a set is read
     */
    public static function keys(#[SensitiveParameter] string $json): JwkSet
    {
        try {
            return JwkSet::read(Extension::answers('webhook') ? NativeJwks::read($json)->exposeJson() : $json);
        } catch (KeyError) {
            throw new Refused(Reason::UnusableKey);
        }
    }

    /**
     * What {@see OpenId::verify()} answers, where the package checks the token itself.
     *
     * @param array<array<?string>|string> $headers
     *
     * @throws Refused
     */
    private function own(#[SensitiveParameter] array $headers, JwkSet $keys, ?DateTimeInterface $now): Verified
    {
        $malformed = new Refused(Reason::Malformed, self::HEADER);
        [$scheme, $written] = Text::cut(Headers::one($headers, self::HEADER), ' ') ?? throw $malformed;
        if (strtolower($scheme) !== 'bearer') {
            throw $malformed;
        }
        $token = Token::read($written, self::HEADER);
        // Any JSON is read, as the Rust crate reads it, and a value that is no object holds no claim.
        $payload = $token->payload();
        $claims = Json::valid($payload) ? Json::object($payload) ?? [] : throw $malformed;
        // Before the key is looked for, so no token can choose how it is checked.
        $algorithm = Token::asked(
            static fn(): Algorithm => $token->algorithm([Algorithm::RsaPkcs1Sha256]),
            self::HEADER,
        );
        if ($token->keyId() === null) {
            throw new Refused(Reason::UnknownKey);
        }
        Token::signed($token, $keys, $algorithm, self::HEADER);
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
