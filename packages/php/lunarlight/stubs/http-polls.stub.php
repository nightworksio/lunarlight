<?php

// The classes ext-lunarlight registers for `http`'s polls, under `Lunarlight\Http\`, as PHP declares
// them, for an analysis and for an editor: a listing read back by a poll, a page at a time, to where
// the poll before stopped. An id is whatever tells an item apart, which a private feed's link
// carries its credential in, so an id is behind a method and a dump shows how many are held and
// never one. A time is an RFC 3339 timestamp to the nanosecond, as a cursor is stored and read back.
// It is never loaded: the extension defines these classes. The extension's `tests/StubTest.php`
// holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Http {
    use DateTimeInterface;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** The page after one a listing read, as that page names it. */
    enum After: string
    {
        /** There is one, which the caller asks for. */
        case Page = 'page';

        /** There is one, which the caller does not follow, as it leads somewhere it does not ask. */
        case Unfollowed = 'unfollowed';

        /** There is none: the listing ends. */
        case End = 'end';
    }

    /**
     * What a request asks only for a change since, and what an answer gives to ask that with: its
     * `ETag` and its `Last-Modified`, each kept only where a request can carry it back.
     */
    final class Validators
    {
        /** The `ETag`, or `null`. */
        public readonly ?string $etag;

        /** The `Last-Modified`, or `null`. */
        public readonly ?string $lastModified;

        /**
         * `etag` and `last_modified`, each where an earlier answer gave it, as the caller kept them,
         * and where a request can carry it back; none where both are left out.
         */
        public function __construct(?string $etag = null, ?string $last_modified = null)
        {
        }

        /** The validators `response` carries, each where a request can carry it back. */
        public static function of(Response $response): Validators
        {
        }

        /** `request`, asking only for what changed since these. */
        public function asked(Request $request): Request
        {
        }

        /**
         * Whether `response`, the answer to a request asked with these, says that nothing changed
         * since them: a `304`, where there is one of them to ask with. A `304` to a request that
         * carried none says nothing.
         */
        public function unchanged(Response $response): bool
        {
        }
    }

    /** An item a page lists: its id, and when it was made or last changed, where the page says. */
    final class Stamped
    {
        /** When it was made or last changed, as an RFC 3339 timestamp in UTC, or `null`. */
        public readonly ?string $at;

        /**
         * The item `id`, made or last changed `at`: a date, or a text read as an RFC 3339 timestamp,
         * as an API writes one, a text that names none being no time, so the item is weighed by its
         * id.
         *
         * @throws TypeError where `at` is neither, or a date outside what the engine reads
         */
        public function __construct(#[SensitiveParameter] string $id, DateTimeInterface|string|null $at = null)
        {
        }

        /** Its id. */
        public function id(): string
        {
        }

        /**
         * What a dump shows of it: its time, and not its id.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * How far a poll read a listing: the validators the server last answered with, when the newest
     * item it listed was made or last changed (its mark), and the ids it has seen, newest first. A
     * caller keeps one for each listing it polls, by its parts, and makes it again from them.
     */
    final class Cursor
    {
        /** The validators the server last answered with. */
        public readonly Validators $validators;

        /** When the newest item read was made or last changed, as an RFC 3339 timestamp, or `null`. */
        public readonly ?string $mark;

        /**
         * The cursor of `validators`, none where left out, `mark`, a date or an RFC 3339
         * timestamp, and `seen`, the ids seen, newest first. The default has read nothing.
         *
         * @param list<string>|null $seen
         * @throws TypeError where `mark` is neither or an id no text
         * @throws ValueError where a text `mark` names no time
         */
        public function __construct(
            ?Validators $validators = null,
            DateTimeInterface|string|null $mark = null,
            #[SensitiveParameter]
            ?array $seen = null,
        ) {
        }

        /**
         * The ids seen, newest first.
         *
         * @return list<string>
         */
        public function seen(): array
        {
        }

        /** `request` for the first page, asking only for what changed since the poll before. */
        public function asked(Request $request): Request
        {
        }

        /**
         * Whether the poll before had read `item`: made or changed before the mark, or at it with an
         * id seen; or, with no time to compare, an id seen.
         */
        public function knows(Stamped $item): bool
        {
        }

        /** Whether a poll reads past the first page: not where the cursor has read nothing to reach. */
        public function readsBack(): bool
        {
        }

        /**
         * What a dump shows of it: its validators, its mark and how many ids it has seen.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * The read of a listing by one poll, a page at a time. The caller asks for the first page as
     * `asked()` writes it, hands each answer to `page()` with every item it lists, and where that
     * says to read on, names the page after it to `onward()`. Once it stops, `cursor()` is the
     * cursor the next poll reads with.
     */
    final class ReadBack
    {
        /** How many pages were weighed. */
        public readonly int $pages;

        /** Whether the listing changed since the poll before. */
        public readonly bool $changed;

        /** Whether it stopped before it reached what the poll before had read. */
        public readonly bool $cut;

        /** When the newest item the pages read list was made or last changed, or `null`. */
        public readonly ?string $newest;

        /**
         * The read of a listing ordered by time, newest first, after the poll that left `before`,
         * reading at most `most_pages`, one where it is none.
         *
         * @throws ValueError where `most_pages` is below zero
         */
        public function __construct(Cursor $before, int $most_pages)
        {
        }

        /**
         * The read of a listing in whatever order it is listed: every page up to `most_pages`,
         * whatever a page holds. Its first page is asked for whatever it holds, or, where the read
         * is `conditional`, only where it changed since the poll before.
         *
         * @throws ValueError where `most_pages` is below zero
         */
        public static function whole(Cursor $before, int $most_pages, bool $conditional = false): ReadBack
        {
        }

        /** `request` for the first page, asking only for what changed since the poll before. */
        public function asked(Request $request): Request
        {
        }

        /** Whether `response`, the first page's, says that nothing changed since the poll before. */
        public function unchanged(Response $response): bool
        {
        }

        /**
         * Weighs the page `response` answered, which lists `items`, and says whether to read the
         * page after it.
         *
         * @param list<Stamped> $items
         * @throws TypeError where an item is no `Stamped`
         */
        public function page(Response $response, array $items): bool
        {
        }

        /** Whether `item`, which a page this read weighed lists, is fresh to this poll. */
        public function fresh(Stamped $item): bool
        {
        }

        /** Whether a page this read weighed listed an item of the id `id`. */
        public function listed(#[SensitiveParameter] string $id): bool
        {
        }

        /** Cuts the read, where the caller finds nothing proves it reached what was read before. */
        public function cutShort(): void
        {
        }

        /**
         * Whether to ask for the page after the one last weighed, as `after` names it. A next page
         * not followed, or one past the most pages, cuts the read.
         */
        public function onward(After $after): bool
        {
        }

        /**
         * The cursor the next poll reads with, remembering the newest `remembered` ids, and those at
         * the newest time past them.
         *
         * @throws ValueError where `remembered` is below zero
         */
        public function cursor(int $remembered): Cursor
        {
        }

        /**
         * What a dump shows of it: how far it read, and no id.
         *
         * @return array<string, mixed>
         */
        public function __debugInfo(): array
        {
        }
    }
}
