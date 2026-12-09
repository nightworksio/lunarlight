<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use LogicException;
use Lunarlight\Http\Percent;
use Lunarlight\OAuth\Internal\Form;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * The client a token is asked for by: its id, and how it proves it is that client.
 *
 * Which proof a service takes is the service's to say, and its metadata lists them as
 * `token_endpoint_auth_methods_supported`. RFC 6749 asks every service to take
 * {@see Client::basic()}; many take {@see Client::post()} alone. A secret and an assertion are each
 * a {@see Secret}, so a dump of a client shows neither.
 */
final readonly class Client
{
    /** What a client assertion is, to the token endpoint (RFC 7523, section 2.2). */
    public const string CLIENT_ASSERTION_TYPE = 'urn:ietf:params:oauth:client-assertion-type:jwt-bearer';

    private const string NOTHING = 'nothing';
    private const string BASIC = 'basic';
    private const string POST = 'post';
    private const string ASSERTION = 'assertion';

    private function __construct(
        /** Its id, where it names one. */
        #[SensitiveParameter]
        public ?string $id,
        private string $proof,
        private ?Secret $secret,
    ) {}

    /** A public client, which has no secret and names itself by `id` (RFC 6749, section 3.2.1). */
    public static function public(#[SensitiveParameter] string $id): self
    {
        return new self($id, self::NOTHING, null);
    }

    /** No client: the grant proves enough on its own, as a JWT-bearer grant may (RFC 7523, section 3). */
    public static function unnamed(): self
    {
        return new self(null, self::NOTHING, null);
    }

    /**
     * The client `id`, sending `secret` in the `Authorization` header as HTTP Basic
     * (`client_secret_basic`). Each is form-encoded before they are joined, as RFC 6749 asks in
     * section 2.3.1.
     */
    public static function basic(#[SensitiveParameter] string $id, Secret $secret): self
    {
        return new self($id, self::BASIC, $secret);
    }

    /** The client `id`, sending `secret` in the body (`client_secret_post`). */
    public static function post(#[SensitiveParameter] string $id, Secret $secret): self
    {
        return new self($id, self::POST, $secret);
    }

    /**
     * The client `id` where it is named, proving itself by `assertion`, a JWT (`private_key_jwt`,
     * `client_secret_jwt`, or a token another party issued it, which a federated credential
     * trusts, such as the one a CI job is given).
     */
    public static function assertion(#[SensitiveParameter] ?string $id, Secret $assertion): self
    {
        return new self($id, self::ASSERTION, $assertion);
    }

    /**
     * The parameters it adds to a token request's body.
     *
     * @throws Failure
     *
     * @internal
     */
    public function form(): Form
    {
        $form = new Form();
        if ($this->id !== null && $this->proof !== self::BASIC) {
            $form->add('client_id', $this->id);
        }
        if ($this->secret !== null && $this->proof === self::POST) {
            $form->add('client_secret', $this->secret);
        }
        if ($this->secret !== null && $this->proof === self::ASSERTION) {
            $form->add('client_assertion_type', self::CLIENT_ASSERTION_TYPE);
            $form->add('client_assertion', $this->secret);
        }

        return $form;
    }

    /**
     * The `Authorization` header it sends, where it sends one.
     *
     * @throws Failure {@see Reason::Setting} where its id or its secret is empty
     *
     * @internal
     */
    public function authorization(): ?SecretText
    {
        if ($this->id === null || $this->secret === null || $this->proof !== self::BASIC) {
            return null;
        }
        if ($this->id === '' || $this->secret->expose() === '') {
            throw new Failure(Reason::Setting);
        }
        $joined = Percent::form($this->id) . ':' . Percent::form($this->secret->expose());

        return SecretText::of('Basic ')->thenSecret(Secret::of(base64_encode($joined)));
    }

    /** @return array{id: ?string, proof: string, secret: ?string} its id and how it proves itself, never its secret */
    public function __debugInfo(): array
    {
        return ['id' => $this->id, 'proof' => $this->proof, 'secret' => $this->secret?->redacted()];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a client is not serialised: expose its secret where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a client is not unserialised: make it with Client::basic or another of its makers');
    }
}
