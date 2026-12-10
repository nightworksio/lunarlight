<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use DateTimeImmutable;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Jws;
use Lunarlight\Json\Json;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use Throwable;

/**
 * A JWT a client signs, as RFC 7523 asks of one in section 3: who issues it, whom it is about, the
 * token endpoint it is for, and when it ends.
 *
 * It is presented as a grant, {@see Grant::jwtBearer()}, by a service account that acts for a user
 * of its domain; or as the client's proof, {@see Client::assertion()}, in place of a secret. Its
 * claims are written in one order, with no space, so the bytes signed are the same in every
 * language. Each method answers a new assertion.
 */
final readonly class Assertion
{
    /** The claims this writes itself, which {@see Assertion::claim()} may not name. */
    private const array REGISTERED = ['iss', 'sub', 'aud', 'iat', 'exp', 'jti'];

    /** The first and the last second a moment may be: the years -9999 and 9999. */
    private const int FIRST = -377_705_023_201;
    private const int LAST = 253_402_207_200;

    /** @param list<array{string, string}> $claims */
    private function __construct(
        private string $issuer,
        #[SensitiveParameter]
        private string $subject,
        private string $audience,
        private int $issued,
        private int $lasts,
        #[SensitiveParameter]
        private ?string $id,
        #[SensitiveParameter]
        private ?string $keyId,
        #[SensitiveParameter]
        private array $claims,
    ) {}

    /**
     * The assertion `issuer` makes about `subject`, for `audience`, issued at `at` and lasting
     * `lasts` seconds.
     *
     * For a client's proof the issuer and the subject are both its id, and the audience is the
     * token endpoint (RFC 7523, section 3). The lifetime a service takes is its own to say, and is
     * short: Google takes an hour at most.
     */
    public static function of(
        string $issuer,
        #[SensitiveParameter]
        string $subject,
        string $audience,
        DateTimeImmutable $at,
        int $lasts,
    ): self {
        // The whole second `at` is in, counted from 1970 and rounded down: a moment before 1970, with
        // a fraction, is in the second before it, where `getTimestamp()` puts it.
        $issued = $at->getTimestamp();

        return new self($issuer, $subject, $audience, $issued, $lasts, null, null, []);
    }

    /**
     * It, with the identifier `id` as its `jti`, which a service that refuses an assertion it has
     * seen remembers it by.
     */
    public function id(#[SensitiveParameter] string $id): self
    {
        return new self(
            $this->issuer,
            $this->subject,
            $this->audience,
            $this->issued,
            $this->lasts,
            $id,
            $this->keyId,
            $this->claims,
        );
    }

    /** It, naming the key it is signed with as `keyId`, in its header's `kid`. */
    public function keyId(#[SensitiveParameter] string $keyId): self
    {
        return new self(
            $this->issuer,
            $this->subject,
            $this->audience,
            $this->issued,
            $this->lasts,
            $this->id,
            $keyId,
            $this->claims,
        );
    }

    /**
     * It, with the claim `name` set to the text `value`, after the claims RFC 7523 names: such as
     * the `scope` a service account asks for.
     */
    public function claim(string $name, #[SensitiveParameter] string $value): self
    {
        $claims = [...$this->claims, [$name, $value]];

        return new self(
            $this->issuer,
            $this->subject,
            $this->audience,
            $this->issued,
            $this->lasts,
            $this->id,
            $this->keyId,
            $claims,
        );
    }

    /**
     * What is signed: its header and its claims, each JSON in base64url, joined by a dot.
     *
     * The header is `alg`, `typ` as `JWT`, and `kid` where it has one. The claims are `iss`,
     * `sub`, `aud`, `iat`, `exp` and `jti` where it has one, then its own in the order they were
     * added; the times in whole seconds since 1970.
     *
     * @throws Failure {@see Reason::Setting} where the issuer, the subject or the audience is empty,
     *                 a text is not UTF-8, a claim it adds is named as one it writes itself or as
     *                 another it adds, or its lifetime is negative or ends past the last second a
     *                 moment may be, or JWS gives the algorithm no name
     */
    public function signingInput(Algorithm $algorithm): string
    {
        $texts = [$this->issuer, $this->subject, $this->audience, $this->id ?? '', $this->keyId ?? ''];
        $named = array_column($this->claims, 0);
        $ends = $this->issued + $this->lasts;
        $alg = $algorithm->jws();
        if ($alg === null
            || \in_array('', [$this->issuer, $this->subject, $this->audience], true)
            || array_intersect($named, self::REGISTERED) !== []
            || \count(array_unique($named)) !== \count($named)
            || !array_all([...$texts, ...array_merge(...$this->claims)], Utf8::is(...))
            || $this->lasts < 0 || $ends < self::FIRST || $ends > self::LAST) {
            throw new Failure(Reason::Setting);
        }
        $header = [['alg', $alg], ['typ', 'JWT']];
        if ($this->keyId !== null) {
            $header[] = ['kid', $this->keyId];
        }
        $claims = [
            ['iss', $this->issuer], ['sub', $this->subject], ['aud', $this->audience],
            ['iat', $this->issued], ['exp', $ends],
        ];
        if ($this->id !== null) {
            $claims[] = ['jti', $this->id];
        }

        return Jws::signingInput(self::object($header), self::object([...$claims, ...$this->claims]));
    }

    /**
     * The assertion, signed by `signer` under `algorithm`: its signing input, a dot, and the
     * signature in base64url.
     *
     * @throws Failure as {@see Assertion::signingInput()} says, and {@see Reason::Unsigned} where
     *                 the signer does not sign, with the kind of its refusal in {@see Failure::$crypto}
     */
    public function sign(Signer $signer, Algorithm $algorithm): Secret
    {
        $input = $this->signingInput($algorithm);
        try {
            $signature = $signer->sign($algorithm, $input);
        } catch (Throwable $thrown) {
            throw Failure::unsigned($thrown);
        }

        return Secret::of(Jws::compact($input, $signature));
    }

    /**
     * A JSON object of `members`, each a name and a text or an integer, written member by member
     * with no space, its strings written by {@see Json::quoted()} as `JSON.stringify` writes them.
     *
     * @param list<array{string, string|int}> $members
     */
    private static function object(#[SensitiveParameter] array $members): string
    {
        return '{' . implode(',', Lists::map(
            static fn(
                #[SensitiveParameter]
                array $member,
            ): string => Json::quoted($member[0]) . ':'
                . (\is_int($member[1]) ? (string) $member[1] : Json::quoted($member[1])),
            $members,
        )) . '}';
    }
}
