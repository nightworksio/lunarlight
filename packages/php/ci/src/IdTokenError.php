<?php

declare(strict_types=1);

namespace Lunarlight\Ci;

use Lunarlight\Http\CallError;
use Lunarlight\Http\CallKind;
use Lunarlight\Http\HttpError;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use RuntimeException;
use SensitiveParameter;
use Throwable;

/**
 * Why the run's ID token was not had: its {@see IdTokenKind}, the CI, and for a refusal the status
 * and what the CI said, withheld, as the Rust crate's `IdTokenError` says it. It quotes no token,
 * no request token and no URL.
 */
final class IdTokenError extends RuntimeException implements Explain
{
    /** Why, in `snake_case`: the name of its {@see IdTokenKind}, the same in every language. */
    public readonly string $kind;

    /** The status the CI answered with, where it answered. */
    public readonly ?int $status;

    /** What the CI said of a refusal, with every credential withheld. */
    public readonly ?string $said;

    /** @internal */
    public function __construct(
        /** Why. */
        public readonly IdTokenKind $reason,
        /** The CI the job runs in, where one runs it. */
        public readonly ?Ci $ci = null,
        #[SensitiveParameter]
        ?Throwable $previous = null,
    ) {
        $this->kind = $reason->value;
        $this->status = $previous instanceof CallError ? $previous->status : null;
        $this->said = $previous instanceof CallError ? $previous->said : null;
        parent::__construct($this->says($previous), previous: $previous);
    }

    /** @internal The answer to the request was not one to read a token from. */
    public static function called(CallError $call, Ci $ci): self
    {
        $reason = match ($call->reason) {
            CallKind::TooLong => IdTokenKind::TooLong,
            CallKind::NotJson => IdTokenKind::Unanswered,
            CallKind::Status => IdTokenKind::Refused,
        };

        return new self($reason, $ci, $call);
    }

    /** Nothing answered the request, as `error` says. */
    public static function unreachable(HttpError $error): self
    {
        return new self(IdTokenKind::Unreachable, previous: $error);
    }

    public function explain(Code $code): Problem
    {
        $todo = match ($this->reason) {
            IdTokenKind::NoCi, IdTokenKind::Unsupported
                => 'Run the job on a CI that issues ID tokens, or name the variable that holds one.',
            IdTokenKind::Unnamed, IdTokenKind::NotSet, IdTokenKind::NotGranted
                => "Give the job its ID token as its CI's documentation says, and name what the CI leaves to the job.",
            IdTokenKind::Address => "Run the job where the CI's address for ID tokens is https.",
            IdTokenKind::Audience
                => 'Ask for the audience the token is made for, or have the CI make it for the one asked.',
            default => 'Ask again; if the CI answers the same, read what it said.',
        };

        return new Problem(
            $code,
            "The run's ID token could not be had.",
            'Nothing that takes the token is reached without it.',
            $todo,
        )->withDetail($this->getMessage());
    }

    /** What went wrong, as the Rust crate's `Display` writes it. */
    private function says(#[SensitiveParameter] ?Throwable $previous): string
    {
        $ci = $this->ci?->title() ?? 'the CI';
        $most = IdToken::MOST_BYTES;
        $answer = IdToken::MOST_ANSWER_BYTES;

        return match ($this->reason) {
            IdTokenKind::NoCi => 'no CI known here runs this job, so it has no ID token',
            IdTokenKind::Unsupported
                => "{$ci} hands a job no ID token in a way read here; name the variable that holds one",
            IdTokenKind::Unnamed => $this->ci === Ci::AzurePipelines
                ? "{$ci} makes an ID token for a service connection; name it, or run the step in a task that sets "
                    . IdToken::AZURE_SERVICE_CONNECTION
                : "{$ci} holds an ID token in the variable the job's id_tokens names; name that variable",
            IdTokenKind::NotSet => "{$ci} set no variable that holds the ID token",
            IdTokenKind::NotGranted => $this->ci === Ci::AzurePipelines
                ? "{$ci} hands this step no " . IdToken::AZURE_REQUEST_URL . ' and ' . IdToken::AZURE_ACCESS_TOKEN
                    . '; map System.AccessToken into the step\'s environment'
                : "{$ci} hands this job no " . IdToken::GITHUB_REQUEST_URL . ' and ' . IdToken::GITHUB_REQUEST_TOKEN
                    . '; give the job write access to id-token in its permissions',
            IdTokenKind::Address
                => "{$ci} names an address for ID tokens that is not https, nor plain http to this machine",
            IdTokenKind::Refused => "{$ci} refused the request for an ID token"
                . ($this->status === null ? '' : " with {$this->status}")
                . ($this->said === null || $this->said === '' ? '' : ": {$this->said}"),
            IdTokenKind::TooLong => "{$ci} answered the request for an ID token with more than {$answer} bytes",
            IdTokenKind::Unanswered => "{$ci} answered the request for an ID token with no token",
            IdTokenKind::Unreadable => "the ID token from {$ci} is no JWT of at most {$most} bytes",
            IdTokenKind::Audience => "the ID token from {$ci} is not meant for the audience asked",
            IdTokenKind::Unreachable => $previous === null
                ? 'the request for an ID token went unanswered'
                : "the request for an ID token went unanswered: {$previous->getMessage()}",
        };
    }
}
