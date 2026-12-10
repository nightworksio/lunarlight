<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Http\Unanswered;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use RuntimeException;
use SensitiveParameter;

/**
 * Why a request could not be written or a forge's answer was refused.
 *
 * None of it holds what was refused. An issue, a branch's name and a forge's answer may hold
 * anything whoever wrote them put there, so an error says what kind of thing was wrong, with the
 * status, the origin, the wait or the forge's own words where those help, and those words with
 * anything that reads as a credential withheld.
 */
final class ForgeError extends RuntimeException implements Explain
{
    /** What it means that the caller's own input was refused: nothing was asked of the forge. */
    private const string UNASKED = 'Nothing was asked of the forge.';

    /** What it means that the forge was asked and its answer refused. */
    private const string REFUSED = 'Nothing the forge answered was used.';

    /**
     * What the forge said of a refusal, with anything that reads as a credential withheld: a
     * reason a person can act on, such as that a pull request for the branch is open already.
     */
    public readonly ?string $said;

    /** @internal */
    public function __construct(
        /** What went wrong. */
        public readonly Kind $reason,
        /** The status the forge answered with, where it answered one that is part of the reason. */
        public readonly ?int $status = null,
        /** The origin a listing's next page led to, where that is the reason. */
        #[SensitiveParameter]
        public readonly ?string $origin = null,
        /**
         * How long the forge asked to be left alone, in seconds, by its `Retry-After` or the reset
         * of its rate limit, where its rate limit was reached and it said.
         */
        public readonly ?float $wait = null,
        /**
         * What the forge said, withheld already: an excerpt the withholder cut, as the Rust crate's
         * error takes a `Quoted`, which only withholding makes.
         */
        #[SensitiveParameter]
        ?string $said = null,
        /** The client's account of why nothing answered, where nothing did. */
        public readonly ?Unanswered $unanswered = null,
    ) {
        $this->said = $said;
        parent::__construct($this->sentence());
    }

    /**
     * That nothing answered a request, as the caller's client says `why`: what a caller that runs
     * a flow in its own way throws, so that it is told as the flows tell their own refusals.
     */
    public static function unanswered(Unanswered $why): self
    {
        return new self(Kind::Unanswered, unanswered: $why);
    }

    /** What went wrong, in `snake_case`: the name of the {@see ForgeError::reason()}, the same in every language. */
    public function kind(): string
    {
        return $this->reason->value;
    }

    /** What went wrong. */
    public function reason(): Kind
    {
        return $this->reason;
    }

    public function explain(Code $code): Problem
    {
        [$what, $means, $todo] = match ($this->reason) {
            Kind::BadUrl, Kind::BadRepository, Kind::BadName, Kind::BadPath, Kind::Empty, Kind::TooMany => [
                'The forge, the repository or what was asked of it is not written as the forge reads it.',
                self::UNASKED,
                'Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project\'s full path, give '
                    . 'each title, branch, tag and message, and each file by its path, once.',
            ],
            Kind::Conflict => [
                'The branch holds other than the write expected.',
                'Nothing was written.',
                'Read what the branch holds now, then write again against it.',
            ],
            Kind::NotAFile => [
                'What is at the path is not a file: a directory, a link or a submodule.',
                self::REFUSED,
                'Name the path of a file.',
            ],
            Kind::Missing => [
                'The repository, the branch or the commit the write names is not there.',
                'Nothing was written.',
                'Make the branch, or name one that is there.',
            ],
            Kind::NotAnEvent => [
                "The delivery's headers name no event of a forge this reads.",
                'Nothing of the delivery was read.',
                "Send the forge's webhook here with its own headers, and read it as the forge that sends it.",
            ],
            Kind::Unsupported => [
                "The forge's API cannot do what was asked.",
                self::UNASKED,
                'Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on '
                    . 'GitLab.',
            ],
            Kind::Unauthorized, Kind::Forbidden => [
                'The forge refuses the token, or what it may do.',
                self::REFUSED,
                'Give a token that may read or write the repository, with the scopes the forge asks for.',
            ],
            Kind::RateLimited => [
                "The forge's rate limit was reached.",
                self::REFUSED,
                'Wait until it resets, then ask again; with a token the limit is higher.',
            ],
            Kind::Elsewhere => [
                'The forge led to a page outside the API it was asked of.',
                self::REFUSED,
                'Name the API at the address the forge writes its own links with.',
            ],
            Kind::Unanswered => [
                'The forge did not answer.',
                'The request may or may not have reached it.',
                'Check that the forge can be reached from here, then try again.',
            ],
            Kind::Malformed, Kind::TooLong, Kind::BadLink, Kind::Answered => [
                "The forge's answer cannot be read.",
                self::REFUSED,
                'Try again later, and report the forge if it answers the same.',
            ],
        };

        return new Problem($code, $what, $means, $todo)->withDetail($this->getMessage());
    }

    /** The reason, then the status, the origin, the wait and what the forge said, where there are any. */
    private function sentence(): string
    {
        $says = $this->reason->says();
        if ($this->unanswered !== null) {
            return "{$says}: the forge {$this->unanswered->says()}";
        }
        if ($this->status !== null) {
            $says .= " ({$this->status})";
        }
        if ($this->origin !== null) {
            $says .= " at {$this->origin}";
        }
        if ($this->wait !== null) {
            $says .= '; it resets in ' . (int) floor($this->wait) . 's';
        }
        if ($this->said !== null) {
            $says .= ": {$this->said}";
        }

        return $says;
    }
}
