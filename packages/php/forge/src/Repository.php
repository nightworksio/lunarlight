<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Bytes\Lists;
use Lunarlight\Forge\Internal\Written;
use Lunarlight\Http\Percent;
use Lunarlight\Http\Request;
use SensitiveParameter;

/**
 * One repository, as its forge's API names it: `owner/name` on GitHub and Forgejo, a project's
 * full path such as `group/subgroup/name` or its number on GitLab.
 *
 * Every request its flows ask for is below it, with what its {@see Api} holds.
 */
final readonly class Repository
{
    /**
     * The most bytes of a repository's path read. GitLab's longest, a top group and twenty
     * subgroups each of 255 bytes, would be longer, and is not one anybody names.
     */
    public const int MOST_PATH = 1024;

    /** The most names a GitLab project's path holds: its top group, 20 subgroups and its own name. */
    public const int MOST_GITLAB_NAMES = 22;

    /** The most bytes of a tag, a branch or a commit read where it is named in a request. */
    public const int MOST_NAME = 1024;

    /**
     * The largest number of an issue, a pull request, a comment, a label or a GitLab project that
     * is read or asked for: 2^53 − 1, the largest whole number every language holds exactly, as
     * JavaScript's numbers hold none larger. No forge numbers anything past it.
     */
    public const int MOST_NUMBER = 9_007_199_254_740_991;

    /** What a GitLab merge request's title of a draft starts with, which is how one is opened as a draft. */
    private const string GITLAB_DRAFT = 'Draft: ';

    /** What a Forgejo pull request's title of a draft starts with, which is how one is opened as a draft. */
    private const string FORGEJO_DRAFT = 'WIP: ';

    /** @internal */
    public function __construct(
        private Api $api,
        #[SensitiveParameter]
        private string $path,
        #[SensitiveParameter]
        private string $url,
    ) {}

    /** The API it is asked through. */
    public function api(): Api
    {
        return $this->api;
    }

    /** The forge it is on. */
    public function forge(): Forge
    {
        return $this->api->forge();
    }

    /** Its path, as it was given. */
    public function path(): string
    {
        return $this->path;
    }

    /** The URL of its API, below which every request of it goes. */
    public function url(): string
    {
        return $this->url;
    }

    /**
     * The flow that lists the issues `which` names, the most recently changed first where the
     * forge orders them: GitHub and GitLab by when each last changed, Forgejo as it lists them, the
     * newest first. GitHub's and Forgejo's pull requests are left out.
     *
     * @return Listing<Issue>
     */
    public function issues(Which $which): Listing
    {
        $forge = $this->forge();
        $size = $this->api->readWithin()->pageOn($forge);
        $state = $which->state($forge);
        $tail = match ($forge) {
            Forge::GitHub => "/issues?state={$state}&sort=updated&direction=desc&per_page={$size}",
            Forge::GitLab => "/issues?state={$state}&order_by=updated_at&sort=desc&per_page={$size}",
            Forge::Forgejo => "/issues?state={$state}&type=issues&limit={$size}",
        };

        return new Listing(
            $this,
            $this->url . $tail,
            Issue::page(...),
            $forge === Forge::GitLab ? 'updated_after' : 'since',
        );
    }

    /**
     * The flow that reads the issue `number`: it, or null where there is none, or where the number
     * is a pull request's.
     *
     * @return Get<Issue>
     *
     * @throws ForgeError {@see Kind::BadName} where `number` is less than none or larger than
     *                    {@see Repository::MOST_NUMBER}
     */
    public function issue(int $number): Get
    {
        return new Get($this->forge(), $this->get('/issues/' . self::numbered($number)), Issue::one(...));
    }

    /**
     * The flow that opens `issue`, and reads it as it was opened.
     *
     * @return Create<Issue>
     *
     * @throws ForgeError {@see Kind::Empty} where its title is blank, and {@see Kind::Unsupported}
     *                    where it is labelled by name on Forgejo, whose API takes labels by their
     *                    ids, by id on GitHub or GitLab, whose APIs take them by name, or on GitLab
     *                    with a name holding `,`, which GitLab's list of names is parted by
     */
    public function openIssue(NewIssue $issue): Create
    {
        if (self::blank($issue->title)) {
            throw new ForgeError(Kind::Empty);
        }
        $forge = $this->forge();
        $body = ['title' => $issue->title];
        if ($issue->body !== null) {
            $body[$forge === Forge::GitLab ? 'description' : 'body'] = $issue->body;
        }
        if ($issue->labels !== []) {
            $body['labels'] = match (true) {
                $forge === Forge::GitHub => $issue->labels,
                $forge === Forge::GitLab
                    && !Lists::any(
                        $issue->labels,
                        static fn(#[SensitiveParameter] string $label): bool => str_contains($label, ','),
                    ) => implode(',', $issue->labels),
                default => throw new ForgeError(Kind::Unsupported),
            };
        }
        if ($issue->labelIds !== []) {
            if ($forge !== Forge::Forgejo) {
                throw new ForgeError(Kind::Unsupported);
            }
            array_map(self::numbered(...), $issue->labelIds);
            $body['labels'] = $issue->labelIds;
        }

        return new Create($forge, $this->send('/issues', $body), Issue::one(...));
    }

    /**
     * The flow that lists the pull requests `which` names, the most recently changed first.
     *
     * @return Listing<PullRequest>
     */
    public function pulls(Which $which): Listing
    {
        $forge = $this->forge();
        $size = $this->api->readWithin()->pageOn($forge);
        $state = $which->state($forge);
        $tail = match ($forge) {
            Forge::GitHub => "/pulls?state={$state}&sort=updated&direction=desc&per_page={$size}",
            Forge::GitLab => "/merge_requests?state={$state}&order_by=updated_at&sort=desc&per_page={$size}",
            Forge::Forgejo => "/pulls?state={$state}&sort=recentupdate&limit={$size}",
        };

        return new Listing($this, $this->url . $tail, PullRequest::page(...));
    }

    /**
     * The flow that reads the pull request `number`: it, or null where there is none.
     *
     * @return Get<PullRequest>
     *
     * @throws ForgeError {@see Kind::BadName} where `number` is less than none or larger than
     *                    {@see Repository::MOST_NUMBER}
     */
    public function pull(int $number): Get
    {
        $numbered = self::numbered($number);
        $tail = $this->forge() === Forge::GitLab ? "/merge_requests/{$numbered}" : "/pulls/{$numbered}";

        return new Get($this->forge(), $this->get($tail), PullRequest::one(...));
    }

    /**
     * The flow that opens `pull`, and reads it as it was opened.
     *
     * @return Create<PullRequest>
     *
     * @throws ForgeError {@see Kind::Empty} where its title or either branch is blank
     */
    public function openPull(NewPull $pull): Create
    {
        if (self::blank($pull->title) || self::blank($pull->head) || self::blank($pull->base)) {
            throw new ForgeError(Kind::Empty);
        }
        $forge = $this->forge();
        $title = match (true) {
            $pull->draft && $forge === Forge::GitLab => self::GITLAB_DRAFT . $pull->title,
            $pull->draft && $forge === Forge::Forgejo => self::FORGEJO_DRAFT . $pull->title,
            default => $pull->title,
        };
        $gitlab = $forge === Forge::GitLab;
        $body = [
            'title' => $title,
            $gitlab ? 'source_branch' : 'head' => $pull->head,
            $gitlab ? 'target_branch' : 'base' => $pull->base,
        ];
        if ($pull->body !== null) {
            $body[$gitlab ? 'description' : 'body'] = $pull->body;
        }
        if ($forge === Forge::GitHub) {
            $body['draft'] = $pull->draft;
        }

        return new Create($forge, $this->send($gitlab ? '/merge_requests' : '/pulls', $body), PullRequest::one(...));
    }

    /**
     * The flow that lists the commits reachable from `reference`, a branch, a tag or a commit, or
     * from the default branch where it names none, the newest first. On Forgejo, what each commit
     * changed is not asked for, which it would otherwise work out for every one.
     *
     * @return Listing<Commit>
     *
     * @throws ForgeError {@see Kind::BadName} where `reference` is empty or longer than is read
     */
    public function commits(#[SensitiveParameter] ?string $reference = null): Listing
    {
        $forge = $this->forge();
        $size = $this->api->readWithin()->pageOn($forge);
        $tail = match ($forge) {
            Forge::GitHub => "/commits?per_page={$size}",
            Forge::GitLab => "/repository/commits?per_page={$size}",
            Forge::Forgejo => "/commits?limit={$size}&stat=false&verification=false&files=false",
        };
        $listing = new Listing($this, $this->url . $tail, Commit::page(...));
        if ($reference === null) {
            return $listing;
        }

        return $listing->asking($forge === Forge::GitLab ? 'ref_name' : 'sha', self::queried($reference));
    }

    /**
     * The flow that reads the commit `sha`, or the one a branch or a tag names: it, or null where
     * there is none.
     *
     * @return Get<Commit>
     *
     * @throws ForgeError {@see Kind::BadName} where `sha` is empty, `.` or `..`, or longer than is read
     */
    public function commit(#[SensitiveParameter] string $sha): Get
    {
        $sha = self::segment($sha);
        $tail = match ($this->forge()) {
            Forge::GitHub => "/commits/{$sha}",
            Forge::GitLab => "/repository/commits/{$sha}",
            Forge::Forgejo => "/git/commits/{$sha}",
        };

        return new Get($this->forge(), $this->get($tail), Commit::one(...));
    }

    /**
     * The flow that lists the releases, the newest first. GitHub and Forgejo list drafts only to a
     * token that may push.
     *
     * @return Listing<Release>
     */
    public function releases(): Listing
    {
        $forge = $this->forge();
        $size = $this->api->readWithin()->pageOn($forge);

        return new Listing($this, "{$this->url}/releases?{$forge->sized()}={$size}", Release::page(...));
    }

    /**
     * The flow that reads the release of the tag `tag`: it, or null where there is none.
     *
     * @return Get<Release>
     *
     * @throws ForgeError {@see Kind::BadName} where `tag` is empty, `.` or `..`, or longer than is read
     */
    public function release(#[SensitiveParameter] string $tag): Get
    {
        $tag = self::segment($tag);
        $tail = $this->forge() === Forge::GitLab ? "/releases/{$tag}" : "/releases/tags/{$tag}";

        return new Get($this->forge(), $this->get($tail), Release::one(...));
    }

    /**
     * The flow that publishes `release`, and reads it as it was published.
     *
     * @return Create<Release>
     *
     * @throws ForgeError {@see Kind::Empty} where its tag is blank, and {@see Kind::Unsupported}
     *                    where it is a draft or a pre-release on GitLab, which has neither
     */
    public function publish(NewRelease $release): Create
    {
        if (self::blank($release->tag)) {
            throw new ForgeError(Kind::Empty);
        }
        $forge = $this->forge();
        $gitlab = $forge === Forge::GitLab;
        if ($gitlab && ($release->draft || $release->prerelease)) {
            throw new ForgeError(Kind::Unsupported);
        }
        $given = [
            'tag_name' => $release->tag,
            $gitlab ? 'ref' : 'target_commitish' => $release->target,
            'name' => $release->name,
            $gitlab ? 'description' : 'body' => $release->body,
        ];
        $body = [];
        foreach ($given as $field => $value) {
            if ($value !== null) {
                $body[$field] = $value;
            }
        }
        if (!$gitlab) {
            $body['draft'] = $release->draft;
            $body['prerelease'] = $release->prerelease;
        }

        return new Create($forge, $this->send('/releases', $body), Release::one(...));
    }

    /**
     * The flow that comments `text` on the issue `number`.
     *
     * @return Create<Comment>
     *
     * @throws ForgeError {@see Kind::Empty} where `text` is blank, and {@see Kind::BadName} where
     *                    `number` is less than none or larger than {@see Repository::MOST_NUMBER}
     */
    public function commentOnIssue(int $number, #[SensitiveParameter] string $text): Create
    {
        return $this->comment('/issues/' . self::numbered($number) . '/notes', $number, $text);
    }

    /**
     * The flow that comments `text` on the pull request `number`: on GitHub and Forgejo as on an
     * issue, which shares its numbers, and on GitLab as a note on the merge request.
     *
     * @return Create<Comment>
     *
     * @throws ForgeError {@see Kind::Empty} where `text` is blank, and {@see Kind::BadName} where
     *                    `number` is less than none or larger than {@see Repository::MOST_NUMBER}
     */
    public function commentOnPull(int $number, #[SensitiveParameter] string $text): Create
    {
        return $this->comment('/merge_requests/' . self::numbered($number) . '/notes', $number, $text);
    }

    /**
     * The flow that comments `text` at `notes` on GitLab, and on the issue `number` elsewhere.
     *
     * @return Create<Comment>
     */
    private function comment(
        #[SensitiveParameter]
        string $notes,
        int $number,
        #[SensitiveParameter]
        string $text,
    ): Create {
        if (self::blank($text)) {
            throw new ForgeError(Kind::Empty);
        }
        $tail = $this->forge() === Forge::GitLab ? $notes : "/issues/{$number}/comments";

        return new Create($this->forge(), $this->send($tail, ['body' => $text]), Comment::one(...));
    }

    /** A request reading `tail` below it. */
    private function get(#[SensitiveParameter] string $tail): Request
    {
        return $this->api->request('GET', $this->url . $tail);
    }

    /**
     * A request posting `body` as JSON to `tail` below it.
     *
     * @param array<string, string|int|bool|list<string>|list<int>> $body
     */
    private function send(#[SensitiveParameter] string $tail, #[SensitiveParameter] array $body): Request
    {
        return $this->api->request('POST', $this->url . $tail, Written::object($body));
    }

    /**
     * `number`, an issue's, a pull request's or a label's, as a path writes it.
     *
     * @throws ForgeError {@see Kind::BadName} where it is less than none, which nothing is
     *                    numbered, or larger than {@see Repository::MOST_NUMBER}
     */
    private static function numbered(int $number): string
    {
        return $number < 0 || $number > self::MOST_NUMBER ? throw new ForgeError(Kind::BadName) : (string) $number;
    }

    /** Whether `text` holds nothing but white space. */
    private static function blank(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/\P{White_Space}/u', $text) === 0;
    }

    /**
     * `name`, a tag, a branch or a commit, as one segment of a path.
     *
     * @throws ForgeError {@see Kind::BadName} where it is empty, `.` or `..`, or longer than
     *                    {@see Repository::MOST_NAME}
     */
    private static function segment(#[SensitiveParameter] string $name): string
    {
        if (\in_array($name, ['', '.', '..'], true) || \strlen($name) > self::MOST_NAME) {
            throw new ForgeError(Kind::BadName);
        }

        return Percent::encode($name);
    }

    /**
     * `name`, a branch or a commit, as a value of a form's query: a space as `+`, and every byte but
     * a letter, a digit and `*-._` escaped.
     *
     * @throws ForgeError {@see Kind::BadName} where it is empty or longer than {@see Repository::MOST_NAME}
     */
    private static function queried(#[SensitiveParameter] string $name): string
    {
        if ($name === '' || \strlen($name) > self::MOST_NAME) {
            throw new ForgeError(Kind::BadName);
        }

        return Percent::form($name);
    }
}
