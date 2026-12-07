<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** A forge whose API is asked, by its name in lower case. */
enum Forge: string
{
    /** GitHub, a GitHub Enterprise Server or a GHE.com tenant. */
    case GitHub = 'github';
    /** GitLab.com, or a self-managed GitLab. */
    case GitLab = 'gitlab';
    /** Forgejo, such as Codeberg, or Gitea, whose API is the same for what is asked here. */
    case Forgejo = 'forgejo';

    /** Its name, in lower case: `github`, `gitlab` or `forgejo`. */
    public function name(): string
    {
        return $this->value;
    }

    /** The forge `name` names, as {@see Forge::name()} writes it. */
    public static function named(string $name): ?self
    {
        return self::tryFrom($name);
    }

    /** The API of its public instance. */
    public function publicApi(): string
    {
        return match ($this) {
            self::GitHub => Api::GITHUB_API,
            self::GitLab => Api::GITLAB_API,
            self::Forgejo => Api::CODEBERG_API,
        };
    }

    /** How many items a page asks for where the caller sets no other. */
    public function page(): int
    {
        return $this === self::Forgejo ? Api::FORGEJO_PAGE : Api::MOST_PAGE;
    }

    /** The query parameter that sizes a page. */
    public function sized(): string
    {
        return $this === self::Forgejo ? 'limit' : 'per_page';
    }
}
