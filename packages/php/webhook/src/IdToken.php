<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use LogicException;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Native\Webhook\IdToken as NativeIdToken;
use Lunarlight\Secret\Secret;
use Lunarlight\Webhook\Internal\Claims;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * An ID token that was checked, and what it says.
 *
 * Its claims are credentials, and personal ones: it shows its issuer, and nothing it says of whom.
 * What it says is held in a `SensitiveParameterValue`, so that `var_dump`, `var_export` and a cast
 * to an array do not write it, and it cannot be serialised.
 */
final readonly class IdToken
{
    private SensitiveParameterValue $said;

    /**
     * @internal {@see IdTokenRules::check()} answers it.
     *
     * @param array<mixed> $claims
     */
    public function __construct(
        /** Who issued it, as the rules name it. */
        public string $issuer,
        #[SensitiveParameter]
        string $subject,
        #[SensitiveParameter]
        array $claims,
        /**
         * What was proven: that the token was presented, which token it is, and until when it is
         * accepted. {@see Verified::once()} refuses it a second time.
         */
        public Verified $verified,
        /** The extension's own, where it checked the token: it is asked for the claims. */
        private ?NativeIdToken $native = null,
    ) {
        $this->said = new SensitiveParameterValue([$subject, $claims]);
    }

    /** Whom it is about: its `sub`, unique within its issuer. */
    /** @internal What the extension checked, as the package answers it. */
    public static function handed(NativeIdToken $native): self
    {
        return new self($native->issuer, $native->subject(), [], Verified::handed($native->verified), $native);
    }

    public function subject(): string
    {
        return $this->said()[0];
    }

    /**
     * Its claim `name`, as text the way a pattern reads it: a string as it is, a whole number in
     * decimal, and `true` or `false`. Nothing where it carries none, or one of any other value.
     */
    public function claim(string $name): ?string
    {
        if ($this->native !== null) {
            // A claim is named in JSON, which is UTF-8: no token has one of another name.
            return Utf8::is($name) ? $this->native->claim($name) : null;
        }

        return Claims::text($this->said()[1], $name);
    }

    /** @return array{issuer: string, subject: string, claims: string, verified: Verified} */
    public function __debugInfo(): array
    {
        return [
            'issuer' => $this->issuer,
            'subject' => Secret::REDACTED,
            'claims' => Secret::REDACTED,
            'verified' => $this->verified,
        ];
    }

    /**
     * A serialised token is what it says written to wherever the text goes, so there is none.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('an ID token is not serialised: keep what it says that you need');
    }

    /**
     * Nor is one made from a serialised text, which could say anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('an ID token is not unserialised: check one with IdTokenRules');
    }

    /** @return array{string, array<mixed>} */
    private function said(): array
    {
        $said = $this->said->getValue();
        \assert(\is_array($said) && \is_string($said[0]) && \is_array($said[1]));

        return $said;
    }
}
