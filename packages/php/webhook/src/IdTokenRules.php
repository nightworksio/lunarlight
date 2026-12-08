<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use DateTimeImmutable;
use DateTimeInterface;
use InvalidArgumentException;
use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Native\Webhook\IdTokenRules as NativeIdTokenRules;
use Lunarlight\Webhook\Internal\Claims;
use Lunarlight\Webhook\Internal\Json;
use Lunarlight\Webhook\Internal\Time;
use SensitiveParameter;
use SensitiveParameterValue;
use stdClass;

/**
 * What an OpenID Connect ID token has to say to be accepted: who may issue it, who it is for, when
 * it holds, and what its claims have to say.
 *
 * A CI run, a sign-in or a service presents one to say who it is, and it proves that and nothing of
 * the request it came with. Its signature is checked before anything it says is believed, so a
 * forged token is never told apart from another by what it claims. Then the claims are held to the
 * rules in the order of the OpenID Connect Core 1.0 checks (3.1.3.7): the issuer, the audience and
 * the authorized party, the times, how long ago the user signed in, the nonce, and last the claims
 * the caller states patterns for. What is not stated is not asked.
 */
final readonly class IdTokenRules
{
    /** Every algorithm a token is checked with. Each is asymmetric: never `none`, nor a shared secret. */
    public const array ALGORITHMS = ['RS256', 'EdDSA'];

    /** What a refusal of a token that is not in its form names. */
    private const string WHAT = 'id_token';

    /** The most bytes a token is read from. */
    private const int MOST = 16 * 1024;

    /** The last second there is a date for, as the other implementations name it. */
    private const int LAST = 253_402_207_200;

    /** @var list<string> */
    private array $issuers;

    /** @var list<string> */
    private array $audiences;

    private SensitiveParameterValue $nonce;

    /** @var list<string> */
    private array $algorithms;

    /** @var array<string, string> each claim's pattern, by the claim's name, in the order of their bytes */
    private array $claims;

    /** The extension's own, where it answers and every rule is text, as the engine's are. */
    private ?NativeIdTokenRules $native;

    /**
     * @param list<string> $issuers the names the issuer is known by, one or more. Each is compared as
     *                              it is written.
     * @param list<string> $audiences the audiences a token may be for, one or more. A token for several
     *                                is accepted only where every one of them is here, and it names the
     *                                party it was issued to.
     * @param ?string $party the party the token has to be issued to, its `azp`. Without it, a token
     *                       that names a party is accepted where the party is one of the audiences.
     * @param ?string $nonce the nonce the sign-in was started with, which the token has to carry
     * @param list<string> $algorithms the algorithms a token may be signed with, of {@see self::ALGORITHMS}
     * @param int $leeway how far the issuer's clock and this one may differ, in seconds
     * @param ?int $maxAge how long ago, in seconds, the user may have signed in, by the token's
     *                     `auth_time`. A token without one is refused where this is given.
     * @param ?int $lifetime the longest, in seconds, a token may be valid for, from its `iat` to its
     *                       `exp`
     * @param array<string, string> $claims a pattern for each claim that has to match one, by the
     *                                      claim's name. A claim is matched as text: a string as it
     *                                      is, a whole number in decimal, and `true` or `false`.
     *
     * @throws InvalidArgumentException where it names no issuer or no audience, an algorithm no token
     *                                  is checked with, or a duration below zero
     */
    public function __construct(
        array $issuers,
        array $audiences,
        private ?string $party = null,
        #[SensitiveParameter]
        ?string $nonce = null,
        array $algorithms = self::ALGORITHMS,
        private int $leeway = 60,
        private ?int $maxAge = null,
        private ?int $lifetime = null,
        #[SensitiveParameter]
        array $claims = [],
    ) {
        $this->issuers = self::named($issuers, 'issuer');
        $this->audiences = self::named($audiences, 'audience');
        $this->nonce = new SensitiveParameterValue($nonce);
        if (!array_all($algorithms, static fn(mixed $one): bool => \in_array($one, self::ALGORITHMS, true))) {
            throw new InvalidArgumentException('a token is signed with ' . implode(' or ', self::ALGORITHMS));
        }
        $this->algorithms = array_values($algorithms);
        foreach ([$leeway, $maxAge ?? 0, $lifetime ?? 0] as $seconds) {
            if ($seconds < 0) {
                throw new InvalidArgumentException('a duration is a number of seconds, from zero');
            }
        }
        foreach ($claims as $name => $pattern) {
            // A pattern is matched as UTF-8 and a claim is named in JSON, which is UTF-8: one
            // that is none matches nothing, and is refused while the rules are made instead of
            // with every token.
            if (!\is_string($pattern) || !Utf8::is($pattern)) {
                throw new InvalidArgumentException('a claim is held to a pattern that is a text');
            }
            if (!Utf8::is((string) $name)) {
                throw new InvalidArgumentException('a claim is named by a text');
            }
        }
        ksort($claims, SORT_STRING);
        $this->claims = $claims;
        $texts = [
            ...$this->issuers,
            ...$this->audiences,
            $party ?? '',
            $nonce ?? '',
            ...array_keys($claims),
            ...$claims,
        ];
        $this->native = Extension::answers('webhook') && Utf8::is(implode('', $texts))
            ? new NativeIdTokenRules(
                $this->issuers,
                $this->audiences,
                $party,
                $nonce,
                $this->algorithms,
                ['leeway' => $leeway, 'maxAge' => $maxAge, 'lifetime' => $lifetime],
                $claims,
            )
            : null;
    }

    /**
     * The ID token `token`, where one of `keys` signed it and it says what these rules ask.
     *
     * The proof is {@see Proof::Presented}: a token says who presented it, and nothing of what came
     * with it. Its id is `openid:` and the SHA-256 of what it signs, in hex, so that
     * {@see Verified::once()} can refuse it a second time.
     *
     * @param ?DateTimeInterface $now when it was presented. This moment, where it is left out.
     *
     * @throws Refused why the token is refused, in the order the checks are made: its form, its
     *                 algorithm, its key, its signature, and then what it says
     */
    public function check(#[SensitiveParameter] string $token, Jwks $keys, ?DateTimeInterface $now = null): IdToken
    {
        $native = $keys->native();
        if ($this->native !== null && $native !== null) {
            return IdToken::handed($this->native->check($token, $native, $now));
        }
        $malformed = new Refused(Reason::Malformed, self::WHAT);
        $parts = explode('.', $token);
        if (\strlen($token) > self::MOST || \count($parts) !== 3) {
            throw $malformed;
        }
        [$head, $body, $written] = $parts;
        $header = self::object($head) ?? throw $malformed;
        $claims = self::object($body) ?? throw $malformed;
        // Before the key is looked for, so no token can choose how it is checked.
        $algorithm = Json::text($header, 'alg');
        if (!\in_array($algorithm, $this->algorithms, true) || \array_key_exists('crit', $header)) {
            throw new Refused(Reason::Algorithm);
        }
        $key = $keys->typed(Json::text($header, 'kid'), $algorithm);
        $checking = $algorithm === 'EdDSA' ? Jwks::ed25519($key) : Jwks::rsa($key);
        $signature = Base64Url::decoded($written) ?? throw $malformed;
        $signed = "{$head}.{$body}";
        $holds = $checking instanceof PublicKey
            ? Ed25519::verifies($checking, $signed, $signature)
            : openssl_verify($signed, $signature, $checking, OPENSSL_ALGO_SHA256) === 1;
        if (!$holds) {
            throw new Refused(Reason::WrongSignature);
        }
        $until = $this->believed($claims, Time::seconds($now));
        $issuer = $claims['iss'];
        $subject = $claims['sub'];
        \assert(\is_string($issuer) && \is_string($subject));

        return new IdToken($issuer, $subject, $claims, new Verified(
            Proof::Presented,
            'openid:' . hash('sha256', $signed),
            new DateTimeImmutable('@' . min($until, self::LAST)),
        ));
    }

    /**
     * When the token stops being accepted, in seconds, where what it says is what these rules ask.
     *
     * @param array<mixed> $claims
     *
     * @throws Refused
     */
    private function believed(#[SensitiveParameter] array $claims, int $now): int
    {
        $issuer = $claims['iss'] ?? null;
        if (!\is_string($issuer) || !\in_array($issuer, $this->issuers, true)) {
            throw new Refused(Reason::WrongIssuer);
        }
        // Every ID token names who it is about, and one that does not is not one.
        $subject = $claims['sub'] ?? null;
        if (!\is_string($subject) || $subject === '') {
            throw new Refused(Reason::Malformed, self::WHAT);
        }
        $this->meant($claims);
        $until = $this->timely($claims, $now);
        if ($this->maxAge !== null) {
            $signedIn = OpenId::seconds($claims['auth_time'] ?? null);
            if ($signedIn === null || $now > self::plus(self::plus($signedIn, $this->maxAge), $this->leeway)) {
                throw new Refused(Reason::StaleSignIn);
            }
        }
        $nonce = $this->nonce->getValue();
        if (\is_string($nonce)) {
            $presented = $claims['nonce'] ?? null;
            if (!\is_string($presented) || !hash_equals($nonce, $presented)) {
                throw new Refused(Reason::WrongNonce);
            }
        }
        foreach ($this->claims as $name => $pattern) {
            $claim = Claims::text($claims, (string) $name);
            if ($claim === null || !Claims::matches($pattern, $claim)) {
                throw new Refused(Reason::WrongClaim, (string) $name);
            }
        }

        return $until;
    }

    /**
     * Refuses a token that is meant for an audience not accepted here, or for none, or issued to
     * another party than the one wanted.
     *
     * @param array<mixed> $claims
     *
     * @throws Refused
     */
    private function meant(#[SensitiveParameter] array $claims): void
    {
        $audience = $claims['aud'] ?? null;
        $named = \is_string($audience) ? [$audience] : $audience;
        $accepted = fn(mixed $one): bool => \is_string($one) && \in_array($one, $this->audiences, true);
        if (!\is_array($named) || $named === [] || !array_all($named, $accepted)) {
            throw new Refused(Reason::WrongAudience);
        }
        // A token for several audiences says which of them asked for it, and a party that is wanted
        // has to be the one that did.
        $party = $claims['azp'] ?? null;
        $issuedTo = match (true) {
            !\array_key_exists('azp', $claims) => $this->party === null && \count($named) === 1,
            $this->party === null => $accepted($party),
            default => $party === $this->party,
        };
        if (!$issuedTo) {
            throw new Refused(Reason::WrongAudience);
        }
    }

    /**
     * When the token stops being accepted, where it is valid `now`, give or take the leeway: its
     * `exp` is still ahead, its `iat` and any `nbf` are not, it expires after it was issued, and it
     * lives no longer than it may.
     *
     * @param array<mixed> $claims
     *
     * @throws Refused
     */
    private function timely(#[SensitiveParameter] array $claims, int $now): int
    {
        $expires = OpenId::seconds($claims['exp'] ?? null);
        $issued = OpenId::seconds($claims['iat'] ?? null);
        $latest = self::plus($now, $this->leeway);
        $valid = \array_key_exists('nbf', $claims) ? OpenId::seconds($claims['nbf']) ?? PHP_INT_MAX : null;
        if ($expires === null || $issued === null
            || $now >= self::plus($expires, $this->leeway)
            || ($valid !== null && $valid > $latest)
            || $issued > $latest
            || $expires < $issued
            || ($this->lifetime !== null && $expires - $issued > $this->lifetime)
        ) {
            throw new Refused(Reason::OutsideTolerance);
        }

        return self::plus($expires, $this->leeway);
    }

    /** `number` and `more`, which is no less than zero, or the largest number there is where that is past it. */
    private static function plus(int $number, int $more): int
    {
        return $number > PHP_INT_MAX - $more ? PHP_INT_MAX : $number + $more;
    }

    /**
     * The object `part` writes, as JSON in base64 for a URL, by its names. Nothing where it writes
     * anything else, a list included. An object within it stays an object, so that no claim that is
     * an object is read as a list.
     *
     * @return ?array<mixed>
     */
    private static function object(#[SensitiveParameter] string $part): ?array
    {
        $json = Base64Url::decoded($part);
        // Read once as the other implementations read it, and once more to tell an object from a list.
        if ($json === null || Json::read($json) === null) {
            return null;
        }
        $value = json_decode($json, false, 512, JSON_THROW_ON_ERROR);

        return $value instanceof stdClass ? get_object_vars($value) : null;
    }

    /**
     * `given` as a list of one or more texts.
     *
     * @param array<mixed> $given
     *
     * @return list<string>
     */
    private static function named(#[SensitiveParameter] array $given, string $what): array
    {
        $names = array_values(array_filter($given, \is_string(...)));
        if ($names === [] || \count($names) !== \count($given)) {
            throw new InvalidArgumentException("an ID token is held to one {$what} at least, each a text");
        }

        return $names;
    }
}
