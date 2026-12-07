<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\OAuth\Internal\Form;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * What a token exchange presents and asks for (RFC 8693, section 2.1).
 *
 * A CI job's own token, exchanged at a security token service for an access token that a
 * workload identity provider trusts it for, is one: its subject is the job's JWT, of the type
 * {@see TokenType::JWT}, and its audience the provider. Each method answers a new exchange.
 */
final class Exchange
{
    private Form $form;

    private ?Failure $failed = null;

    /** An exchange of `subject`, a token of the type `subjectType`. */
    public function __construct(Secret $subject, #[SensitiveParameter] string $subjectType)
    {
        $this->form = new Form();
        $this->failed = $this->tried(function () use ($subject, $subjectType): void {
            $this->form->add('subject_token', $subject);
            $this->form->add('subject_token_type', $subjectType);
        });
    }

    /** It, presenting `actor`, of the type `actorType`, as the party that acts for the subject. */
    public function actor(Secret $actor, #[SensitiveParameter] string $actorType): self
    {
        $exchange = clone $this;
        $exchange->failed ??= $exchange->tried(static function () use ($exchange, $actor, $actorType): void {
            $exchange->form->add('actor_token', $actor);
            $exchange->form->add('actor_token_type', $actorType);
        });

        return $exchange;
    }

    /**
     * The parameters it sends, in the order RFC 8693 lists them.
     *
     * @throws Failure
     *
     * @internal
     */
    public function form(): Form
    {
        if ($this->failed !== null) {
            throw $this->failed;
        }

        return clone $this->form;
    }

    public function __clone()
    {
        $this->form = clone $this->form;
    }

    /** @param callable(): void $adding */
    private function tried(callable $adding): ?Failure
    {
        try {
            $adding();
        } catch (Failure $failed) {
            return $failed;
        }

        return null;
    }
}
