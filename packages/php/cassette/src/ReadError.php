<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use RuntimeException;
use SensitiveParameter;

/**
 * Why a cassette could not be read.
 *
 * It says where, and never quotes the file: what does not belong in a cassette may be a
 * credential.
 */
final class ReadError extends RuntimeException
{
    private function __construct(
        /** The kind of the error, the same in every language: `too_long`, `not_json`, `version` or `invalid`. */
        public readonly string $kind,
        string $message,
        /** Where it is not what the schema says, as a path: `exchanges[0].request.url`. */
        #[SensitiveParameter]
        public readonly ?string $at = null,
        /** What it has to be. */
        #[SensitiveParameter]
        public readonly ?string $wanted = null,
        /**
         * The version a file of another version says it is, where that is a whole number. A file
         * of a later version is told apart from one that is no cassette at all.
         */
        public readonly ?int $found = null,
        /**
         * Where a name of the format is misspelt, the one it most likely meant. It is one of the
         * format's own names, so it quotes nothing of the file.
         */
        public readonly ?string $meant = null,
    ) {
        parent::__construct($message);
    }

    /** The file is longer than its limits let a file be: `limit` bytes. */
    public static function tooLong(int $limit): self
    {
        return new self('too_long', "the cassette is longer than {$limit} bytes");
    }

    /** The file is not JSON. */
    public static function notJson(): self
    {
        return new self('not_json', 'the cassette is not JSON');
    }

    /** The file is of the version `found`, or says none that is a whole number. */
    public static function version(?int $found): self
    {
        $only = 'and this reads version ' . Cassette::VERSION . ' only';

        return $found === null
            ? new self('version', "the cassette says no version that is a whole number, {$only}")
            : new self('version', "the cassette is of version {$found}, {$only}", found: $found);
    }

    /**
     * What is at `at` is not what the schema says: it has to be `wanted`, and where it is a misspelt
     * name of the format, `meant` is the one it most likely meant.
     */
    public static function invalid(
        #[SensitiveParameter]
        string $at,
        #[SensitiveParameter]
        string $wanted,
        ?string $meant = null,
    ): self {
        $message = "{$at} in the cassette is not {$wanted}";

        return new self(
            'invalid',
            $meant === null ? $message : "{$message}; did you mean `{$meant}`?",
            $at,
            $wanted,
            meant: $meant,
        );
    }
}
