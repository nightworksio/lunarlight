<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Exception;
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
use Lunarlight\Locale\Fault;
use Lunarlight\Locale\TagError;
use Lunarlight\Named\Budget;
use Lunarlight\Named\Nearest;
use Lunarlight\Native\Locale\AcceptLanguage;
use Lunarlight\Native\Locale\Range;
use Lunarlight\Native\Locale\Tag;
use Lunarlight\Native\MessageFormat\Formatter;
use Lunarlight\Native\MessageFormat\FunctionError;
use Lunarlight\Native\MessageFormat\Message;
use Lunarlight\Native\MessageFormat\Number;
use Lunarlight\Native\MessageFormat\PluralForms;
use Lunarlight\Native\MessageFormat\PluralRules;
use Lunarlight\Native\Redact\Alike;
use Lunarlight\Native\Redact\Gate;
use Lunarlight\Native\Redact\Keys;
use Lunarlight\Native\Redact\Redactor;
use Lunarlight\Native\Redact\Report;
use Lunarlight\Native\Redact\Shape;
use Lunarlight\Native\Redact\Spelling;
use Lunarlight\Native\Statement\Options;
use Lunarlight\Native\Statement\Reader;
use Lunarlight\Native\Trace;
use Lunarlight\Native\Webhook\BotFramework;
use Lunarlight\Native\Webhook\IdTokenRules;
use Lunarlight\Native\Webhook\Jwks;
use Lunarlight\Native\Webhook\Key;
use Lunarlight\Native\Webhook\OpenId;
use Lunarlight\Native\Webhook\PrivateKey;
use Lunarlight\Native\Webhook\Scheme;
use Lunarlight\Native\Webhook\Sent;
use Lunarlight\Native\Webhook\Signer;
use Lunarlight\Native\Webhook\Verifier;
use Lunarlight\Problem;
use Lunarlight\Redact\TooMany;
use Lunarlight\Schedule;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Shown\Shown;
use Lunarlight\Sse;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Units\Duration;
use Lunarlight\Units\Places;
use Lunarlight\Units\Rate as TimeRate;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;
use Lunarlight\Units\TimeError;
use Lunarlight\Units\UnitsError;
use Lunarlight\Units\Written;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Unsigned;
use Lunarlight\Webhook\UnsignedReason;
use Lunarlight\Yaml;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionExtension;
use ReflectionMethod;
use RuntimeException;
use Throwable;

/**
 * Nothing the extension holds can be printed (AGENTS.md rule 3). Every class it registers is in
 * the table here: each made holding a credential wherever it can hold one, and printed by
 * `var_dump`, `print_r`, `var_export`, `debug_zval_dump`, `json_encode`, a cast to an array and
 * the trace of a call it is handed to, none of which may show it, and refused by `serialize`. A
 * plain value it shows as a read-only property; only what holds a credential is behind a
 * method. Each refusal it is handed a credential in shows it neither in its message nor in its
 * trace. The credentials here are made up, and spelled in two halves so that no scanner reads
 * them as real ones.
 */
final class NothingPrintsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** A span's context, read from a request. */
    private const string TRACEPARENT = '00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01';

    /**
     * Every class the extension registers objects of, each made holding a credential wherever it
     * can hold one, with the text it holds that nothing may show; or `null` for a class that has
     * static methods alone, of which no object is made. An enum and an interface are left out: a
     * case holds its value alone, and an application implements an interface.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        $token = self::idToken();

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
                static fn(): object => self::thrown(static fn(): mixed => Breaker::fromArray([self::SECRET => 1])),
                self::SHOWN,
            ],
            Rate::class => [static fn(): object => new Rate(1000, 2), self::SHOWN],
            Taken::class => [static fn(): object => Bucket::full()->take(new Rate(1000)), self::SHOWN],
            Bucket::class => [static fn(): object => Bucket::fromArray(['full_at_ms' => 1]), self::SHOWN],
            UnreadableBucket::class => [
                static fn(): object => self::thrown(
                    static fn(): mixed => Bucket::fromArray(['full_at_ms' => self::SECRET]),
                ),
                self::SHOWN,
            ],
            // cbor
            CborError::class => [
                static fn(): object => self::thrown(static fn(): mixed => Document::read(self::cbor() . "\x00")),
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
                static fn(): object => self::thrown(
                    static fn(): mixed => Sitemap::read('<rss>' . self::SECRET . '</rss>'),
                ),
                self::SHOWN,
            ],
            WriteError::class => [
                static fn(): object => self::thrown(
                    static fn(): mixed => Sitemap::urls([new Entry("/\u{1}" . self::SECRET)])->write(),
                ),
                self::SHOWN,
            ],
            // csv: what a file holds is behind a method
            Csv\CsvError::class => [
                static fn(): object => self::thrown(static fn(): mixed => new Csv\Reading()->text('"' . self::SECRET)),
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
                static fn(): object => self::thrown(static fn(): mixed => new Glob(str_repeat(self::SECRET, 300))),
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
                static fn(): object => self::thrown(static fn(): mixed => Address::read(self::SECRET)),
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
                static fn(): object => self::thrown(static fn(): mixed => JsonLdDuration::read(self::SECRET)),
                self::SHOWN,
            ],
            Script::class => [null, self::SHOWN],
            // json: what a document says may be a credential, and is told by methods alone, so that
            // a dump shows where a value is and not what it says. A refusal names the byte, never
            // the text.
            Json\JsonError::class => [
                static fn(): object => self::thrown(static fn(): mixed => Json\Json::parse('{"' . self::SECRET)),
                self::SHOWN,
            ],
            Json\PointerError::class => [
                static fn(): object => self::thrown(static fn(): mixed => Json\Pointer::parse(self::SECRET)),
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
            // locale
            TagError::class => [static fn(): object => new TagError(Fault::Malformed, 'x'), self::SHOWN],
            Tag::class => [static fn(): object => Tag::parse('en-US'), self::SHOWN],
            Range::class => [static fn(): object => Range::parse('en'), self::SHOWN],
            'Lunarlight\\Native\\Locale\\Languages' => [null, self::SHOWN],
            AcceptLanguage::class => [static fn(): object => AcceptLanguage::read('en, nl;q=0.5'), self::SHOWN],
            // messageformat
            Number::class => [static fn(): object => new Number('1.50'), self::SHOWN],
            Message::class => [static fn(): object => Message::parse('Hello {$name}'), self::SHOWN],
            Formatter::class => [
                static fn(): object => new Formatter('en', null, ['own' => static fn(): string => self::SECRET]),
                self::SHOWN,
            ],
            FunctionError::class => [static fn(): object => new FunctionError('bad_option'), self::SHOWN],
            'Lunarlight\\Native\\MessageFormat\\Formatted' => [
                static fn(): object => new Formatter('en')->format(Message::parse('Hello'), ['name' => self::SECRET]),
                self::SHOWN,
            ],
            PluralRules::class => [static fn(): object => PluralRules::cardinal('en'), self::SHOWN],
            PluralForms::class => [
                static fn(): object => PluralForms::parse('nplurals=2; plural=n != 1;'),
                self::SHOWN,
            ],
            'Lunarlight\\Native\\MessageFormat\\Unreadable' => [
                static fn(): object => self::thrown(static fn(): mixed => Message::parse('{' . self::SECRET)),
                self::SHOWN,
            ],
            'Lunarlight\\Native\\MessageFormat\\Unevaluable' => [
                static fn(): object => self::thrown(
                    static fn(): mixed => PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('1'),
                ),
                self::SHOWN,
            ],
            // redact
            TooMany::class => [static fn(): object => new TooMany(), self::SHOWN],
            'Lunarlight\\Redact\\InvalidRule' => [
                static fn(): object => self::thrown(
                    static fn(): mixed => new Redactor(shapes: [new Shape('token', '(' . self::SECRET)]),
                ),
                self::SHOWN,
            ],
            'Lunarlight\\Redact\\Leak' => [
                static fn(): object => self::thrown(
                    static fn(): mixed => new Gate([self::SECRET])->check(self::SECRET),
                ),
                self::SHOWN,
            ],
            'Lunarlight\\Redact\\Checked' => [
                static fn(): object => new Gate([self::SECRET])->check('nothing to find'),
                self::SHOWN,
            ],
            Keys::class => [static fn(): object => Keys::credentials()->holding(self::SECRET), self::SHOWN],
            Shape::class => [static fn(): object => new Shape('token', self::SECRET), self::SHOWN],
            Report::class => [static function (): object {
                $report = new Report();
                new Redactor(known: ['token' => self::SECRET])->text('a ' . self::SECRET, $report);

                return $report;
            }, self::SHOWN],
            Redactor::class => [static fn(): object => new Redactor(known: ['token' => self::SECRET]), self::SHOWN],
            'Lunarlight\\Native\\Redact\\Stream' => [static function (): object {
                $stream = new Redactor(known: ['token' => self::SECRET])->stream();
                $stream->push('half of ' . substr(self::SECRET, 0, 12));

                return $stream;
            }, self::SHOWN],
            Gate::class => [static fn(): object => new Gate([self::SECRET]), self::SHOWN],
            Alike::class => [static fn(): object => new Alike(true, [32], true), self::SHOWN],
            Spelling::class => [null, self::SHOWN],
            // secret
            Secret::class => [static fn(): object => Secret::named('WEBHOOK_SECRET', self::SECRET), self::SHOWN],
            SecretText::class => [
                static fn(): object => SecretText::of('Bot ')->andSecret(Secret::of(self::SECRET))->and('!'),
                self::SHOWN,
            ],
            Withholder::class => [static fn(): object => Withholder::standard(), self::SHOWN],
            // statement
            'Lunarlight\\Native\\Statement\\Format' => [null, self::SHOWN],
            Options::class => [static fn(): object => new Options(2026), self::SHOWN],
            Reader::class => [null, self::SHOWN],
            'Lunarlight\\Native\\Statement\\Statement' => [
                static function (): object {
                    $path = Files::repository('vectors/statement/camt/batch.json');
                    $input = Vector::read($path)->input;
                    $bytes = Files::read(\dirname($path) . '/' . $input->text('file'));

                    return Reader::read($bytes, new Options(2026), 'camt053')[0];
                },
                // The account the statement is of.
                'NL45LUNA0000000001',
            ],
            'Lunarlight\\Native\\Statement\\Unreadable' => [
                static fn(): object => self::thrown(
                    static fn(): mixed => Reader::read('<' . self::SECRET, new Options(2026), 'camt053'),
                ),
                self::SHOWN,
            ],
            // trace: an endpoint's address and its headers are secrets, and a dump of an endpoint or
            // an export shows the host alone; what a span, a logger and a meter are told passes
            // through the redactor, and is not shown at all
            Trace\TraceparentError::class => [
                static fn(): object => self::thrown(static fn(): mixed => Trace\SpanContext::read(self::SECRET)),
                self::SHOWN,
            ],
            Trace\TraceStateError::class => [
                static fn(): object => self::thrown(
                    static fn(): mixed => Trace\TraceState::read(['a=' . self::SECRET . ',A=b']),
                ),
                self::SHOWN,
            ],
            Trace\ExportError::class => [
                static fn(): object => self::thrown(static function (): mixed {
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
            Problem\Repeated::class => [
                static fn(): object => Problem\Repeated::folded([self::problem(), self::problem()])[0],
                self::SHOWN,
            ],
            Problem\Retry::class => [static fn(): object => new Problem\Retry(), self::SHOWN],
            // sse
            Sse\SseError::class => [
                static fn(): object => self::thrown(static fn(): mixed => new Sse\Frame()->id(self::SECRET . "\n")),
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
                static fn(): object => self::thrown(static fn(): mixed => Yaml\Yaml::read('[' . self::SECRET)),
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
                static fn(): object => self::thrown(static fn(): mixed => Schedule\Cron::parse(self::SECRET)),
                self::SHOWN,
            ],
            Schedule\Wall::class => [static fn(): object => new Schedule\Wall(2026, 1, 1, 0, 0), self::SHOWN],
            Schedule\Cron::class => [static fn(): object => Schedule\Cron::parse('@daily'), self::SHOWN],
            Schedule\Schedule::class => [
                static fn(): object => new Schedule\Schedule(Schedule\Cron::parse('@daily'), 'UTC'),
                self::SHOWN,
            ],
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
                static fn(): object => self::thrown(static fn(): mixed => Size::read(self::SECRET)),
                self::SHOWN,
            ],
            Duration::class => [null, self::SHOWN],
            TimeRate::class => [static fn(): object => TimeRate::read('120/m'), self::SHOWN],
            TimeError::class => [
                static fn(): object => self::thrown(static fn(): mixed => Duration::read(self::SECRET)),
                self::SHOWN,
            ],
            // webhook
            Refused::class => [
                static fn(): object => Refused::unkept(
                    new RuntimeException('postgres://lunarlight:' . self::SECRET . '@db.example.test is away'),
                ),
                self::SHOWN,
            ],
            Unsigned::class => [static fn(): object => new Unsigned(UnsignedReason::WrongKey), self::SHOWN],
            Key::class => [static fn(): object => new Key(self::SECRET, 'first'), self::SHOWN],
            Sent::class => [
                static fn(): object => new Sent('POST', 'https://user:' . self::SECRET . '@example.test/hook'),
                self::SHOWN,
            ],
            Scheme::class => [static fn(): object => Scheme::token('X-Token'), self::SHOWN],
            Verifier::class => [static fn(): object => new Verifier('stripe', new Key(self::SECRET)), self::SHOWN],
            'Lunarlight\\Native\\Webhook\\Verified' => [
                static fn(): object => new Verifier(Scheme::token('X-Token'), self::SECRET)
                    ->verify(['X-Token' => self::SECRET], self::SECRET),
                self::SHOWN,
            ],
            OpenId::class => [
                static fn(): object => new OpenId(
                    ['https://issuer.example.test'],
                    'audience',
                    self::SECRET . '@example.test',
                ),
                self::SHOWN,
            ],
            Jwks::class => [static fn(): object => Jwks::read($token['jwks']), self::SHOWN],
            IdTokenRules::class => [
                static fn(): object => new IdTokenRules(
                    ['https://issuer.example.test'],
                    ['audience'],
                    null,
                    self::SECRET,
                    ['RS256'],
                    [],
                    ['sub' => self::SECRET],
                )->withAccessToken(self::SECRET)->withCode(self::SECRET)->withRequiredHashes(),
                self::SHOWN,
            ],
            'Lunarlight\\Native\\Webhook\\Screened' => [
                static fn(): object => $token['rules']->screen($token['token'], $token['clock']),
                $token['subject'],
            ],
            // A bot's app id is the audience each of its tokens names, which a dump shows as a key's id.
            BotFramework::class => [
                static fn(): object => new BotFramework('00000000-0000-0000-0000-000000000001'),
                self::SHOWN,
            ],
            // The ids of the keys a set publishes, which every caller may read.
            'Lunarlight\\Native\\Webhook\\Endorsement' => [
                static fn(): object => BotFramework::endorsement(Jwks::read($token['jwks']), 'msteams'),
                self::SHOWN,
            ],
            'Lunarlight\\Native\\Webhook\\IdToken' => [
                static fn(): object => $token['rules']
                    ->check($token['token'], Jwks::read($token['jwks']), $token['clock']),
                $token['subject'],
            ],
            PrivateKey::class => [static fn(): object => new PrivateKey(self::pem(), 'k1'), self::keyShown()],
            Signer::class => [static fn(): object => new Signer('stripe', self::SECRET), self::SHOWN],
        ];
    }

    public function testEveryClassTheExtensionRegistersIsMadeHereOrIsAnEnumOrAnInterface(): void
    {
        $made = array_keys(self::made());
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
        if ($made === null) {
            $name = (string) $this->dataName();
            self::assertTrue(class_exists($name), $name);
            $class = new ReflectionClass($name);
            foreach ($class->getMethods(ReflectionMethod::IS_PUBLIC) as $method) {
                self::assertTrue($method->isStatic() || $method->isConstructor(), "{$class->name}::{$method->name}");
            }

            return;
        }
        // An exception made here keeps no arguments in its trace, whose frames below its own are
        // PHPUnit's: the arguments of a refusal's own frames are read by the test of traces.
        $previous = ini_set('zend.exception_ignore_args', '1');
        try {
            $holder = $made();
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }
        self::assertSame($this->dataName(), $holder::class);
        foreach (self::printed($holder) as $printer => $printed) {
            self::assertStringNotContainsString($held, $printed, $printer);
        }
    }

    public function testWhatARedactorTookOutOfATextIsASecretThatPrintsNothing(): void
    {
        $taken = new Redactor(known: ['token' => self::SECRET])->taken('sent with ' . self::SECRET);
        self::assertCount(1, $taken);
        foreach (self::printed($taken[0]) as $printer => $printed) {
            self::assertStringNotContainsString(self::SHOWN, $printed, $printer);
        }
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

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a kept breaker that holds a text' => [
                static fn(): mixed => Breaker::fromArray(['failures' => self::SECRET, 'trips' => 0]),
            ],
            'a kept bucket of another member' => [static fn(): mixed => Bucket::fromArray([self::SECRET => 1])],
            'a text that is no address' => [static fn(): mixed => Address::read(self::SECRET)],
            'a range whose prefix is no number' => [
                static fn(): mixed => IpRange::read('192.0.2.0/' . self::SECRET),
            ],
            'a vendor there is not' => [static fn(): mixed => new Verifier('nobody', self::SECRET)],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a key that is no key' => [static fn(): mixed => new Verifier('stripe', self::SECRET, [self::SECRET])],
            'a known value in a list that has no text' => [
                static fn(): mixed => new Redactor(
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    known: ['token' => [self::SECRET, (object) ['token' => self::SECRET]]],
                ),
            ],
            'a secret of a gate that is not UTF-8' => [static fn(): mixed => new Gate([self::SECRET, "\xFF"])],
            'a value that is no JSON' => [
                static fn(): mixed => new Alike(true, [32], true)->difference(self::SECRET, "\xFF"),
            ],
            'a spelling there is not' => [static fn(): mixed => Spelling::of('nothing', self::SECRET)],
            'a known value that has no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Redactor(known: [self::SECRET => (object) ['token' => self::SECRET]]),
            ],
            'a body without its headers' => [
                static fn(): mixed => new Verifier('stripe', self::SECRET)->verify([], self::SECRET),
            ],
            'keys that are no JSON' => [static fn(): mixed => Jwks::read('{"keys": "' . self::SECRET . '"')],
            'a refusal of the store that failed' => [
                static fn(): mixed => throw new Refused(Reason::Unkept, previous: new RuntimeException(self::SECRET)),
            ],
            'a key that is no PEM' => [static fn(): mixed => new PrivateKey(self::SECRET)],
            'a message that cannot be read' => [static fn(): mixed => Message::parse('{' . self::SECRET)],
            'a count that has no form' => [
                static fn(): mixed => PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('1'),
            ],
            'a text with a secret in it' => [static fn(): mixed => new Gate([self::SECRET])->check(self::SECRET)],
            'a text that is not UTF-8' => [static fn(): mixed => new SecretText([self::SECRET, "\xFF"])],
            'a known secret of no Secret' => [
                static fn(): mixed => SecretText::withoutSecrets(
                    self::SECRET,
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    [self::SECRET],
                    static fn(): string => '',
                ),
            ],
            'a stand-in that answers no text' => [
                static fn(): mixed => SecretText::withoutSecrets(
                    self::SECRET,
                    [Secret::of(self::SECRET)],
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    static fn(): int => 7,
                ),
            ],
            'a known name of no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Nearest::to(self::SECRET, [self::SECRET, 1]),
            ],
            'a count below zero' => [static fn(): mixed => Withholder::standard()->excerpt(self::SECRET, -1)],
            'a statement that cannot be read' => [
                static fn(): mixed => Reader::read('<' . self::SECRET, new Options(2026), 'camt053'),
            ],
            'a file with an unclosed quote' => [static fn(): mixed => new Csv\Reading()->text('"' . self::SECRET)],
            'a cell that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Csv\Writer()->row([self::SECRET, 1]),
            ],
            'a text that is not YAML' => [static fn(): mixed => Yaml\Yaml::read('[' . self::SECRET)],
            'a key written twice' => [
                static fn(): mixed => Yaml\Yaml::read(self::SECRET . ": 1\n" . self::SECRET . ": 2\n"),
            ],
            'an edit at no path' => [static fn(): mixed => Yaml\Edit::set('a: 1', [self::SECRET], self::SECRET)],
            'an expression that is no schedule' => [static fn(): mixed => Schedule\Cron::parse(self::SECRET)],
            'a window that is no window' => [static fn(): mixed => Schedule\Quiet::parse(self::SECRET, 'UTC')],
            'days that are no days' => [static fn(): mixed => Schedule\Days::parse(self::SECRET)],
            'a part that is no part' => [static fn(): mixed => Schedule\Part::parse(self::SECRET)],
            'a weekly window that is none' => [static fn(): mixed => Schedule\Weekly::parse(self::SECRET, 'UTC')],
            'a problem told to wait less than nothing' => [static fn(): mixed => self::problem()->withRetryAfter(-1)],
            'an event id that breaks its line' => [static fn(): mixed => new Sse\Frame()->id(self::SECRET . "\n")],
            'an event id no header carries' => [static fn(): mixed => Sse\Reconnect::resuming(self::SECRET . ' ')],
            'a stream past its limit' => [
                static fn(): mixed => new Sse\Parser(new Sse\Limits()->line(4))->feed('data: ' . self::SECRET . "\n"),
            ],
            'a size that is no size' => [static fn(): mixed => Size::read(self::SECRET)],
            'a length of time that is no length' => [static fn(): mixed => Duration::read(self::SECRET)],
            'a rate that is no rate' => [static fn(): mixed => TimeRate::read(self::SECRET)],
            'a text that is no duration' => [static fn(): mixed => JsonLdDuration::read(self::SECRET)],
            'a script that is no JSON' => [static fn(): mixed => Script::text('{"' . self::SECRET)],
            'an element that is no JSON' => [static fn(): mixed => Script::element('{"' . self::SECRET)],
            'a document that is no JSON' => [static fn(): mixed => Json\Json::parse('{"' . self::SECRET)],
            'a pointer that is no pointer' => [static fn(): mixed => Json\Pointer::parse(self::SECRET)],
            'a member added to no object' => [
                static fn(): mixed => Json\Json::parse('[]')
                    ->insert([], self::SECRET, Json\NewValue::string(self::SECRET)),
            ],
            'a raw value that is no JSON' => [
                static fn(): mixed => Json\Json::parse('[1]')->set([0], Json\NewValue::raw(self::SECRET)),
            ],
            'changes to a text they do not fit' => [
                static fn(): mixed => Json\Json::parse('[1]')->set([0], Json\NewValue::string(self::SECRET))
                    ->apply(''),
            ],
            'a token that is no token' => [
                static fn(): mixed => self::rules(['https://issuer.example.test'], ['audience'])->screen(self::SECRET),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        $previous = ini_set('zend.exception_ignore_args', '0');
        try {
            $refused();
            self::fail('it was not refused');
        } catch (Throwable $thrown) {
            for ($exception = $thrown; $exception !== null; $exception = $exception->getPrevious()) {
                if ($exception->getMessage() === self::SECRET) {
                    // The exception the caller handed as the one before, which is the caller's own.
                    continue;
                }
                self::assertStringNotContainsString(self::SHOWN, $exception->getMessage());
                self::assertStringNotContainsString(self::SHOWN, $exception->getTraceAsString());
                foreach ($exception->getTrace() as $frame) {
                    if (str_starts_with($frame['class'] ?? '', 'Lunarlight\\')) {
                        self::assertStringNotContainsString(self::SHOWN, print_r($frame['args'] ?? [], true));
                    }
                }
            }
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }
    }

    /**
     * What each way PHP has of printing an object shows of `holder`, by its name: its printers,
     * a cast to an array, JSON, and the trace of a call it is handed to. Serialisation it refuses.
     *
     * @return array<string, string>
     */
    private static function printed(object $holder): array
    {
        $printed = [];
        foreach (['var_dump', 'print_r', 'var_export', 'debug_zval_dump'] as $printer) {
            ob_start();
            $printer($holder);
            $printed[$printer] = (string) ob_get_clean();
        }
        $printed['json_encode'] = (string) json_encode($holder);
        $printed['(array)'] = print_r((array) $holder, true);
        try {
            $printed['serialize'] = serialize($holder);
            self::fail($holder::class . ' was serialised');
        } catch (Exception $refused) {
            self::assertSame('Serialization of \'' . $holder::class . '\' is not allowed', $refused->getMessage());
        }
        $previous = ini_set('zend.exception_ignore_args', '0');
        try {
            $thrown = self::thrown(static fn(object $handed): never => throw new RuntimeException('handed'), $holder);
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
        }
        // The frame of the call it is handed to; the frames below it are PHPUnit's own.
        $printed['a trace'] = $thrown->getTraceAsString() . print_r($thrown->getTrace()[0]['args'] ?? [], true);

        return $printed;
    }

    /** What `call` throws, given `arguments`. */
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

    private static function thrown(Closure $call, mixed ...$arguments): Throwable
    {
        try {
            $call(...$arguments);
        } catch (Throwable $thrown) {
            return $thrown;
        }
        self::fail('it was not refused');
    }

    /**
     * A token of the webhook vectors' that the rules accept, with its keys, its time and who it is
     * about, which only a method of what is made of it says.
     *
     * @return array{rules: IdTokenRules, token: string, jwks: string, clock: Stopped, subject: string}
     */
    private static function idToken(): array
    {
        $input = Vector::read(Files::repository('vectors/webhook/id-token/accepted.json'))->input;
        $token = $input->object('id_token');

        return [
            'rules' => self::rules($token->texts('issuers'), $token->texts('audiences')),
            'token' => $token->text('token'),
            'jwks' => Vector::json($token->any('jwks')),
            'clock' => Stopped::at($input->text('now')),
            'subject' => 'repo:org/plugin:ref:refs/heads/main',
        ];
    }

    /**
     * The rules of a token of `issuers` for `audiences`, signed by RSA, which ask nothing else.
     *
     * @param list<string> $issuers
     * @param list<string> $audiences
     */
    private static function rules(array $issuers, array $audiences): IdTokenRules
    {
        return new IdTokenRules($issuers, $audiences, null, null, ['RS256'], [], []);
    }

    /**
     * An Ed25519 private key as PKCS #8 in PEM, made from its DER here, so that no key is written
     * in a file: its algorithm's identifier, and a seed of bytes that spell {@see self::SHOWN}.
     */
    private static function pem(): string
    {
        return '-----BEGIN ' . "PRIVATE KEY-----\n" . chunk_split(base64_encode(self::der()), 64, "\n")
            . '-----END ' . "PRIVATE KEY-----\n";
    }

    /** The key's DER: the identifier of Ed25519 in PKCS #8, then its 32 bytes of seed. */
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

    private static function der(): string
    {
        return hex2bin('302e020100300506032b657004220420') . str_pad(self::SHOWN, 32, '.');
    }

    /**
     * What no printing of the key may show: its seed as the PEM writes it, from the first of its
     * characters that the identifier before it has no part in.
     */
    private static function keyShown(): string
    {
        return substr(base64_encode(self::der()), 24, 20);
    }
}
