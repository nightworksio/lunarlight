<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\Percent;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Request;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * A forge's API: which forge, where it answers, the token its requests carry, who they say asks,
 * and what of each answer is read. Each method that changes one answers a new API.
 *
 * A dump of it shows no token.
 */
final readonly class Api
{
    /**
     * GitHub's own REST API. A GitHub Enterprise Server's is at `https://<host>/api/v3`, and a
     * GHE.com tenant's at `https://api.<tenant>.ghe.com`.
     */
    public const string GITHUB_API = 'https://api.github.com';

    /**
     * GitLab.com's REST API. A self-managed GitLab's is at `https://<host>/api/v4`, under any
     * relative root it is served at.
     */
    public const string GITLAB_API = 'https://gitlab.com/api/v4';

    /**
     * Codeberg's API, the Forgejo most projects are on. Another Forgejo's, or a Gitea's, is at
     * `https://<host>/api/v1`.
     */
    public const string CODEBERG_API = 'https://codeberg.org/api/v1';

    /**
     * The version of GitHub's REST API the requests are written against, which each names, so that
     * GitHub answers them as that version does.
     */
    public const string GITHUB_VERSION = '2022-11-28';

    /** The media type GitHub's REST API answers JSON in. */
    public const string GITHUB_MEDIA = 'application/vnd.github+json';

    /**
     * Who asks, where the caller names no one: GitHub refuses a request that does not say, and the
     * others can only complain to a sender they can name.
     */
    public const string AGENT = 'lunarlight-forge';

    /** The most items a page asks for: GitHub and GitLab list no more. */
    public const int MOST_PAGE = 100;

    /**
     * How many items a page of Forgejo's asks for, where the caller sets no other: Forgejo and
     * Gitea list at most 50 unless their operator raised it.
     */
    public const int FORGEJO_PAGE = 50;

    /** The most items a listing reads, where the caller sets no other. */
    public const int MOST_ITEMS = 1_000;

    /**
     * The most pages a listing reads, where the caller sets no other. A page of issues on GitHub
     * may hold nothing but pull requests, which are left out, so the items alone do not bound the
     * pages.
     */
    public const int MOST_PAGES = 100;

    /**
     * The most bytes of an answer read, where the caller sets no other. A page of a hundred pull
     * requests runs to a megabyte or two.
     */
    public const int MOST_ANSWER_BYTES = 8 << 20;

    /** The JSON the forges other than GitHub answer in, and every body is sent as. */
    private const string JSON = 'application/json';

    private function __construct(
        private Forge $forge,
        #[SensitiveParameter]
        private string $base,
        private ?Token $access = null,
        #[SensitiveParameter]
        private string $agent = self::AGENT,
        private Limits $limits = new Limits(),
    ) {}

    /** GitHub's own API. */
    public static function github(): self
    {
        return new self(Forge::GitHub, self::GITHUB_API);
    }

    /** GitLab.com's API. */
    public static function gitlab(): self
    {
        return new self(Forge::GitLab, self::GITLAB_API);
    }

    /** Codeberg's API. */
    public static function codeberg(): self
    {
        return new self(Forge::Forgejo, self::CODEBERG_API);
    }

    /**
     * The API of `forge` at `base`: a GitHub Enterprise Server's `https://ghe.example/api/v3`, a
     * self-managed GitLab's `https://git.example/api/v4`, a Forgejo's
     * `https://git.example/api/v1`.
     *
     * The base is kept as written, but for a `/` at its end, so a request goes to the host as the
     * caller spelled it.
     *
     * @throws ForgeError {@see Kind::BadUrl} where `base` is not an `https` URL of a host, or has a
     *                    login, a query or a fragment, as `lunarlight-http`'s {@see Base} reads
     *                    one: a token goes with every request, and over plain HTTP anyone between
     *                    would read it
     */
    public static function at(Forge $forge, #[SensitiveParameter] string $base): self
    {
        return self::reached($forge, $base, Plain::Refused);
    }

    /**
     * The API of `forge` at `base`, which may be plain `http` to any host: for a forge reached
     * over a network the caller trusts that serves no TLS, such as one a test starts or one on a
     * private network beside it. Its token crosses that network as it was given, to be read by
     * whoever is on the way.
     *
     * @throws ForgeError as {@see Api::at()} refuses, but for plain `http`
     */
    public static function atAllowingHttp(Forge $forge, #[SensitiveParameter] string $base): self
    {
        return self::reached($forge, $base, Plain::Allowed);
    }

    /** The same API, each request carrying `token`. */
    public function token(Token $token): self
    {
        return new self($this->forge, $this->base, $token, $this->agent, $this->limits);
    }

    /** The same API, each request saying it is sent by `agent`, in place of {@see Api::AGENT}. */
    public function identified(#[SensitiveParameter] string $agent): self
    {
        return new self($this->forge, $this->base, $this->access, $agent, $this->limits);
    }

    /** The same API, read within `limits`. */
    public function limits(Limits $limits): self
    {
        return new self($this->forge, $this->base, $this->access, $this->agent, $limits);
    }

    /** The forge. */
    public function forge(): Forge
    {
        return $this->forge;
    }

    /** Where it answers, with no `/` at the end: every request goes below it. */
    public function base(): string
    {
        return $this->base;
    }

    /** The limits it is read within. */
    public function readWithin(): Limits
    {
        return $this->limits;
    }

    /**
     * The repository `path` names: `owner/name` on GitHub and Forgejo, a project's full path such
     * as `group/subgroup/name` on GitLab.
     *
     * Each of its names is written in the URL as one segment, every byte but a letter, a digit
     * and `-._~` escaped, so no name reaches another path of the API; GitLab's is written as one
     * segment whole, `/` escaped too, as GitLab names a project by its path.
     *
     * @throws ForgeError {@see Kind::BadRepository} where `path` is longer than
     *                    {@see Repository::MOST_PATH}, holds a name that is empty, `.` or `..`,
     *                    or holds other than two names, or on GitLab two to
     *                    {@see Repository::MOST_GITLAB_NAMES}
     */
    public function repository(#[SensitiveParameter] string $path): Repository
    {
        // The length is asked first, so a path of millions of slashes is never cut into its names.
        if (\strlen($path) > Repository::MOST_PATH) {
            throw new ForgeError(Kind::BadRepository);
        }
        $names = explode('/', $path);
        $counted = $this->forge === Forge::GitLab
            ? \count($names) >= 2 && \count($names) <= Repository::MOST_GITLAB_NAMES
            : \count($names) === 2;
        $named = array_all($names, static fn(string $name): bool => !\in_array($name, ['', '.', '..'], true));
        if (!$counted || !$named) {
            throw new ForgeError(Kind::BadRepository);
        }
        $url = $this->forge === Forge::GitLab
            ? "{$this->base}/projects/" . Percent::encode($path)
            : "{$this->base}/repos/" . implode('/', array_map(Percent::encode(...), $names));

        return new Repository($this, $path, $url);
    }

    /**
     * The GitLab project numbered `id`, as GitLab names a project by its number as well as by its
     * path: a number stays the same where a project is renamed or moved to another group, and is
     * what a CI job is handed, as `CI_PROJECT_ID`. Its {@see Repository::path()} is the number,
     * written in decimal.
     *
     * @throws ForgeError {@see Kind::Unsupported} on GitHub and Forgejo, whose repositories are
     *                    asked by their owner and name, and {@see Kind::BadRepository} where `id`
     *                    is less than none, which no project is numbered, or larger than
     *                    {@see Repository::MOST_NUMBER}
     */
    public function project(int $id): Repository
    {
        if ($this->forge !== Forge::GitLab) {
            throw new ForgeError(Kind::Unsupported);
        }
        if ($id < 0 || $id > Repository::MOST_NUMBER) {
            throw new ForgeError(Kind::BadRepository);
        }

        return new Repository($this, (string) $id, "{$this->base}/projects/{$id}");
    }

    /**
     * A request with `method` to `url`, with the headers the forge reads and the token, and `body`
     * where it has one: a {@see Secret} where it holds what a file holds, so that it is shown by its
     * length alone.
     *
     * @param 'GET'|'POST'|'PUT'|'PATCH'|'DELETE' $method
     *
     * @internal
     */
    public function request(
        #[SensitiveParameter]
        string $method,
        #[SensitiveParameter]
        string $url,
        #[SensitiveParameter]
        string|Secret|null $body = null,
    ): Request {
        $headers = $this->forge === Forge::GitHub
            ? [
                ['Accept', SecretText::of(self::GITHUB_MEDIA)],
                ['X-GitHub-Api-Version', SecretText::of(self::GITHUB_VERSION)],
            ]
            : [['Accept', SecretText::of(self::JSON)]];
        $headers[] = ['User-Agent', SecretText::of($this->agent)];
        if ($this->access !== null) {
            $headers[] = match (true) {
                $this->access->job
                    && $this->forge === Forge::GitLab => ['JOB-TOKEN', SecretText::of($this->access->secret)],
                $this->forge === Forge::Forgejo => [
                    'Authorization',
                    SecretText::of('token ')->thenSecret($this->access->secret),
                ],
                default => ['Authorization', SecretText::of('Bearer ')->thenSecret($this->access->secret)],
            };
        }
        if ($body !== null) {
            $headers[] = ['Content-Type', SecretText::of(self::JSON)];
        }

        return new Request($method, $url, $headers, $body, $this->limits->mostAnswer());
    }

    /** @return array{forge: string, base: string, token: string, agent: string} */
    public function __debugInfo(): array
    {
        return [
            'forge' => $this->forge->value,
            'base' => $this->base,
            'token' => $this->access === null
                ? 'none'
                : ($this->access->job ? 'job' : 'access') . ' ' . $this->access->secret->redacted(),
            'agent' => $this->agent,
        ];
    }

    private static function reached(Forge $forge, #[SensitiveParameter] string $base, Plain $plain): self
    {
        try {
            $read = Base::new($base, $plain);
        } catch (BaseError) {
            throw new ForgeError(Kind::BadUrl);
        }

        return new self($forge, rtrim($read->asStr(), '/'));
    }
}
