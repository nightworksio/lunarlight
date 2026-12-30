<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Backoff\Admission;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Bucket;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\Rate;
use Lunarlight\Backoff\Taken;
use Lunarlight\Backoff\Target;
use Lunarlight\Backoff\Trip;
use Lunarlight\Backoff\UnreadableBreaker;
use Lunarlight\Backoff\UnreadableBucket;
use Lunarlight\Cbor\CborError;
use Lunarlight\Cbor\Document;
use Lunarlight\Cbor\Entries;
use Lunarlight\Cbor\Integer;
use Lunarlight\Cbor\Item;
use Lunarlight\Cbor\Limits;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Clock\SystemClock;
use Lunarlight\Codegen;
use Lunarlight\Codeowners;
use Lunarlight\Crawl\Agent;
use Lunarlight\Crawl\Entry;
use Lunarlight\Crawl\Limits as CrawlLimits;
use Lunarlight\Crawl\Robots;
use Lunarlight\Crawl\Rule;
use Lunarlight\Crawl\Sitemap;
use Lunarlight\Crawl\SitemapError;
use Lunarlight\Crawl\Verdict;
use Lunarlight\Crawl\WriteError;
use Lunarlight\Csv;
use Lunarlight\Doctor;
use Lunarlight\Glob\Candidate;
use Lunarlight\Glob\Capture;
use Lunarlight\Glob\Captures;
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use Lunarlight\Glob\Limits as GlobLimits;
use Lunarlight\Glob\Options as GlobOptions;
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Carried;
use Lunarlight\Ip\IpError;
use Lunarlight\Ip\Range as IpRange;
use Lunarlight\Ip\Special;
use Lunarlight\Json;
use Lunarlight\JsonLd\Block;
use Lunarlight\JsonLd\Duration as JsonLdDuration;
use Lunarlight\JsonLd\DurationError;
use Lunarlight\JsonLd\Limits as JsonLdLimits;
use Lunarlight\JsonLd\Node;
use Lunarlight\JsonLd\Options as JsonLdOptions;
use Lunarlight\JsonLd\Page;
use Lunarlight\JsonLd\Script;
use Lunarlight\JsonLd\Skipped;
use Lunarlight\JsonLd\Stop;
use Lunarlight\Locale\AcceptLanguage;
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Languages;
use Lunarlight\Locale\Range;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use Lunarlight\Merge;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\FunctionError;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Number;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\PluralRules;
use Lunarlight\MessageFormat\Pseudo;
use Lunarlight\Named\Budget;
use Lunarlight\Named\Casing;
use Lunarlight\Named\Nearest;
use Lunarlight\Native\Trace;
use Lunarlight\Problem;
use Lunarlight\Prose\Prose;
use Lunarlight\Redact\Redactor;
use Lunarlight\Schedule;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\BoundError;
use Lunarlight\Secret\Carried as SecretCarried;
use Lunarlight\Secret\Misdirected;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Shown\Shown;
use Lunarlight\Sse;
use Lunarlight\Statement;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Units\Duration;
use Lunarlight\Units\Places;
use Lunarlight\Units\Rate as TimeRate;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;
use Lunarlight\Units\TimeError;
use Lunarlight\Units\UnitsError;
use Lunarlight\Units\Written;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\Refused;
use Lunarlight\Yaml;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionExtension;
use RuntimeException;

/**
 * Nothing the extension holds can be printed (AGENTS.md rule 3). Every class it registers is in
 * the table here, crypto's, redact's, webhook's or http's: each made holding a credential wherever
 * it can hold one, and printed by
 * `var_dump`, `print_r`, `var_export`, `debug_zval_dump`, `json_encode`, a cast to an array and
 * the trace of a call it is handed to, none of which may show it, and refused by `serialize`. A
 * plain value it shows as a read-only property; only what holds a credential is behind a
 * method. CryptoPrintsNothingTest holds crypto's classes so, RedactPrintsNothingTest redact's,
 * WebhookPrintsNothingTest webhook's, HttpPrintsNothingTest http's, and each component's
 * NoTraceShowsTest each refusal.
 * The credentials here are made up, and spelled in two halves so that no scanner reads them as
 * real ones.
 */
final class NothingPrintsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** A bracket of a pseudo-localised message, which is 16 bytes at most and so shorter than {@see self::SHOWN}. */
    private const string BRACKET = 'n0t-a-bracket';

    /** A span's context, read from a request. */
    private const string TRACEPARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01';

    /**
     * Every class the extension registers objects of, but crypto's, each made holding a credential wherever it
     * can hold one, with the text it holds that nothing may show; or `null` for a class that has
     * static methods alone, of which no object is made. An enum and an interface are left out: a
     * case holds its value alone, and an application implements an interface.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            // backoff
            Backoff::class => [static fn(): object => Backoff::standard(), self::SHOWN],
            Jitter::class => [static fn(): object => Jitter::tenth(), self::SHOWN],
            Draw::class => [null, self::SHOWN],
            Target::class => [static fn(): object => Target::of(self::SECRET), self::SHOWN],
            Trip::class => [static fn(): object => Trip::standard(), self::SHOWN],
            Admission::class => [static fn(): object => Breaker::closed()->admit(Trip::standard()), self::SHOWN],
            Outcome::class => [static fn(): object => Outcome::failedAbout(self::SECRET), self::SHOWN],
            Breaker::class => [
                static fn(): object => Breaker::fromArray(['failures' => 1, 'trips' => 0, 'target' => 7]),
                self::SHOWN,
            ],
            UnreadableBreaker::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Breaker::fromArray([self::SECRET => 1])),
                self::SHOWN,
            ],
            Rate::class => [static fn(): object => new Rate(1000, 2), self::SHOWN],
            Taken::class => [static fn(): object => Bucket::full()->take(new Rate(1000)), self::SHOWN],
            Bucket::class => [static fn(): object => Bucket::fromArray(['full_at_ms' => 1]), self::SHOWN],
            UnreadableBucket::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Bucket::fromArray(['full_at_ms' => self::SECRET]),
                ),
                self::SHOWN,
            ],
            // cbor
            CborError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Document::read(self::cbor() . "\x00")),
                self::SHOWN,
            ],
            Limits::class => [static fn(): object => new Limits(), self::SHOWN],
            Document::class => [static fn(): object => Document::read(self::cbor()), self::SHOWN],
            Item::class => [static fn(): object => Document::read(self::cbor())->root(), self::SHOWN],
            Entries::class => [
                static fn(): object => self::present(
                    Document::read("\xA1" . self::cbor() . self::cbor())->root()->map(),
                ),
                self::SHOWN,
            ],
            Integer::class => [
                static fn(): object => self::present(Document::read("\x00")->root()->integer()),
                self::SHOWN,
            ],
            // clock
            SystemClock::class => [static fn(): object => new SystemClock(), self::SHOWN],
            StoppedClock::class => [
                static fn(): object => new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00Z')),
                self::SHOWN,
            ],
            // codegen: what a writer wrote and what a file says are behind a method
            Codegen\Style::class => [static fn(): object => new Codegen\Style(), self::SHOWN],
            Codegen\Indent::class => [static fn(): object => Codegen\Indent::tab(), self::SHOWN],
            Codegen\Writer::class => [
                static fn(): object => new Codegen\Writer(Codegen\Language::Php)
                    ->doc(self::SECRET)
                    ->line('$key = ' . Codegen\Language::Php->literal(self::SECRET) . ';'),
                self::SHOWN,
            ],
            Codegen\Generator::class => [
                static fn(): object => new Codegen\Generator(Codegen\Language::Php),
                self::SHOWN,
            ],
            Codegen\File::class => [
                static fn(): object => new Codegen\Generator(Codegen\Language::Php)->files(self::schema())[0],
                self::SHOWN,
            ],
            Codegen\Collided::class => [
                static fn(): object => self::collided(),
                self::SHOWN,
            ],
            Codegen\Collision::class => [
                static fn(): object => self::collided()->collisions()[0],
                self::SHOWN,
            ],
            Codegen\Unread::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Codegen\Generator(Codegen\Language::Php)
                        ->kept(self::schema(), static fn(): string => 'not read'),
                ),
                self::SHOWN,
            ],
            Codegen\Scope::class => [
                static fn(): object => new Codegen\Scope(Codegen\Language::Php, Codegen\Place::Type),
                self::SHOWN,
            ],
            Codegen\Named::class => [
                static fn(): object => new Codegen\Scope(Codegen\Language::Php, Codegen\Place::Type)
                    ->numbered('Pet', Casing::Pascal, 'pet'),
                self::SHOWN,
            ],
            Codegen\Unnamed::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Codegen\Scope(Codegen\Language::Php, Codegen\Place::Type)
                        ->numbered('', Casing::Pascal, 'list'),
                ),
                self::SHOWN,
            ],
            // codeowners: a file names paths and people, and is shown as it is; a refusal holds numbers
            Codeowners\Limits::class => [static fn(): object => new Codeowners\Limits(), self::SHOWN],
            Codeowners\Codeowners::class => [static fn(): object => self::owned(), self::SHOWN],
            Codeowners\Rule::class => [static fn(): object => self::owned()->rules()[0], self::SHOWN],
            Codeowners\Section::class => [static fn(): object => self::owned()->sections()[0], self::SHOWN],
            Codeowners\Skipped::class => [static fn(): object => self::owned()->skipped()[0], self::SHOWN],
            Codeowners\Ownership::class => [static fn(): object => self::owned()->owners('a.md'), self::SHOWN],
            Codeowners\Owner::class => [
                static fn(): object => self::owned()->owners('a.md')->owners()[0],
                self::SHOWN,
            ],
            Codeowners\CodeownersError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Codeowners\Codeowners(
                    Codeowners\Forge::GitHub,
                    self::SECRET,
                    new Codeowners\Limits()->bytes(1),
                )),
                self::SHOWN,
            ],
            // crawl: a robots.txt and a sitemap are a site's public files, and what is read of them is
            // shown as it is. What is made here holds a credential only where nothing is read of it,
            // a comment, and a refusal shows nothing of what it refused.
            CrawlLimits::class => [static fn(): object => new CrawlLimits(), self::SHOWN],
            Robots::class => [static fn(): object => self::robots(), self::SHOWN],
            Agent::class => [static fn(): object => self::robots()->agent('x'), self::SHOWN],
            Verdict::class => [static fn(): object => self::robots()->agent('x')->check('/a'), self::SHOWN],
            Rule::class => [
                static fn(): object => self::present(self::robots()->agent('x')->check('/a')->rule),
                self::SHOWN,
            ],
            Entry::class => [static fn(): object => new Entry('https://example.com/'), self::SHOWN],
            Sitemap::class => [
                static fn(): object => Sitemap::read(
                    '<!-- ' . self::SECRET . ' --><urlset><url><loc>/a</loc></url></urlset>',
                ),
                self::SHOWN,
            ],
            SitemapError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Sitemap::read('<rss>' . self::SECRET . '</rss>'),
                ),
                self::SHOWN,
            ],
            WriteError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Sitemap::urls([new Entry("/\u{1}" . self::SECRET)])->write(),
                ),
                self::SHOWN,
            ],
            // csv: what a file holds is behind a method
            Csv\CsvError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Csv\Reading()->text('"' . self::SECRET),
                ),
                self::SHOWN,
            ],
            Csv\Limits::class => [static fn(): object => new Csv\Limits(), self::SHOWN],
            Csv\Reading::class => [static fn(): object => new Csv\Reading(), self::SHOWN],
            Csv\Table::class => [static fn(): object => new Csv\Reading()->text(self::SECRET . "\n"), self::SHOWN],
            Csv\Row::class => [
                static fn(): object => new Csv\Reading()->text(self::SECRET . "\n")->rows()[0],
                self::SHOWN,
            ],
            Csv\Writer::class => [static fn(): object => new Csv\Writer(), self::SHOWN],
            Csv\Guard::class => [null, self::SHOWN],
            // doctor: what a check saw is behind a method, and shown with each secret in it redacted; the
            // application's own object is no property. A sentence of a check is plain, and shown.
            Doctor\Location::class => [static fn(): object => new Doctor\Location('app.toml', 9), self::SHOWN],
            Doctor\Evidence::class => [static fn(): object => self::seen(), self::SHOWN],
            Doctor\Check::class => [static fn(): object => self::checked(), self::SHOWN],
            Doctor\ExitCodes::class => [static fn(): object => Doctor\ExitCodes::graded(), self::SHOWN],
            Doctor\Report::class => [
                static fn(): object => new Doctor\Report(
                    'doctor',
                    [self::checked()],
                    '{"token":"' . self::SECRET . '"}',
                ),
                self::SHOWN,
            ],
            // glob: a glob may be written with any text, which it shows by `__toString()` alone; what
            // it took of a path names a file, never a secret
            GlobLimits::class => [static fn(): object => new GlobLimits(), self::SHOWN],
            GlobOptions::class => [static fn(): object => new GlobOptions(), self::SHOWN],
            Glob::class => [static fn(): object => new Glob('docs/' . self::SECRET . '/**'), self::SHOWN],
            Captures::class => [static fn(): object => self::present(new Glob('*/*')->captures('a/b')), self::SHOWN],
            Capture::class => [
                static fn(): object => self::present(self::present(new Glob('*')->captures('a'))->get(0)),
                self::SHOWN,
            ],
            Candidate::class => [static fn(): object => self::candidate(), self::SHOWN],
            GlobError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Glob(str_repeat(self::SECRET, 300))),
                self::SHOWN,
            ],
            // ip
            Address::class => [static fn(): object => Address::read('192.0.2.1'), self::SHOWN],
            Carried::class => [
                static fn(): object => self::present(Address::read('::ffff:192.0.2.1')->carried()),
                self::SHOWN,
            ],
            Special::class => [static fn(): object => Address::read('10.1.2.3')->special()[0], self::SHOWN],
            IpRange::class => [static fn(): object => IpRange::read('192.0.2.0/24'), self::SHOWN],
            IpError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Address::read(self::SECRET)),
                self::SHOWN,
            ],
            // jsonld: a page is public, and what is read of it is told by methods alone, so that a
            // dump shows where a block and a node are and not what they say. A refusal shows nothing
            // of what it refused; a script that is no JSON is refused with json's JsonError, below.
            JsonLdLimits::class => [static fn(): object => new JsonLdLimits(), self::SHOWN],
            JsonLdOptions::class => [static fn(): object => new JsonLdOptions(), self::SHOWN],
            Page::class => [static fn(): object => self::page(), self::SHOWN],
            Block::class => [static fn(): object => self::page()->blocks[0], self::SHOWN],
            Skipped::class => [static fn(): object => self::page()->skipped()[0], self::SHOWN],
            Stop::class => [static fn(): object => self::present(self::page()->stop), self::SHOWN],
            Node::class => [static fn(): object => self::page()->nodes()[0], self::SHOWN],
            JsonLdDuration::class => [static fn(): object => JsonLdDuration::read('PT1S'), self::SHOWN],
            DurationError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => JsonLdDuration::read(self::SECRET)),
                self::SHOWN,
            ],
            Script::class => [null, self::SHOWN],
            // json: what a document says may be a credential, and is told by methods alone, so that
            // a dump shows where a value is and not what it says. A refusal names the byte, never
            // the text.
            Json\JsonError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Json\Json::parse('{"' . self::SECRET)),
                self::SHOWN,
            ],
            Json\PointerError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Json\Pointer::parse(self::SECRET)),
                self::SHOWN,
            ],
            Json\Limits::class => [static fn(): object => new Json\Limits(), self::SHOWN],
            Json\Layout::class => [static fn(): object => new Json\Layout(), self::SHOWN],
            Json\Json::class => [null, self::SHOWN],
            Json\Document::class => [static fn(): object => self::json(), self::SHOWN],
            Json\Node::class => [static fn(): object => self::json()->values()[1], self::SHOWN],
            Json\Key::class => [static fn(): object => self::present(self::json()->values()[1]->key()), self::SHOWN],
            Json\JsonNumber::class => [static fn(): object => new Json\JsonNumber(self::SECRET), self::SHOWN],
            Json\JsonObject::class => [
                static function (): object {
                    $value = self::json()->value();
                    self::assertInstanceOf(Json\JsonObject::class, $value);

                    return $value;
                },
                self::SHOWN,
            ],
            Json\Pointer::class => [static fn(): object => Json\Pointer::root()->child(self::SECRET), self::SHOWN],
            Json\NewValue::class => [static fn(): object => Json\NewValue::string(self::SECRET), self::SHOWN],
            Json\Edits::class => [static fn(): object => self::edits(), self::SHOWN],
            Json\Replacement::class => [static fn(): object => self::edits()->replacements()[0], self::SHOWN],
            Json\Session::class => [
                static fn(): object => new Json\Session('{"token": "' . self::SECRET . '"}'),
                self::SHOWN,
            ],
            Json\RpcCall::class => [
                static fn(): object => new Json\RpcCall(Json\RpcVersion::Two, self::SECRET)
                    ->withPositional([Json\NewValue::string(self::SECRET)])
                    ->withId(self::SECRET),
                self::SHOWN,
            ],
            Json\RpcFailure::class => [
                static fn(): object => new Json\RpcFailure(1, self::SECRET)
                    ->withData(Json\NewValue::string(self::SECRET)),
                self::SHOWN,
            ],
            Json\RpcReply::class => [
                static fn(): object => Json\RpcReply::result(
                    Json\RpcVersion::Two,
                    self::SECRET,
                    Json\NewValue::string(self::SECRET),
                ),
                self::SHOWN,
            ],
            Json\RpcRequest::class => [
                static fn(): object => self::rpc(
                    Json\Rpc::requests(Json\Json::parse(
                        '{"jsonrpc": "2.0", "method": "a", "params": ["' . self::SECRET . '"], "id": "'
                            . self::SECRET . '"}',
                    )),
                ),
                self::SHOWN,
            ],
            Json\RpcAnswer::class => [static fn(): object => self::rpc(self::answers()), self::SHOWN],
            Json\RpcFault::class => [
                static fn(): object => self::present(self::answer()->fault()),
                self::SHOWN,
            ],
            Json\RpcInvalid::class => [
                static fn(): object => self::rpc(
                    Json\Rpc::requests(Json\Json::parse('{"jsonrpc": "2.0", "id": "' . self::SECRET . '"}')),
                ),
                self::SHOWN,
            ],
            Json\RpcBatched::class => [static fn(): object => self::answers(), self::SHOWN],
            Json\Rpc::class => [null, self::SHOWN],
            // named
            Budget::class => [static fn(): object => Budget::of(1, 3), self::SHOWN],
            Nearest::class => [null, self::SHOWN],
            // shown
            Shown::class => [null, self::SHOWN],
            // prose
            Prose::class => [null, self::SHOWN],
            // locale
            TagError::class => [static fn(): object => new TagError(Fault::Malformed, 'x'), self::SHOWN],
            Tag::class => [static fn(): object => Tag::parse('en-US'), self::SHOWN],
            Range::class => [static fn(): object => Range::parse('en'), self::SHOWN],
            Languages::class => [null, self::SHOWN],
            AcceptLanguage::class => [static fn(): object => AcceptLanguage::read('en, nl;q=0.5'), self::SHOWN],
            // merge: what a map or a text holds is behind a method, a key among it
            Merge\MergeError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Merge\TextMerge::of(
                        '',
                        self::SECRET . "\n" . self::SECRET,
                        '',
                        new Merge\Limits()->lines(1),
                    ),
                ),
                self::SHOWN,
            ],
            Merge\Limits::class => [static fn(): object => new Merge\Limits(), self::SHOWN],
            Merge\Keyed::class => [null, self::SHOWN],
            Merge\Merged::class => [
                static fn(): object => Merge\Keyed::merge(
                    [],
                    [self::SECRET => self::SECRET],
                    ['other' => [self::SECRET]],
                ),
                self::SHOWN,
            ],
            Merge\Conflict::class => [
                static fn(): object => Merge\Keyed::merge(
                    [self::SECRET => self::SECRET . '0'],
                    [self::SECRET => self::SECRET . '1'],
                    [self::SECRET => self::SECRET . '2'],
                )->conflicts()[0],
                self::SHOWN,
            ],
            Merge\TextMerge::class => [
                static fn(): object => Merge\TextMerge::of(self::SECRET, self::SECRET . '1', self::SECRET . '2'),
                self::SHOWN,
            ],
            Merge\Hunk::class => [
                static fn(): object => Merge\TextMerge::of(
                    self::SECRET,
                    self::SECRET . '1',
                    self::SECRET . '2',
                )->hunks()[0],
                self::SHOWN,
            ],
            // messageformat
            Number::class => [static fn(): object => new Number('1.50'), self::SHOWN],
            Message::class => [static fn(): object => Message::parse('Hello {$name}'), self::SHOWN],
            Formatter::class => [
                static fn(): object => new Formatter('en', null, ['own' => static fn(): string => self::SECRET]),
                self::SHOWN,
            ],
            FunctionError::class => [static fn(): object => new FunctionError('bad_option'), self::SHOWN],
            'Lunarlight\\MessageFormat\\Formatted' => [
                static fn(): object => new Formatter('en')->format(Message::parse('Hello'), ['name' => self::SECRET]),
                self::SHOWN,
            ],
            PluralRules::class => [static fn(): object => PluralRules::cardinal('en'), self::SHOWN],
            'Lunarlight\\MessageFormat\\Samples' => [
                static fn(): object => PluralRules::cardinal('ru')->samples()['one'],
                self::SHOWN,
            ],
            'Lunarlight\\MessageFormat\\Sample' => [
                static fn(): object => PluralRules::cardinal('ru')->samples()['few']->integers[0],
                self::SHOWN,
            ],
            PluralForms::class => [
                static fn(): object => PluralForms::parse('nplurals=2; plural=n != 1;'),
                self::SHOWN,
            ],
            'Lunarlight\\MessageFormat\\Unreadable' => [
                static fn(): object => Printing::thrown(static fn(): mixed => Message::parse('{' . self::SECRET)),
                self::SHOWN,
            ],
            'Lunarlight\\MessageFormat\\Unevaluable' => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('1'),
                ),
                self::SHOWN,
            ],
            Pseudo::class => [
                static fn(): object => new Pseudo(true, 40, self::BRACKET, self::BRACKET),
                self::BRACKET,
            ],
            'Lunarlight\\MessageFormat\\PseudoRefused' => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Pseudo(true, 0, self::SECRET, '')),
                self::SHOWN,
            ],
            // secret: a binding, what is kept of a bound secret and a refusal hold a name and hosts and
            // no value, and a host that is refused, which may be a URL with a credential, is not said.
            BoundError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Bound(['https://user:' . self::SECRET . '@api.example/']),
                ),
                self::SHOWN,
            ],
            Bound::class => [static fn(): object => Bound::of(['api.example'])->overPlain(), self::SHOWN],
            SecretCarried::class => [static fn(): object => self::present(self::bound()->carried()), self::SHOWN],
            Misdirected::class => [
                static fn(): object => self::present(self::bound()->misdirected('evil.example', true)),
                self::SHOWN,
            ],
            Secret::class => [static fn(): object => Secret::named('WEBHOOK_SECRET', self::SECRET), self::SHOWN],
            SecretText::class => [
                static fn(): object => SecretText::of('Bot ')->andSecret(Secret::of(self::SECRET))->and('!'),
                self::SHOWN,
            ],
            Withholder::class => [static fn(): object => Withholder::standard(), self::SHOWN],
            // statement
            Statement\Options::class => [
                static fn(): object => new Statement\Options(2026, ['bytes' => 4096]),
                self::SHOWN,
            ],
            Statement\Reader::class => [null, self::SHOWN],
            Statement\Statement::class => [
                static function (): object {
                    $path = Files::repository('vectors/statement/camt/batch.json');
                    $input = Vector::read($path)->input;
                    $bytes = Files::read(\dirname($path) . '/' . $input->text('file'));

                    return Statement\Reader::read($bytes, new Statement\Options(2026), Statement\Format::Camt053)[0];
                },
                // The account the statement is of.
                'NL45LUNA0000000001',
            ],
            Statement\Unreadable::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Statement\Reader::read(
                        '<' . self::SECRET,
                        new Statement\Options(2026),
                        Statement\Format::Camt053,
                    ),
                ),
                self::SHOWN,
            ],
            // trace: an endpoint's address and its headers are secrets, and a dump of an endpoint or
            // an export shows the host alone; what a span, a logger and a meter are told passes
            // through the redactor, and is not shown at all
            Trace\TraceparentError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Trace\SpanContext::read(self::SECRET)),
                self::SHOWN,
            ],
            Trace\TraceStateError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Trace\TraceState::read(['a=' . self::SECRET . ',A=b']),
                ),
                self::SHOWN,
            ],
            Trace\ExportError::class => [
                static fn(): object => Printing::thrown(static function (): mixed {
                    $tracer = self::tracer();

                    return $tracer->settle(self::present($tracer->take()), Trace\Answer::of(500, [], self::SECRET));
                }),
                self::SHOWN,
            ],
            Trace\TraceState::class => [
                static fn(): object => Trace\TraceState::read(['a=' . self::SECRET]),
                self::SHOWN,
            ],
            Trace\SpanContext::class => [
                static fn(): object => Trace\SpanContext::read(self::TRACEPARENT)
                    ->withState(Trace\TraceState::read(['a=' . self::SECRET])),
                self::SHOWN,
            ],
            Trace\Limits::class => [static fn(): object => new Trace\Limits(), self::SHOWN],
            Trace\Scope::class => [static fn(): object => new Trace\Scope('notes', '1.0'), self::SHOWN],
            Trace\Endpoint::class => [static fn(): object => self::collector(), self::SHOWN],
            Trace\Export::class => [static fn(): object => self::present(self::tracer()->take()), self::SHOWN],
            Trace\Answer::class => [static fn(): object => Trace\Answer::of(200, [], self::SECRET), self::SHOWN],
            Trace\Tracer::class => [static fn(): object => self::tracer(), self::SHOWN],
            Trace\Span::class => [
                static function (): object {
                    $span = self::present(new Trace\Tracer('notes', self::collector(), new Redactor())->begin('x'));
                    $span->set('note', self::SECRET);
                    $span->status('error', self::SECRET);

                    return $span;
                },
                self::SHOWN,
            ],
            Trace\Meter::class => [static fn(): object => self::meter(), self::SHOWN],
            Trace\Counter::class => [static fn(): object => self::meter()->counter('requests'), self::SHOWN],
            Trace\Histogram::class => [static fn(): object => self::meter()->histogram('sizes'), self::SHOWN],
            Trace\Logger::class => [
                static function (): object {
                    $logger = new Trace\Logger('notes', self::collector(), new Redactor());
                    $logger->emit('info', self::SECRET, ['note' => self::SECRET]);

                    return $logger;
                },
                self::SHOWN,
            ],
            // problem
            Problem\Code::class => [static fn(): object => self::code(), self::SHOWN],
            Problem\Problem::class => [static fn(): object => self::problem(), self::SHOWN],
            Problem\Remedy::class => [
                static fn(): object => new Problem\Remedy('Wait.', 'token=' . self::SECRET),
                self::SHOWN,
            ],
            Problem\Step::class => [
                static fn(): object => new Problem\Step('mail', Problem\Came::NotReached),
                self::SHOWN,
            ],
            Problem\Repeated::class => [
                static fn(): object => Problem\Repeated::folded([self::problem(), self::problem()])[0],
                self::SHOWN,
            ],
            Problem\Retry::class => [static fn(): object => new Problem\Retry(), self::SHOWN],
            // sse
            Sse\SseError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Sse\Frame()->id(self::SECRET . "\n")),
                self::SHOWN,
            ],
            Sse\Limits::class => [static fn(): object => new Sse\Limits(), self::SHOWN],
            Sse\Event::class => [
                static fn(): object => new Sse\Parser()->feed("id: 1\ndata: " . self::SECRET . "\n\n")[0],
                self::SHOWN,
            ],
            Sse\Reconnect::class => [static fn(): object => Sse\Reconnect::resuming('7'), self::SHOWN],
            Sse\Parser::class => [
                static function (): object {
                    $parser = new Sse\Parser();
                    $parser->feed("data: " . self::SECRET . "\n");

                    return $parser;
                },
                self::SHOWN,
            ],
            Sse\Frame::class => [
                static fn(): object => Sse\Frame::message(self::SECRET)->comment(self::SECRET)->id('7'),
                self::SHOWN,
            ],
            // yaml: what a document holds is behind a method, and a refusal never quotes the text
            Yaml\YamlError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Yaml\Yaml::read('[' . self::SECRET)),
                self::SHOWN,
            ],
            Yaml\Limits::class => [static fn(): object => new Yaml\Limits(), self::SHOWN],
            Yaml\Options::class => [static fn(): object => new Yaml\Options(), self::SHOWN],
            Yaml\Yaml::class => [null, self::SHOWN],
            Yaml\Edit::class => [null, self::SHOWN],
            Yaml\Document::class => [static fn(): object => self::yaml(), self::SHOWN],
            Yaml\Node::class => [static fn(): object => self::yaml()->root(), self::SHOWN],
            Yaml\Mapping::class => [static fn(): object => self::yamlMapping(), self::SHOWN],
            Yaml\Sequence::class => [
                static fn(): object => self::yamlValue('[' . self::SECRET . ']'),
                self::SHOWN,
            ],
            Yaml\Key::class => [static fn(): object => self::yamlMapping()->members()[0][0], self::SHOWN],
            // schedule: an expression, a window and a refusal hold numbers and a zone, never the text
            Schedule\ScheduleError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Schedule\Cron::parse(self::SECRET)),
                self::SHOWN,
            ],
            Schedule\Wall::class => [static fn(): object => new Schedule\Wall(2026, 1, 1, 0, 0), self::SHOWN],
            Schedule\Cron::class => [static fn(): object => Schedule\Cron::parse('@daily'), self::SHOWN],
            Schedule\Schedule::class => [
                static fn(): object => new Schedule\Schedule(Schedule\Cron::parse('@daily'), 'UTC'),
                self::SHOWN,
            ],
            Schedule\Interval::class => [static fn(): object => new Schedule\Interval(15), self::SHOWN],
            Schedule\Fires::class => [
                static fn(): object => new Schedule\Schedule(Schedule\Cron::parse('@daily'), 'UTC')
                    ->fires(new DateTimeImmutable('2026-01-01T00:00:00Z')),
                self::SHOWN,
            ],
            Schedule\Stretch::class => [
                static fn(): object => new Schedule\Stretch(new DateTimeImmutable(), new DateTimeImmutable()),
                self::SHOWN,
            ],
            Schedule\Quiet::class => [static fn(): object => Schedule\Quiet::parse('22:00-07:00', 'UTC'), self::SHOWN],
            Schedule\Days::class => [static fn(): object => Schedule\Days::every(), self::SHOWN],
            Schedule\Part::class => [static fn(): object => Schedule\Part::parse('Mon 22:00-07:00'), self::SHOWN],
            Schedule\Weekly::class => [
                static fn(): object => Schedule\Weekly::parse('Mon-Fri 22:00-07:00; Sat-Sun', 'UTC'),
                self::SHOWN,
            ],
            // units
            Size::class => [null, self::SHOWN],
            Places::class => [static fn(): object => Places::one(), self::SHOWN],
            Written::class => [static fn(): object => Written::of(1_500_000_000, System::Decimal), self::SHOWN],
            UnitsError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Size::read(self::SECRET)),
                self::SHOWN,
            ],
            Duration::class => [null, self::SHOWN],
            TimeRate::class => [static fn(): object => TimeRate::read('120/m'), self::SHOWN],
            TimeError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Duration::read(self::SECRET)),
                self::SHOWN,
            ],
        ];
    }

    /** A component's classes may be made in a test of their own, as crypto's are. */
    public function testEveryClassTheExtensionRegistersIsMadeHereOrIsAnEnumOrAnInterface(): void
    {
        $made = array_keys([
            ...self::made(),
            ...CiPrintsNothingTest::made(),
            ...ConfigPrintsNothingTest::made(),
            ...CryptoPrintsNothingTest::made(),
            ...RedactPrintsNothingTest::made(),
            ...WebhookPrintsNothingTest::made(),
            ...HttpPrintsNothingTest::made(),
            ...IcalPrintsNothingTest::made(),
            ...IdentPrintsNothingTest::made(),
            ...SocketPrintsNothingTest::made(),
            ...TokenPrintsNothingTest::made(),
            ...EgressPrintsNothingTest::made(),
            ...CassettePrintsNothingTest::made(),
            ...CloudEventsPrintsNothingTest::made(),
            ...WebPushPrintsNothingTest::made(),
            ...TomlPrintsNothingTest::made(),
            ...ActivityPubPrintsNothingTest::made(),
            ...GatewayPrintsNothingTest::made(),
            ...MailPrintsNothingTest::made(),
            ...OAuthPrintsNothingTest::made(),
        ]);
        sort($made);
        $registered = array_values(array_filter(
            (new ReflectionExtension('lunarlight'))->getClassNames(),
            static fn(string $class): bool => !enum_exists($class) && !interface_exists($class),
        ));
        sort($registered);
        self::assertSame($registered, $made);
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /** A CODEOWNERS file of a section, with a line that another replaces. */
    private static function owned(): Codeowners\Codeowners
    {
        return new Codeowners\Codeowners(Codeowners\Forge::GitLab, "[Docs]\n*.md @one\n*.md @two\n");
    }

    /** What a check saw: {@see self::SECRET} in a text. */
    private static function seen(): Doctor\Evidence
    {
        return new Doctor\Evidence('url', new SecretText(['https://h/?token=', new Secret(self::SECRET)]));
    }

    /** A check that saw it. */
    private static function checked(): Doctor\Check
    {
        return new Doctor\Check('token', 'The token', Doctor\Status::Warn, 'It is old.')->with(self::seen());
    }

    /** A document whose one key and its value are the credential. */
    private static function yaml(): Yaml\Document
    {
        return Yaml\Yaml::read(self::SECRET . ': ' . self::SECRET . "\n");
    }

    /** The mapping of {@see self::yaml()}. */
    private static function yamlMapping(): Yaml\Mapping
    {
        $mapping = self::yamlValue(self::SECRET . ': ' . self::SECRET . "\n");
        if (!$mapping instanceof Yaml\Mapping) {
            throw new RuntimeException('the document is a mapping');
        }

        return $mapping;
    }

    /** The collection `text` holds. */
    private static function yamlValue(string $text): object
    {
        $value = Yaml\Yaml::read($text)->root()->value();
        if (!\is_object($value)) {
            throw new RuntimeException('the document is a collection');
        }

        return $value;
    }

    /**
     * A schema whose type is described by the credential, which the file written of it says.
     *
     * @return array<string, string>
     */
    private static function schema(): array
    {
        $schema = ['type' => 'object', 'description' => self::SECRET, 'properties' => ['a' => ['type' => 'string']]];

        return ['' => json_encode([...$schema, 'required' => ['a']], JSON_THROW_ON_ERROR)];
    }

    /** The refusal of a schema that describes itself by a credential, two of whose names are one in PHP. */
    private static function collided(): Codegen\Collided
    {
        $named = ['type' => 'object', 'description' => self::SECRET, 'properties' => ['a-b' => true, 'a_b' => true]];
        try {
            new Codegen\Generator(Codegen\Language::Php)->files(['' => json_encode($named, JSON_THROW_ON_ERROR)]);
        } catch (Codegen\Collided $collided) {
            return $collided;
        }
        self::fail('two names of one were written');
    }

    /** A problem code, as an application declares one. */
    private static function code(): Problem\Code
    {
        return Problem\Code::declare('ACME_E0001', 503, 'Closed', 'Wait.', 'https://acme.example/errors');
    }

    /** A problem whose detail holds the credential, which it withholds. */
    private static function problem(): Problem\Problem
    {
        return new Problem\Problem(self::code(), 'The bank did not answer.', 'm', 't')->withDetail(self::SECRET);
    }

    /** A secret of the value {@see self::SECRET}, bound to one host. */
    private static function bound(): Secret
    {
        return Secret::named('WEBHOOK_SECRET', self::SECRET)->onlyTo(['api.example']);
    }

    /** A collector whose address and header hold {@see self::SECRET}. */
    private static function collector(): Trace\Endpoint
    {
        return Trace\Endpoint::json(new Secret('https://collector.example/v1/traces?token=' . self::SECRET))
            ->withHeader('authorization', new Secret('Bearer ' . self::SECRET));
    }

    /** A tracer holding a span it was told {@see self::SECRET} in. */
    private static function tracer(): Trace\Tracer
    {
        $tracer = new Trace\Tracer('notes', self::collector(), new Redactor(), ['note' => self::SECRET]);
        $span = self::present($tracer->begin(self::SECRET));
        $span->set('note', self::SECRET);
        $span->end();

        return $tracer;
    }

    /** A meter that counted under {@see self::SECRET}. */
    private static function meter(): Trace\Meter
    {
        $meter = new Trace\Meter('notes', new Redactor(), 'delta');
        $meter->counter('requests')->add(1, ['note' => self::SECRET]);

        return $meter;
    }

    /**
     * `object`, which a test makes sure is there.
     *
     * @template T of object
     *
     * @param ?T $object
     *
     * @return T
     */
    private static function present(?object $object): object
    {
        self::assertNotNull($object);

        return $object;
    }

    /** The first candidate a glob's predicate is asked of. */
    private static function candidate(): object
    {
        $asked = null;
        $first = static function (Candidate $candidate) use (&$asked): bool {
            $asked ??= $candidate;

            return true;
        };
        new Glob('{a}', new GlobOptions()->slots(true))->captures('x', $first);

        return self::present($asked);
    }

    /** {@see self::SECRET} as a CBOR text: its head, a text of its length, and its bytes. */
    private static function cbor(): string
    {
        return \chr(0x60 + \strlen(self::SECRET)) . self::SECRET;
    }

    /** A robots.txt whose one rule disallows `/a`, with a credential in a comment, which is not read. */
    private static function robots(): Robots
    {
        return Robots::read('# ' . self::SECRET . "\nUser-agent: *\nDisallow: /a\n");
    }

    /**
     * A page whose one block names a person by a credential, a second that is no JSON for one, and
     * a tag it ends in, so that it holds a block, a node, a block skipped and a stop.
     */
    private static function page(): Page
    {
        $open = '<script type="application/ld+json">';

        return Page::read(
            $open . '{"@type":"Person","email":"' . self::SECRET . '"}</script>'
                . $open . '{"' . self::SECRET . '"}</script><p',
        );
    }

    /** A document whose member holds a credential, as its key and as its value. */
    private static function json(): Json\Document
    {
        return Json\Json::parse('{"' . self::SECRET . '": "' . self::SECRET . '"}');
    }

    /** Changes that put a credential into a text. */
    private static function edits(): Json\Edits
    {
        return Json\Json::parse('{}')->insert([], self::SECRET, Json\NewValue::string(self::SECRET));
    }

    /** The answer of an error whose message and data hold a credential. */
    private static function answers(): Json\RpcBatched
    {
        return Json\Rpc::answers(Json\Json::parse(
            '{"jsonrpc": "2.0", "error": {"code": 1, "message": "' . self::SECRET . '", "data": "'
                . self::SECRET . '"}, "id": "' . self::SECRET . '"}',
        ));
    }

    /** The one envelope `read` holds. */
    private static function rpc(Json\RpcBatched $read): object
    {
        return $read->items()[0];
    }

    /** The one answer `answers()` holds. */
    private static function answer(): Json\RpcAnswer
    {
        $answer = self::rpc(self::answers());
        self::assertInstanceOf(Json\RpcAnswer::class, $answer);

        return $answer;
    }
}
