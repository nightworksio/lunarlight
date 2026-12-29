<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\After;
use Lunarlight\Http\Cursor;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Jar;
use Lunarlight\Http\Method;
use Lunarlight\Http\ReadBack;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Session;
use Lunarlight\Http\SessionError;
use Lunarlight\Http\Stamped;
use Lunarlight\Http\Validators;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\SecretText;
use RuntimeException;
use stdClass;

/**
 * What the classes of `Lunarlight\Http\` answer the vectors of a listing read back by a poll and of
 * flows sent through a session, as the crate's own runner answers them: a poll's pages handed to
 * its read in turn, and a session's requests answered in the order they are sent.
 */
final class HttpFlows
{
    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['poll/read/', 'session/signed/'];

    /** Whether `case` is of one of {@see self::KINDS}. */
    public static function answers(string $case): bool
    {
        return array_filter(self::KINDS, static fn(string $kind): bool => str_starts_with($case, $kind)) !== [];
    }

    /**
     * What the case `case` of one of {@see self::KINDS} answers, as the vector holds it.
     *
     * @return array<string, mixed>
     */
    public static function answer(string $case, Input $input): array
    {
        return ['ok' => str_starts_with($case, 'poll/read/') ? self::poll($input) : self::session($input)];
    }

    /**
     * What `expected`, what the vector of `case` expects, is of the extension. Rust hands a request
     * that would take a secret where it may not go to the client, which sends none, and a case's
     * client answers it all the same. The extension refuses it before it asks the sender, so the run
     * that asks for it, the last of its case, ends there.
     */
    public static function expected(string $case, mixed $expected): mixed
    {
        $ok = $expected instanceof stdClass ? $expected->ok ?? null : null;
        if (!str_starts_with($case, 'session/signed/') || !$ok instanceof stdClass) {
            return $expected;
        }
        [$sent, $runs] = [$ok->sent ?? null, $ok->runs ?? null];
        if (!\is_array($sent) || !\is_array($runs)) {
            return $expected;
        }
        foreach ($sent as $at => $request) {
            $misdirected = $request instanceof stdClass ? $request->misdirected ?? null : null;
            if ($misdirected !== null) {
                return ['ok' => [
                    'sent' => \array_slice($sent, 0, (int) $at),
                    'runs' => \array_slice($runs, 0, -1),
                    'misdirected' => $misdirected,
                ]];
            }
        }

        return $expected;
    }

    /**
     * What a read of a listing came to: the headers its first page is asked with, how many pages
     * were weighed, how it went, the ids fresh to the poll and the cursor it leaves.
     *
     * @return array<string, mixed>
     */
    private static function poll(Input $input): array
    {
        $before = self::cursor($input->object('cursor'));
        $most = $input->number('most_pages');
        $read = $input->any('whole') === true
            ? ReadBack::whole($before, $most, $input->any('conditional') === true)
            : new ReadBack($before, $most);
        $asked = $read->asked(new Request(Method::Get, 'https://api.example/items'));
        // Every page is read before the first is weighed, as a page past where the read stops is
        // still part of the case.
        $pages = array_map(
            static fn(Input $page): array => [
                new Response($page->number('status'), Headers::received(self::pairs($page->list('headers')))),
                array_map(self::stamped(...), $page->list('items')),
                After::from($page->text('after')),
            ],
            $input->objects('pages'),
        );
        $found = [];
        $at = 0;
        while (true) {
            [$response, $items, $after] = $pages[$at] ?? throw new RuntimeException('the case names no page asked for');
            $onward = $read->page($response, $items);
            if ($response->succeeded()) {
                foreach ($items as $item) {
                    if ($read->fresh($item)) {
                        $found[] = $item->id();
                    }
                }
            }
            if (!$onward || !$read->onward($after)) {
                break;
            }
            ++$at;
        }
        $remembered = $input->number('remembered');

        return [
            'asked' => self::exposed($asked->headers()->pairs()),
            'pages' => $read->pages,
            'changed' => $read->changed,
            'cut' => $read->cut,
            'newest' => self::nanoseconds($read->newest),
            'found' => $found,
            'cursor' => self::written($read->cursor($remembered)),
        ];
    }

    /** An item a page lists, as a case writes it: its id and its time, or `null`. */
    private static function stamped(mixed $item): Stamped
    {
        [$id, $time] = \is_array($item) ? $item : [null, null];
        if (!\is_string($id) || ($time !== null && !\is_string($time))) {
            throw new RuntimeException('an item is an id and a time');
        }

        return new Stamped($id, $time);
    }

    /** The cursor a case writes: its validators, its mark and the ids it has seen. */
    private static function cursor(Input $written): Cursor
    {
        return new Cursor(
            new Validators($written->maybe('etag'), $written->maybe('last_modified')),
            $written->maybe('mark'),
            $written->texts('seen'),
        );
    }

    /** @return array<string, mixed> `cursor` as a case's expect writes one */
    private static function written(Cursor $cursor): array
    {
        return [
            'etag' => $cursor->validators->etag,
            'last_modified' => $cursor->validators->lastModified,
            'mark' => self::nanoseconds($cursor->mark),
            'seen' => $cursor->seen(),
        ];
    }

    /**
     * `at`, an RFC 3339 timestamp in UTC as the extension writes one, as its nanoseconds since 1970
     * in decimal: the whole seconds as PHP reads them, and the fraction's digits as they are.
     */
    private static function nanoseconds(?string $at): ?string
    {
        if ($at === null) {
            return null;
        }
        if (preg_match('/\A(.+?)(?:\.(\d{1,9}))?Z\z/', $at, $parts) !== 1) {
            throw new RuntimeException("{$at} is no timestamp in UTC");
        }
        $seconds = new DateTimeImmutable("{$parts[1]}Z")->getTimestamp();
        $fraction = str_pad($parts[2] ?? '', 9, '0');

        $nanoseconds = ltrim("{$seconds}{$fraction}", '0');

        return $nanoseconds === '' ? '0' : $nanoseconds;
    }

    /**
     * What the flows of a case came to, sent one after another through one session: each request
     * sent, with its `Cookie` and the header the session rides in, and what each flow came to.
     *
     * @return array<string, mixed>
     */
    private static function session(Input $input): array
    {
        $setup = $input->object('session');
        $jar = new Jar(new StoppedClock(new DateTimeImmutable('@0')));
        $header = $setup->maybe('header');
        $signIn = $setup->maybe('sign_in');
        $refused = $setup->any('refused_with');
        $refused = \is_int($refused) ? $refused : null;
        $hosts = $setup->has('hosts') ? new Bound($setup->texts('hosts')) : null;
        $session = match ($setup->text('opening')) {
            'sign_in' => Session::signingIn(
                $jar,
                new Request(Method::Post, $signIn ?? throw new RuntimeException('a sign-in')),
                $header,
                $refused,
                $hosts,
            ),
            'handed' => Session::handed($jar, $header ?? throw new RuntimeException('a header'), $refused, $hosts),
            default => throw new RuntimeException('no such way to open a session'),
        };
        $answers = array_map(
            static fn(Input $answer): Response => new Response(
                $answer->number('status'),
                Headers::received(self::pairs($answer->list('headers'))),
            ),
            $input->objects('answers'),
        );
        $sent = [];
        $runs = [];
        $send = static function (Request $request) use (&$answers, &$sent, $header): Response {
            $sent[] = [
                'request' => "{$request->method->value} {$request->url()->expose()}",
                'cookie' => $request->headers()->get('Cookie')?->expose(),
                'header' => $header === null ? null : $request->headers()->get($header)?->expose(),
                'misdirected' => $request->misdirected()?->reason->value,
            ];

            return array_shift($answers) ?? throw new RuntimeException('the case answers each request sent');
        };
        foreach ($input->list('runs') as $urls) {
            $flow = new Each(\is_array($urls) ? array_values(array_filter($urls, \is_string(...))) : []);
            try {
                $runs[] = ['found' => $session->run($flow, $send)];
            } catch (SessionError $refused) {
                $runs[] = ['error' => $refused->kind(), 'status' => $refused->status];
            } catch (HttpError $refused) {
                $misdirected = $refused->misdirected() ?? throw $refused;

                return ['sent' => $sent, 'runs' => $runs, 'misdirected' => $misdirected->reason->value];
            }
        }
        if ($answers !== []) {
            throw new RuntimeException('the case answers more than was sent');
        }

        return ['sent' => $sent, 'runs' => $runs];
    }

    /**
     * @param list<mixed> $pairs
     *
     * @return list<array{string, string}>
     */
    private static function pairs(array $pairs): array
    {
        return array_map(
            static fn(mixed $pair): array => \is_array($pair)
                && \is_string($pair[0] ?? null)
                && \is_string($pair[1] ?? null)
                ? [$pair[0], $pair[1]]
                : throw new RuntimeException('a pair of texts was expected'),
            $pairs,
        );
    }

    /**
     * @param list<array{string, SecretText}> $pairs
     *
     * @return list<array{string, string}>
     */
    private static function exposed(array $pairs): array
    {
        return array_map(static fn(array $pair): array => [$pair[0], $pair[1]->expose()], $pairs);
    }
}
