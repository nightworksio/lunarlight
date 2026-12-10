<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What a pull request event did, as every forge's actions are read into one, by its name in every language. */
enum PullAction: string
{
    /** Opened it: `opened`, and GitLab's `open`. */
    case Opened = 'opened';
    /** Reopened it: `reopened`, and GitLab's `reopen`. */
    case Reopened = 'reopened';
    /**
     * Pushed commits to the branch it brings: GitHub's `synchronize`, Forgejo's and Gitea's
     * `synchronized`, and GitLab's `update` that names the head it had before.
     */
    case Pushed = 'pushed';
    /** Closed it without merging it: `closed` of one not merged, and GitLab's `close`. */
    case Closed = 'closed';
    /** Merged it: `closed` of one merged, and GitLab's `merge`. */
    case Merged = 'merged';
    /**
     * Anything else, such as an edit, a label or a review asked for, which the event's
     * {@see PullEvent::said()} names.
     */
    case Other = 'other';

    /**
     * The action GitHub, Forgejo or Gitea name `said`, of `pull` as it is after it.
     *
     * @internal
     */
    public static function hub(
        Forge $forge,
        #[SensitiveParameter]
        string $said,
        PullRequest $pull,
    ): self {
        return match ($said) {
            'opened' => self::Opened,
            'reopened' => self::Reopened,
            'closed' => $pull->state() === State::Merged ? self::Merged : self::Closed,
            $forge === Forge::GitHub ? 'synchronize' : 'synchronized' => self::Pushed,
            default => self::Other,
        };
    }

    /**
     * The action GitLab names `said`, an update naming the head it had before where `pushed`.
     *
     * @internal
     */
    public static function lab(
        #[SensitiveParameter]
        string $said,
        bool $pushed,
    ): self {
        return match ($said) {
            'open' => self::Opened,
            'reopen' => self::Reopened,
            'update' => $pushed ? self::Pushed : self::Other,
            'close' => self::Closed,
            'merge' => self::Merged,
            default => self::Other,
        };
    }
}
