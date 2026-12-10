<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use SensitiveParameter;

/**
 * A webhook delivery, as its headers name it: the forge that sent it and its event.
 *
 * Whether it came from the forge is not told here: that is the webhook package's to verify, by the
 * forge's scheme and key, and a delivery is read only once it is verified. Its forge chooses the
 * scheme, `github` for GitHub, `gitlab` for GitLab, and `forgejo_gitea` for Forgejo and Gitea, and
 * the headers are the ones the verifier is handed:
 *
 * ```php
 * $delivery = Delivery::fromHeaders($headers);
 * $verifier->verify($headers, $body); // the verifier of the scheme $delivery->forge() names
 * $event = $delivery->read($body);
 * ```
 */
final readonly class Delivery
{
    /**
     * The headers a delivery's event is named in, in the order they are read, each with the forge
     * that sends it. Forgejo sends Gitea's header beside its own, and both send GitHub's as well, so
     * the one only Forgejo sends is read first and GitHub's, which the others copy, last.
     */
    private const array NAMED = [
        ['x-forgejo-event', Forge::Forgejo],
        ['x-gitea-event', Forge::Forgejo],
        ['x-gitlab-event', Forge::GitLab],
        ['x-github-event', Forge::GitHub],
    ];

    private EventKind $kind;

    private function __construct(private Forge $forge, private string $name)
    {
        $this->kind = EventKind::named($forge, $name);
    }

    /**
     * The delivery `headers` name: by the first of `X-Forgejo-Event`, `X-Gitea-Event`,
     * `X-Gitlab-Event` and `X-GitHub-Event` they carry with a value, in any case. Forgejo sends the
     * first two and GitHub's, and Gitea the second and GitHub's, so each is told by the one only it
     * sends; Gitea is read as Forgejo. Where a header is sent twice, its first value is read.
     *
     * @param array<array<?string>|string> $headers each header's value, or its values, by its name
     *
     * @throws ForgeError {@see Kind::NotAnEvent} where they carry none of them
     */
    public static function fromHeaders(
        #[SensitiveParameter]
        array $headers,
    ): self {
        return self::named($headers, self::NAMED);
    }

    /**
     * The delivery `headers` name, read as `forge`'s alone: by its own header, and on Forgejo by
     * `X-Forgejo-Event` or else `X-Gitea-Event`.
     *
     * @param array<array<?string>|string> $headers each header's value, or its values, by its name
     *
     * @throws ForgeError {@see Kind::NotAnEvent} where they carry none of them
     */
    public static function fromForge(
        Forge $forge,
        #[SensitiveParameter]
        array $headers,
    ): self {
        $named = [];
        foreach (self::NAMED as $header) {
            if ($header[1] === $forge) {
                $named[] = $header;
            }
        }

        return self::named($headers, $named);
    }

    /**
     * The delivery the first of `named` that `headers` carry with a value names.
     *
     * @param array<array<?string>|string> $headers
     * @param list<array{string, Forge}> $named
     */
    private static function named(
        #[SensitiveParameter]
        array $headers,
        #[SensitiveParameter]
        array $named,
    ): self {
        foreach ($named as [$header, $forge]) {
            $name = self::first($headers, $header);
            if ($name !== null && $name !== '') {
                return new self($forge, $name);
            }
        }

        throw new ForgeError(Kind::NotAnEvent);
    }

    /**
     * The first value of the header `wanted`, in lower case, that `headers` carry, in any case.
     *
     * @param array<array<?string>|string> $headers
     */
    private static function first(
        #[SensitiveParameter]
        array $headers,
        #[SensitiveParameter]
        string $wanted,
    ): ?string {
        foreach ($headers as $name => $value) {
            if (strtolower((string) $name) === $wanted) {
                return \is_array($value) ? (array_values($value)[0] ?? null) : $value;
            }
        }

        return null;
    }

    /** The forge that sent it, by the header that named its event. */
    public function forge(): Forge
    {
        return $this->forge;
    }

    /** Its event's name, as the forge wrote it: `push`, `Tag Push Hook`, `workflow_run_success`. */
    public function name(): string
    {
        return $this->name;
    }

    /** Which of the events read here it is. */
    public function kind(): EventKind
    {
        return $this->kind;
    }

    /**
     * Its `body` read as its event, within `limits`, or those of {@see EventLimits} where it is
     * left out: null, its body unread, where it is of no kind read here.
     *
     * @throws ForgeError {@see Kind::TooLong} where the body is longer than `limits` reads, and
     *                    {@see Kind::Malformed} where it is not the JSON its event is
     */
    public function read(
        #[SensitiveParameter]
        string $body,
        ?EventLimits $limits = null,
    ): Push|ReleaseEvent|PullEvent|WorkflowRun|null {
        if ($this->kind === EventKind::Other) {
            return null;
        }
        $limits ??= new EventLimits();
        if (\strlen($body) > $limits->mostBytes()) {
            throw new ForgeError(Kind::TooLong);
        }
        $node = Read::root($body);

        return match ($this->kind) {
            EventKind::Push => Push::read($this->forge, $node, $limits),
            EventKind::Release => ReleaseEvent::read($this->forge, $node),
            EventKind::PullRequest => PullEvent::read($this->forge, $node),
            default => WorkflowRun::read($this->forge, $this->name, $node),
        };
    }
}
