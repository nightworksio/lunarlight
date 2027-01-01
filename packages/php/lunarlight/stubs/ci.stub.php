<?php

// The classes ext-lunarlight registers for `ci`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Ci\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ci {
    use InvalidArgumentException;
    use Lunarlight\Http\BaseFault;
    use Lunarlight\Http\HttpError;
    use Lunarlight\Http\Request;
    use Lunarlight\Http\Response;
    use Lunarlight\Json\Limits;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * A CI whose jobs' variables are read, by the name every language spells it with, in the order
     * they are told apart.
     */
    enum Ci: string
    {
        /** Forgejo Actions. */
        case ForgejoActions = 'forgejo_actions';

        /** Gitea Actions. */
        case GiteaActions = 'gitea_actions';

        /** GitHub Actions. */
        case GithubActions = 'github_actions';

        /** GitLab CI. */
        case Gitlab = 'gitlab_ci';

        /** Buildkite. */
        case Buildkite = 'buildkite';

        /** `CircleCI`. */
        case Circleci = 'circleci';

        /** Azure Pipelines. */
        case AzurePipelines = 'azure_pipelines';

        /** Bitbucket Pipelines. */
        case BitbucketPipelines = 'bitbucket_pipelines';

        /** Jenkins. */
        case Jenkins = 'jenkins';
    }

    /** Why the run's ID token is not had, by the name each has in every language. */
    enum IdTokenReason: string
    {
        /** No CI known here runs this job. */
        case NoCi = 'no_ci';

        /** The CI hands a job no ID token in a way that is read. */
        case Unsupported = 'unsupported';

        /**
         * The CI leaves a name to the job, and none is given: the variable that holds the token, or
         * the service connection it is for.
         */
        case Unnamed = 'unnamed';

        /** No variable that holds the token is set. */
        case NotSet = 'not_set';

        /** The CI hands this job no request for a token. */
        case NotGranted = 'not_granted';

        /** The token a request is sent with cannot be written in a header. */
        case BadToken = 'bad_token';

        /** The address for ID tokens is refused, as `$fault` says. */
        case Address = 'address';

        /** The CI answered with a status that is no success. */
        case Refused = 'refused';

        /** The CI answered with more than is read. */
        case TooLong = 'too_long';

        /** The CI answered with no token. */
        case Unanswered = 'unanswered';

        /** The token is no JWT of a length that is read. */
        case Unreadable = 'unreadable';

        /** The token is not meant for the audience asked. */
        case Audience = 'audience';

        /** Nothing answered the request. */
        case Unreachable = 'unreachable';
    }

    /**
     * Why the run's ID token is not had. It holds no token and no address: a variable is named, and
     * never its value.
     */
    final class IdTokenError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly IdTokenReason $reason;

        /** The CI the job runs in, where it is known. */
        public readonly ?Ci $ci;

        /** The status the CI answered with, where it refused. */
        public readonly ?int $status;

        /** The most bytes of an answer too long that were read. */
        public readonly ?int $most;

        /** What is wrong with the address for ID tokens, where that is why. */
        public readonly ?BaseFault $fault;

        private function __construct()
        {
        }

        /** What the CI said of its refusal, with anything that reads as a credential withheld. */
        public function answered(): ?string
        {
        }

        /** What is wrong. */
        public function reason(): IdTokenReason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This error, explained, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /** What a job asks of its ID token, each part left out where its CI needs none. */
    final class Ask
    {
        /** Whom the token is meant for. */
        public readonly ?string $audience;

        /** The name of the variable that holds it. */
        public readonly ?string $variable;

        /** The service connection it is made for. */
        public readonly ?string $serviceConnection;

        /**
         * The token meant for `audience`; read from `variable`, where the job names one itself, as
         * GitLab CI's `id_tokens` does; made for `serviceConnection`, on Azure Pipelines.
         */
        public function __construct(
            ?string $audience = null,
            ?string $variable = null,
            ?string $serviceConnection = null,
        ) {
        }
    }

    /**
     * The run's own OIDC ID token, by which a job proves to a cloud who it is with no secret stored
     * for it. Of static methods alone.
     */
    final class IdToken
    {
        /** The most bytes of a token that are read. */
        public const int MOST_BYTES = 16_384;

        private function __construct()
        {
        }

        /**
         * The token `variables` hold, a `Secret`, or the `Asking` that asks the CI for it.
         * `variables` are the job's, as `getenv()` answers them.
         *
         * @param array<array-key, string> $variables
         * @throws IdTokenError where the CI hands the job no token, or one that is not for the
         *                      audience asked
         * @throws TypeError where a variable is no text
         */
        public static function find(#[SensitiveParameter] array $variables, ?Ask $ask = null): Secret|Asking
        {
        }

        /**
         * The CI that runs the job whose variables are `variables`, as `getenv()` answers them, or
         * nothing where it is none known here.
         *
         * @param array<array-key, string> $variables
         * @throws TypeError where a variable is no text
         */
        public static function detect(#[SensitiveParameter] array $variables): ?Ci
        {
        }
    }

    /**
     * The request for the run's ID token, and how its answer is read. A dump shows the CI alone:
     * the address and the token it is asked with are `Secret`s of its request.
     */
    final class Asking
    {
        /** The CI it asks. */
        public readonly Ci $ci;

        private function __construct()
        {
        }

        /**
         * The request GitHub Actions answers, for a caller that holds its address `url` and its
         * request token `token` itself.
         *
         * @throws IdTokenError where the address or the token is refused
         * @throws ValueError where either is no text
         */
        public static function github(Secret $url, Secret $token, ?Ask $ask = null): self
        {
        }

        /** The request, for the application's client to send. */
        public function request(): Request
        {
        }

        /**
         * The token `response`, the CI's answer to the request, holds.
         *
         * @throws IdTokenError where the CI refused, or answered with no token, one that cannot be
         *                      read or one not for the audience asked
         */
        public function read(Response $response): Secret
        {
        }

        /**
         * The `IdTokenError` of a request nothing answered, with `error`, what the client said of
         * it, before it.
         */
        public function unanswered(HttpError $error): IdTokenError
        {
        }
    }

    /** How loud an annotation is. */
    enum Level: string
    {
        /** Worth knowing, and no fault. */
        case Notice = 'notice';

        /** A warning. */
        case Warning = 'warning';

        /** An error. */
        case Error = 'error';
    }

    /** Why a step's output cannot be written. */
    enum OutputFault: string
    {
        /**
         * The name is empty, or holds a line break, `=` or `<`, each of which the runner reads as
         * the end of a name.
         */
        case Name = 'name';

        /** The delimiter is empty, holds a line break, or is in the name. */
        case Delimiter = 'delimiter';

        /** The delimiter is in the value, which would end it there. */
        case DelimiterInValue = 'delimiter_in_value';
    }

    /**
     * A step's output that cannot be written: why, in the words every language gives it, and
     * nothing of its value.
     */
    final class OutputError extends InvalidArgumentException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly OutputFault $reason;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): OutputFault
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /** This refusal, explained as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * What a job writes to its log without a runner reading a command in it, and the commands it
     * means. Of static methods alone.
     */
    final class Log
    {
        private function __construct()
        {
        }

        /**
         * The commands that mask `secret` in the log, each a `Secret`: the whole of it, and each of
         * its lines that holds more than white space, as a runner masks line by line.
         *
         * @return list<Secret>
         *
         * @throws ValueError where `secret` is no UTF-8, which no runner masks
         */
        public static function masks(Secret $secret): array
        {
        }

        /**
         * What a step appends to its output file to set `name` to `value`, with `delimiter` around a
         * value of several lines.
         *
         * @throws OutputError where the name or the delimiter cannot be written, or the delimiter is
         *                     in the value
         */
        public static function output(string $name, #[SensitiveParameter] string $value, string $delimiter): string
        {
        }

        /**
         * A step's summary: `head`, then as many of `sections` as fit within `within` bytes, a step's
         * own limit where it is left out, in their order, and `leftOut` where any is left out, in
         * which `{limit}`, `{left}` and `{total}` stand for the most bytes, the sections left out and
         * the sections handed.
         *
         * @param list<string> $sections
         *
         * @throws ValueError where `within` is below 0
         */
        public static function summary(string $head, array $sections, string $leftOut, ?int $within = null): string
        {
        }

        /**
         * The JSON `text` on one line of a log, in which no runner reads a command and whatever
         * reads it as JSON reads what the text said, or nothing where it is no JSON within
         * `limits`, `Lunarlight\Json\Limits`' own where they are left out.
         */
        public static function inertJson(#[SensitiveParameter] string $text, ?Limits $limits = null): ?string
        {
        }
    }

    /**
     * One line of a log written to in pieces: each piece as a runner reads no command in it that
     * the line did not start, the line it leaves open remembered.
     */
    final class LogLine
    {
        /** A line with nothing written to it. */
        public function __construct()
        {
        }

        /**
         * `text` as it is written to the line, where `ended` says that a line break is written
         * after it, which the caller writes.
         */
        public function written(#[SensitiveParameter] string $text, bool $ended): string
        {
        }

        /** @return array{} what a dump shows: nothing of what the line holds */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * The command that annotates a step with a message at a level, with the title and the place in
     * a file it is given. Each setting answers a new annotation.
     */
    final class Annotation
    {
        /** `message` at `level`, with no title and in no file. */
        public function __construct(Level $level, string $message)
        {
        }

        /** This annotation, under `title`. */
        public function title(string $title): self
        {
        }

        /** This annotation, of the file at `path`. */
        public function file(string $path): self
        {
        }

        /**
         * This annotation, from line `line`, the first being 1.
         *
         * @throws ValueError where it is below 0
         */
        public function line(int $line): self
        {
        }

        /**
         * This annotation, to line `line`.
         *
         * @throws ValueError where it is below 0
         */
        public function endLine(int $line): self
        {
        }

        /**
         * This annotation, from column `column`, the first being 1.
         *
         * @throws ValueError where it is below 0
         */
        public function column(int $column): self
        {
        }

        /**
         * This annotation, to column `column`.
         *
         * @throws ValueError where it is below 0
         */
        public function endColumn(int $column): self
        {
        }

        /**
         * The command, one line without its end. Every text is escaped, so nothing in it ends the
         * command or starts another.
         */
        public function __toString(): string
        {
        }
    }
}
