<?php

declare(strict_types=1);

namespace Lunarlight\Mail;

use LogicException;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * How a session signs in, once the connection is secured.
 *
 * Dumping it shows the mechanism and the user name, and the credential as the secret's
 * redaction, so no log of a dialogue shows a password or a token, and every line that carries
 * the credential holds it as a secret.
 */
final readonly class Auth
{
    private function __construct(
        /** The mechanism. */
        public Mechanism $mechanism,
        /** The user name. */
        #[SensitiveParameter]
        public string $username,
        private Secret $credential,
    ) {}

    /**
     * `AUTH PLAIN` as `username` with `password` (RFC 4616).
     *
     * @throws MailError {@see Kind::BadCredentials} where either holds a NUL, which parts them in
     *                   the mechanism's message
     */
    public static function plain(#[SensitiveParameter] string $username, Secret $password): self
    {
        if (str_contains($username, "\0") || str_contains($password->expose(), "\0")) {
            throw new MailError(Kind::BadCredentials);
        }

        return new self(Mechanism::Plain, $username, $password);
    }

    /**
     * `AUTH LOGIN` as `username` with `password`.
     *
     * @throws MailError {@see Kind::BadCredentials} where either is empty, which the mechanism
     *                   cannot send: an empty line is how a client cancels it
     */
    public static function login(#[SensitiveParameter] string $username, Secret $password): self
    {
        if ($username === '' || $password->expose() === '') {
            throw new MailError(Kind::BadCredentials);
        }

        return new self(Mechanism::Login, $username, $password);
    }

    /**
     * `AUTH XOAUTH2` as `username` with the access token `token`.
     *
     * @throws MailError {@see Kind::BadCredentials} where either holds a `\x01`, which parts the mechanism's message
     */
    public static function xoauth2(#[SensitiveParameter] string $username, Secret $token): self
    {
        if (str_contains($username, "\x01") || str_contains($token->expose(), "\x01")) {
            throw new MailError(Kind::BadCredentials);
        }

        return new self(Mechanism::Xoauth2, $username, $token);
    }

    /**
     * @internal The `AUTH` line it starts with, its credential in an initial response where it
     *     sends one there (RFC 4954 §4).
     */
    public function first(): SecretText
    {
        return match ($this->mechanism) {
            Mechanism::Plain => SecretText::of('AUTH PLAIN ')
                ->thenSecret($this->encoded("\0{$this->username}\0{$this->credential->expose()}"))
                ->then("\r\n"),
            Mechanism::Login => SecretText::of("AUTH LOGIN\r\n"),
            Mechanism::Xoauth2 => SecretText::of('AUTH XOAUTH2 ')
                ->thenSecret(
                    $this->encoded("user={$this->username}\x01auth=Bearer {$this->credential->expose()}\x01\x01"),
                )
                ->then("\r\n"),
        };
    }

    /** @internal The user name in base64, which `LOGIN` sends when asked. */
    public function usernameLine(): SecretText
    {
        return SecretText::of(base64_encode($this->username) . "\r\n");
    }

    /** @internal The password in base64, which `LOGIN` sends when asked. */
    public function passwordLine(): SecretText
    {
        return SecretText::of($this->encoded($this->credential->expose()))->then("\r\n");
    }

    /** @return array{mechanism: string, username: string, credential: string} */
    public function __debugInfo(): array
    {
        return [
            'mechanism' => $this->mechanism->value,
            'username' => $this->username,
            'credential' => $this->credential->redacted(),
        ];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a sign-in is not serialised: expose its credential where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException(
            'a sign-in is not unserialised: make it with Auth::plain, Auth::login or Auth::xoauth2',
        );
    }

    /** A secret holding `value` in base64, named as the credential is. */
    private function encoded(#[SensitiveParameter] string $value): Secret
    {
        $encoded = base64_encode($value);

        return $this->credential->name === null
            ? Secret::of($encoded)
            : Secret::named($this->credential->name, $encoded);
    }
}
