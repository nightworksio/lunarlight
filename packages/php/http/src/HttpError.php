<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Lists;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use RuntimeException;
use SensitiveParameter;

/**
 * Nothing answered a request, as the Rust crate's `HttpError` says it: never a status code, which
 * is an answer.
 *
 * A client's account of a failure quotes the URL it failed on, so the URL and the account are kept
 * with every credential in them withheld, as they are made, and nothing else is kept.
 */
final class HttpError extends RuntimeException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** The URL that was tried, without its credentials. */
    public readonly string $url;

    /** The client's own account of why, without any credential it quoted. */
    public readonly string $reason;

    /**
     * The request to `url` went unanswered, as `unanswered` says, for the `reason` the client gives,
     * after `attempts` in all. Each secret of a {@see SecretText} URL is taken out of the URL, and
     * out of the reason as the URL spells it, as a client's account quotes the URL it failed on; a
     * plain one is held to the withholder alone, which catches a credential only where it stands
     * where one does.
     */
    public function __construct(
        public readonly Unanswered $unanswered,
        #[SensitiveParameter]
        SecretText|string $url,
        #[SensitiveParameter]
        string $reason,
        /** How many times it was tried, the first included. */
        public readonly int $attempts = 1,
    ) {
        $withholder = Withholder::standard();
        $held = \is_string($url) ? SecretText::of($url) : $url;
        // Each secret as `[REDACTED]` and none by its name, which `redacted()` would write: a name
        // such as `API_TOKEN` standing in a path reads as announcing the segment after it, and the
        // withholder would take that too.
        $shown = implode('', Lists::map(
            static fn(
                #[SensitiveParameter]
                string|Secret $segment,
            ): string => \is_string($segment) ? $segment : Secret::REDACTED,
            $held->segments(),
        ));
        $this->kind = $unanswered->value;
        $this->url = $withholder->withoutCredentials($shown);
        $this->reason = $withholder->withheldText(self::withoutSecrets($held, $reason));
        parent::__construct("{$this->url} {$unanswered->says()}: {$this->reason}");
    }

    /** The same failure, after `attempts` in all: for what asks again before it gives up. */
    public function after(int $attempts): self
    {
        return new self($this->unanswered, $this->url, $this->reason, $attempts);
    }

    /** Whether a connection was made before it failed, as {@see Unanswered::connected()} says. */
    public function connected(): bool
    {
        return $this->unanswered->connected();
    }

    /**
     * `text` with every secret `url` holds redacted, the longest first: a secret that holds another
     * is taken out whole, and not left in pieces around the shorter one.
     */
    private static function withoutSecrets(SecretText $url, #[SensitiveParameter] string $text): string
    {
        $values = [];
        foreach ($url->segments() as $segment) {
            if ($segment instanceof Secret && $segment->expose() !== '') {
                $values[] = $segment->expose();
            }
        }
        $values = Lists::sorted($values, static fn(
            #[SensitiveParameter]
            string $one,
            #[SensitiveParameter]
            string $other,
        ): int => \strlen($other) <=> \strlen($one));

        return str_replace($values, Secret::REDACTED, $text);
    }
}
