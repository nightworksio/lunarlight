<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\ActivityPub;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Bucket;
use Lunarlight\Cassette;
use Lunarlight\Ci;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\CloudEvents;
use Lunarlight\Codegen;
use Lunarlight\Config;
use Lunarlight\Crypto;
use Lunarlight\Csv;
use Lunarlight\Doctor;
use Lunarlight\Gateway;
use Lunarlight\Http;
use Lunarlight\Ical;
use Lunarlight\Ident;
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Range as IpRange;
use Lunarlight\Json;
use Lunarlight\JsonLd\Duration as JsonLdDuration;
use Lunarlight\JsonLd\Script;
use Lunarlight\Mail;
use Lunarlight\Merge;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\PluralForms;
use Lunarlight\MessageFormat\Pseudo;
use Lunarlight\Named\Nearest;
use Lunarlight\OAuth;
use Lunarlight\Problem;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Gate;
use Lunarlight\Redact\Learned;
use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Lunarlight\Redact\Spelling;
use Lunarlight\Schedule;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Sse;
use Lunarlight\Statement;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Sending;
use Lunarlight\Token;
use Lunarlight\Toml;
use Lunarlight\Units\Duration;
use Lunarlight\Units\Rate as TimeRate;
use Lunarlight\Units\Size;
use Lunarlight\Webhook\IdTokenRules;
use Lunarlight\Webhook\Jwks;
use Lunarlight\Webhook\PrivateKey;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Verifier;
use Lunarlight\WebPush;
use Lunarlight\Yaml;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use RuntimeException;
use stdClass;
use Throwable;

/**
 * No refusal shows a credential it was handed (AGENTS.md rule 3): neither its message, nor its
 * trace, nor the arguments of the extension's frames in it. NothingPrintsTest holds every class
 * the extension registers to the same as it is printed. The credentials here are made up, and
 * spelled in two halves so that no scanner reads them as real ones.
 */
final class NoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** The private key the tests of a key handed where none is taken hand over, drawn once. */
    private static ?Crypto\PrivateKey $key = null;

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a kept breaker that holds a text' => [
                static fn(): mixed => Breaker::fromArray(['failures' => self::SECRET, 'trips' => 0]),
            ],
            'a kept bucket of another member' => [static fn(): mixed => Bucket::fromArray([self::SECRET => 1])],
            'an application\'s own object that is none' => [
                static fn(): mixed => new Doctor\Report('doctor', [], '["' . self::SECRET . '"]'),
            ],
            'what a check saw that is neither a text nor a secret' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Doctor\Evidence('token', [self::SECRET]),
            ],
            'a cassette that is none' => [static fn(): mixed => new Cassette\Cassette(self::SECRET)],
            'the variables of a job no CI runs' => [
                static fn(): mixed => Ci\IdToken::find(['TOKEN' => self::SECRET]),
            ],
            'a variable of a job that is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Ci\IdToken::detect(['TOKEN' => [self::SECRET]]),
            ],
            'a .env file with no such key' => [
                static function (): void {
                    Config\Dotenv::read('')->set('A', self::SECRET);
                },
            ],
            'a PHP file that is none' => [static fn(): mixed => Config\Php::read(self::SECRET)],
            'a file its format refuses' => [
                static fn(): mixed => Config\Path::get(Config\Format::Json, self::SECRET, ['a']),
            ],
            'a value a file has no place for' => [
                static fn(): mixed => Config\Path::set(Config\Format::Dotenv, '', ['a', 'b'], self::SECRET),
            ],
            'a region\'s body that ends it' => [
                static fn(): mixed => new Config\Regions('> ', '< ')->put('', 'x', '< ' . self::SECRET),
            ],
            'a calendar that is none' => [static fn(): mixed => Ical\Calendar::read(self::SECRET)],
            'a stream of calendars that is none' => [static fn(): mixed => Ical\Calendar::readAll(self::SECRET)],
            'a token no key reads' => [
                static fn(): mixed => new Token\Keys()->read(Secret::of(self::SECRET), new Token\Expect('invite')),
            ],
            'a code typed that is no code' => [
                static fn(): mixed => new Token\Codes(new Crypto\SharedKey(random_bytes(32)))
                    ->kept('sign-in', 'ada', Secret::of(self::SECRET)),
            ],
            'an app\'s secret that is no base32' => [static fn(): mixed => Token\Totp::fromBase32(self::SECRET)],
            'a TOML file that is none' => [static fn(): mixed => Toml\Toml::read('a = "' . self::SECRET)],
            'a TOML value set where there is none' => [
                static function (): void {
                    Toml\Toml::read('')->set([self::SECRET], Toml\Value::text(self::SECRET));
                },
            ],
            'a TOML key inserted twice' => [
                static function (): void {
                    Toml\Toml::read('a = 1')->insert([], 'a', Toml\Value::text(self::SECRET));
                },
            ],
            'a TOML setting a program refuses' => [
                static function (): void {
                    throw Toml\TomlError::setting('a = "' . self::SECRET . '"', ['a']);
                },
            ],
            'an endpoint that is no URL' => [static fn(): mixed => WebPush\Endpoint::of(self::SECRET)],
            'an endpoint of another scheme' => [
                static fn(): mixed => WebPush\Endpoint::of('http://push.example.net/' . self::SECRET),
            ],
            'a subscription that is no JSON' => [static fn(): mixed => WebPush\Subscription::fromJson(self::SECRET)],
            'a subscription whose secret is no base64url' => [
                static fn(): mixed => WebPush\Subscription::fromBase64url(
                    'https://push.example.net/push/' . self::SECRET,
                    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                    new Secret(self::SECRET . '!', 'auth'),
                ),
            ],
            'a payload too long to push' => [
                static fn(): mixed => new WebPush\Sender(
                    Crypto\VapidKey::of(Crypto\PrivateKey::drawn(Crypto\KeyKind::EcP256)),
                    Crypto\Subject::of('mailto:push@example.com'),
                )->request(
                    WebPush\Subscription::fromBase64url(
                        'https://push.example.net/push/' . self::SECRET,
                        'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                        new Secret('BTBZMqHH6r4Tts7J_aSIgg', 'auth'),
                    ),
                    WebPush\Message::of(str_repeat(self::SECRET, 400), 60),
                ),
            ],
            'a delivery whose signature cannot be read' => [
                static fn(): mixed => new ActivityPub\Inbox('inbox.example')->check(
                    'POST',
                    '/inbox?token=' . self::SECRET,
                    Http\Headers::received([['Signature', self::SECRET]]),
                    self::SECRET,
                ),
            ],
            'a frame that is no JSON, holding a token' => [
                static function (): mixed {
                    $session = new Gateway\Discord\Session(
                        Secret::of(self::SECRET),
                        new Gateway\Discord\Identify(0),
                        new Gateway\Discord\Settings(),
                    );
                    $session->start(new DateTimeImmutable());

                    return $session->received(new DateTimeImmutable(), '{"token": "' . self::SECRET);
                },
            ],
            'an app-level token its header cannot carry' => [
                static fn(): mixed => new Gateway\Slack\Session(
                    Secret::of(self::SECRET . "\n"),
                    new Gateway\Slack\Settings(),
                ),
            ],
            'an acknowledgement with no connection, carrying a token' => [
                static fn(): mixed => new Gateway\Slack\Session(Secret::of('xapp-1'), new Gateway\Slack\Settings())
                    ->acknowledge('e-1', '{"token": "' . self::SECRET . '"}'),
            ],
            'a password its mechanism cannot carry' => [
                static fn(): mixed => Mail\Auth::plain('sender', Secret::of(self::SECRET . "\0")),
            ],
            'a password that is not UTF-8' => [
                static fn(): mixed => Mail\Auth::login('sender', Secret::of(self::SECRET . "\xFF")),
            ],
            "a provider's token its header cannot carry" => [
                static fn(): mixed => Mail\Vendors\Api::postmark(Secret::of(self::SECRET . "\r\n")),
            ],
            'a field the message writes, holding a token' => [
                static fn(): mixed => new Mail\Message(
                    Mail\Mailbox::parse('releases@example.org'),
                    new Mail\Recipients([Mail\Mailbox::parse('ops@example.org')]),
                    new Mail\MessageId('1a2b3c', 'example.org'),
                    new DateTimeImmutable(),
                )->field('Subject', self::SECRET),
            ],
            'a message holding a token that DATA cannot carry' => [
                static fn(): mixed => Mail\Mail::stuffed(self::SECRET . "\n"),
            ],
            'a server that sends no reply, repeating a token' => [
                static fn(): mixed => Mail\Dialogue::probing('client.example.org', Mail\Opening::Tls)
                    ->receive(self::SECRET . "\r\n"),
            ],
            'a PKCE verifier too short to be one' => [
                static fn(): mixed => new OAuth\Verifier(Secret::of(self::SECRET)),
            ],
            'a state that is no text of a URL' => [
                static fn(): mixed => new OAuth\State(Secret::of(self::SECRET . "\n")),
            ],
            'a callback of another state, carrying a code' => [
                static fn(): mixed => OAuth\Authorization::callback(
                    'https://app.example/back?code=' . self::SECRET . '&state=theirs',
                    new OAuth\State(Secret::of('ours')),
                ),
            ],
            'a refresh token that is not UTF-8' => [
                static fn(): mixed => OAuth\Grant::refresh(Secret::of(self::SECRET . "\xFF")),
            ],
            'an answer of a token that is no JSON, holding one' => [
                static fn(): mixed => OAuth\Token::read(
                    new Http\Response(200, null, '{"access_token":"' . self::SECRET . '"'),
                ),
            ],
            'a token presented that is no JWT' => [
                static fn(): mixed => new OAuth\ProviderKeys(OAuth\Metadata::read(
                    new Http\Response(200, null, '{"issuer":"https://id.example","jwks_uri":"https://id.example/k"}'),
                    'https://id.example',
                ))->keyOf(
                    static fn(): never => throw new RuntimeException('nobody is asked'),
                    Secret::of(self::SECRET),
                ),
            ],
            'an opaque token of no prefix the issuer writes' => [
                static fn(): mixed => new OAuth\Introspector(
                    'https://id.example/introspect',
                    OAuth\Client::basic('notes-api', Secret::of('s3cr3t')),
                )->prefix('tok_')->check(
                    static fn(): never => throw new RuntimeException('nobody is asked'),
                    Secret::of(self::SECRET),
                ),
            ],
            'a text that is no GTIN' => [static fn(): mixed => Ident\Gtin::read(self::SECRET)],
            'a text that is no IBAN' => [static fn(): mixed => Ident\Iban::read('NL' . self::SECRET)],
            'a text that is no KvK number' => [static fn(): mixed => Ident\Kvk::read(self::SECRET)],
            'a text that is no postcode' => [static fn(): mixed => Ident\Postcode::read(self::SECRET)],
            'a text that is no VAT number' => [static fn(): mixed => Ident\Vat::read('NL' . self::SECRET)],
            'a text that is no VAT number of its country' => [
                static fn(): mixed => Ident\Vat::readIn(Ident\Country::Netherlands, self::SECRET),
            ],
            'a text that is no phone number' => [static fn(): mixed => Ident\Phone::read('+' . self::SECRET)],
            'a text that is no phone number where it is read' => [
                static fn(): mixed => Ident\Phone::readIn(
                    self::SECRET,
                    Ident\Dialling::of(31) ?? throw new RuntimeException('a plan'),
                ),
            ],
            'a text that is no address' => [static fn(): mixed => Address::read(self::SECRET)],
            'a range whose prefix is no number' => [
                static fn(): mixed => IpRange::read('192.0.2.0/' . self::SECRET),
            ],
            'a vendor there is not' => [static fn(): mixed => new Verifier('nobody', self::SECRET)],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a key that is no key' => [static fn(): mixed => new Verifier('stripe', self::SECRET, [self::SECRET])],
            'a known value in a list that has no text' => [
                static fn(): mixed => new Redactor(new Rules(
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    known: ['token' => [self::SECRET, (object) ['token' => self::SECRET]]],
                )),
            ],
            'a secret of a gate that is not UTF-8' => [static fn(): mixed => new Gate([self::SECRET, "\xFF"])],
            'a value that is no JSON' => [
                static fn(): mixed => new Alike(true, [32], true)->difference(self::SECRET, "\xFF"),
            ],
            'a learned secret that is not UTF-8' => [
                static function (): void {
                    new Learned(8, new Rules(known: [self::SECRET]))->keep(Secret::of(self::SECRET . "\xFF"));
                },
            ],
            'values learned of no shortest' => [static fn(): mixed => new Learned(0, new Rules(known: [self::SECRET]))],
            'a learned secret kept until no date' => [
                static function (): void {
                    $learned = new Learned(8, new Rules(known: [self::SECRET]));
                    // @phpstan-ignore argument.type (a time that is none, on purpose, to be refused)
                    $learned->keepUntil(new Secret(self::SECRET), new stdClass());
                },
            ],
            'a spelling there is not' => [static fn(): mixed => Spelling::of('nothing', self::SECRET)],
            'a value handed that is not UTF-8' => [
                static fn(): mixed => new Rules(handed: [self::SECRET . "\xFF"]),
            ],
            'a known value that has no text' => [
                static fn(): mixed => new Redactor(
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    new Rules(known: [self::SECRET => (object) ['token' => self::SECRET]]),
                ),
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
            'a message that cannot be written as a pseudo-localised one' => [
                static fn(): mixed => Pseudo::preset('expanded')->write('{' . self::SECRET, 'mf1'),
            ],
            'a message of Laravel that is too long to write' => [
                static fn(): mixed => Pseudo::preset('expanded')->laravel(str_repeat(self::SECRET, 9000)),
            ],
            'a text with a range to keep out of its place' => [
                static fn(): mixed => Pseudo::preset('expanded')->keeping(self::SECRET, [[1, 0]]),
            ],
            'a count that has no form' => [
                static fn(): mixed => PluralForms::parse('nplurals=2; plural=n/0;')->evaluate('1'),
            ],
            'a text with a secret in it' => [static fn(): mixed => new Gate([self::SECRET])->check(self::SECRET)],
            'a text that is not UTF-8' => [static fn(): mixed => new SecretText([self::SECRET, "\xFF"])],
            'a host that is a URL with a login' => [
                static fn(): mixed => Secret::of(self::SECRET)->onlyTo(['https://u:' . self::SECRET . '@api.example/']),
            ],
            'a host of no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Bound([self::SECRET, 7]),
            ],
            'a host of a binding that is no host' => [static fn(): mixed => Bound::of([self::SECRET . '/'])],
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
                static fn(): mixed => Statement\Reader::read(
                    '<' . self::SECRET,
                    new Statement\Options(2026),
                    Statement\Format::Camt053,
                ),
            ],
            'a file with an unclosed quote' => [static fn(): mixed => new Csv\Reading()->text('"' . self::SECRET)],
            'a cell that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Csv\Writer()->row([self::SECRET, 1]),
            ],
            'a text of too many lines' => [
                static fn(): mixed => Merge\TextMerge::of(
                    self::SECRET . "\n" . self::SECRET,
                    self::SECRET,
                    self::SECRET,
                    new Merge\Limits()->lines(1),
                ),
            ],
            'a value of a map that is none' => [
                static fn(): mixed => Merge\Keyed::merge(
                    [self::SECRET => self::SECRET],
                    [self::SECRET => new stdClass()],
                    [self::SECRET => [self::SECRET]],
                ),
            ],
            'a digest that is no string' => [
                static fn(): mixed => Merge\Keyed::digested(
                    [self::SECRET => self::SECRET],
                    [self::SECRET => self::SECRET],
                    [self::SECRET => self::SECRET],
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    [self::SECRET => 1],
                    [self::SECRET => self::SECRET],
                ),
            ],
            'a text that is not YAML' => [static fn(): mixed => Yaml\Yaml::read('[' . self::SECRET)],
            'a key written twice' => [
                static fn(): mixed => Yaml\Yaml::read(self::SECRET . ": 1\n" . self::SECRET . ": 2\n"),
            ],
            'an edit at no path' => [static fn(): mixed => Yaml\Edit::set('a: 1', [self::SECRET], self::SECRET)],
            'documents that are no schema' => [
                static fn(): mixed => new Codegen\Generator(Codegen\Language::Php)->files(['' => self::SECRET]),
            ],
            'a file of a schema not read back' => [
                static fn(): mixed => new Codegen\Generator(Codegen\Language::Php)->kept(
                    ['' => '{"type": "object", "description": "' . self::SECRET . '", "properties": {"a": {}}}'],
                    static fn(): string => 'not read',
                ),
            ],
            'a literal of no style' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Codegen\Language::Php->literal(self::SECRET, new stdClass()),
            ],
            'a name of no casing' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Codegen\Language::Php->identifier(self::SECRET, 'snake', Codegen\Place::Type),
            ],
            'a subject in no bucket' => [static fn(): mixed => Crypto\Bucket::of('checkout', self::SECRET, 0)],
            'a subject in a share below zero' => [
                static fn(): mixed => Crypto\Bucket::rollout('search', self::SECRET, -1),
            ],
            'a key that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Crypto\SharedKey([self::SECRET]),
            ],
            'a key of no bytes' => [static fn(): mixed => new Crypto\SharedKey('', 'RECORD_KEY')],
            'a message that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->hmac(Crypto\Hash::Sha256, [self::SECRET]),
            ],
            'bytes to hash that are no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Hash::Sha256->digest([self::SECRET]),
            ],
            'a value sealed under a key it was not' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET, 'RECORD_KEY')
                    ->open(new Crypto\Sealing('app/token/1'), self::SECRET),
            ],
            'a value sealed with a randomizer that has no bytes' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->seal(
                    new Crypto\Sealing('app/token/1'),
                    self::SECRET,
                    new Randomizer(new Handed('')),
                ),
            ],
            'a value sealed with a randomizer of another type' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->seal(
                    new Crypto\Sealing('app/token/1'),
                    self::SECRET,
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    new stdClass(),
                ),
            ],
            'a body coded in records too short' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)
                    ->sealCoded(new Crypto\Coding(17), self::SECRET),
            ],
            'a coded body under a key it was not' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->openCoded(self::SECRET),
            ],
            'a box key of the wrong length' => [
                static fn(): mixed => new Crypto\BoxPrivateKey(self::SECRET, 'BOX_KEY'),
            ],
            'a box sealed for a key it was not' => [
                static fn(): mixed => new Crypto\BoxPrivateKey(str_pad(self::SECRET, 32, '.'))->open(self::SECRET),
            ],
            'a box public key of the wrong length' => [static fn(): mixed => new Crypto\BoxPublicKey(self::SECRET)],
            'a box sealed for a point of small order' => [
                static fn(): mixed => new Crypto\BoxPublicKey(str_repeat("\0", 32))->seal(self::SECRET),
            ],
            'an agreement key of the wrong length' => [
                static fn(): mixed => new Crypto\AgreementPrivateKey(self::SECRET, 'PUSH_KEY'),
            ],
            'an agreement key that is no base64url' => [
                static fn(): mixed => Crypto\AgreementPrivateKey::fromBase64url(
                    new Secret(self::SECRET . '!', 'PUSH_KEY'),
                ),
            ],
            'a scalar of zero' => [
                static fn(): mixed => new Crypto\AgreementPrivateKey(str_repeat("\0", 32))->public(),
            ],
            'a point that is no point' => [
                static fn(): mixed => new Crypto\AgreementPublicKey(str_pad(self::SECRET, 65, '.')),
            ],
            'a point that is no base64url' => [
                static fn(): mixed => Crypto\AgreementPublicKey::fromBase64url(self::SECRET . '!'),
            ],
            'a push message opened by a key it was not for' => [
                static fn(): mixed => new Crypto\AgreementPrivateKey(str_pad(self::SECRET, 32, '.'))
                    ->openPush(new Crypto\AuthSecret(substr(self::SHOWN, 0, 16)), self::SECRET),
            ],
            'an auth secret of the wrong length' => [static fn(): mixed => new Crypto\AuthSecret(self::SECRET, 'AUTH')],
            'an auth secret that is no base64url' => [
                static fn(): mixed => Crypto\Subscription::fromBase64url(
                    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                    new Secret(self::SECRET . '!', 'AUTH'),
                ),
            ],
            'a push message too long' => [
                static fn(): mixed => new Crypto\Subscription(
                    Crypto\AgreementPublicKey::fromBase64url(
                        'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                    ),
                    new Crypto\AuthSecret(substr(self::SHOWN, 0, 16)),
                )->seal(self::SECRET, 4000),
            ],
            'a private key that is no PEM block' => [
                static fn(): mixed => Crypto\PrivateKey::fromPem(new Secret(self::SECRET, 'SIGNING_KEY')),
            ],
            'a private key that is no PKCS#8' => [
                static fn(): mixed => Crypto\PrivateKey::fromPkcs8(new Secret(self::SECRET, 'SIGNING_KEY')),
            ],
            'a private key that is no PKCS#1' => [
                static fn(): mixed => Crypto\PrivateKey::fromPkcs1(new Secret(self::SECRET)),
            ],
            'a private key that is no SEC1' => [
                static fn(): mixed => Crypto\PrivateKey::fromSec1(new Secret(self::SECRET)),
            ],
            'a seed of the wrong length' => [
                static fn(): mixed => Crypto\PrivateKey::ed25519(new Secret(self::SECRET, 'SEED')),
            ],
            'a scalar of the wrong length' => [
                static fn(): mixed => Crypto\PrivateKey::ec(Crypto\Curve::P256, new Secret(self::SECRET), self::SECRET),
            ],
            'a JWK that is no JSON' => [static fn(): mixed => Crypto\Jwk::read('{"kty": "' . self::SECRET)],
            'a secret JWK of no key type' => [
                static fn(): mixed => Crypto\Jwk::readSecret(new Secret('{"kty":"' . self::SECRET . '"}', 'JWK')),
            ],
            'a set of keys that is no JSON' => [static fn(): mixed => Crypto\JwkSet::read('{"keys": "' . self::SECRET)],
            'a set of keys past its limits' => [
                static fn(): mixed => Crypto\JwkSet::read(
                    '{"keys":[{"kty":"oct","k":"' . self::SECRET . '"}]}',
                    new Crypto\Limits()->bytes(8),
                ),
            ],
            'a compact token that is none' => [static fn(): mixed => Crypto\Compact::read(self::SECRET)],
            'a token whose claims are no object' => [
                static fn(): mixed => Crypto\Compact::read(Crypto\Jws::compact(
                    Crypto\Jws::signingInput('{"alg":"HS256"}', '"' . self::SECRET . '"'),
                    self::SECRET,
                )->expose())->unverifiedClaims(),
            ],
            'a token past its bound' => [static fn(): mixed => Crypto\Compact::read(self::SECRET, 4)],
            'a token whose signature is not its key\'s' => [
                static function (): mixed {
                    Crypto\Compact::read(Crypto\Jws::compact(
                        Crypto\Jws::signingInput('{"alg":"HS256"}', self::SECRET),
                        self::SECRET,
                    )->expose())->verify(
                        Crypto\Algorithm::HmacSha256,
                        Crypto\Jwk::readSecret(new Secret('{"kty":"oct","k":"c2VjcmV0"}')),
                    );

                    return null;
                },
            ],
            'a token signed with a key of the wrong kind' => [
                static fn(): mixed => Crypto\Jws::sign(
                    Crypto\Algorithm::Ed25519,
                    new Crypto\SharedKey(self::SECRET),
                    '{"alg":"EdDSA"}',
                    self::SECRET,
                ),
            ],
            'a key read for an algorithm that is none' => [
                static fn(): mixed => Crypto\Key::read(Crypto\Algorithm::Ed25519, new Secret(self::SECRET, 'KEY')),
            ],
            'a message signed with a key of the wrong kind' => [
                static fn(): mixed => Crypto\Signer::sign(
                    Crypto\Algorithm::Ed25519,
                    new Crypto\SharedKey(self::SECRET),
                    self::SECRET,
                ),
            ],
            'a message signed with a secret that holds no key' => [
                static fn(): mixed => Crypto\Signer::sign(
                    Crypto\Algorithm::EcdsaP256Sha256,
                    new Secret(self::SECRET, 'KEY'),
                    self::SECRET,
                ),
            ],
            'a message signed with a text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Signer::sign(Crypto\Algorithm::HmacSha256, self::SECRET, self::SECRET),
            ],
            'a signature checked with a key of the wrong kind' => [
                static fn(): mixed => Crypto\Verifier::verify(
                    Crypto\Algorithm::Ed25519,
                    new Crypto\SharedKey(self::SECRET),
                    self::SECRET,
                    self::SECRET,
                ),
            ],
            'a signature checked with a text' => [
                static fn(): mixed => Crypto\Verifier::verify(
                    Crypto\Algorithm::HmacSha256,
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    self::SECRET,
                    self::SECRET,
                    self::SECRET,
                ),
            ],
            'a private key armoured from a text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Pem::armourPrivate(self::SECRET),
            ],
            'a certificate signed under an algorithm its key does not take' => [
                static fn(): mixed => Crypto\SelfSigned::of([Crypto\Named::dns('db.internal')])
                    ->signedUnder(Crypto\Algorithm::EcdsaP256Sha256)
                    ->sign(Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'), 'SIGNING_KEY'))),
            ],
            'a token whose certificates are none' => [
                static fn(): mixed => Crypto\Compact::read(Crypto\Jws::compact(
                    Crypto\Jws::signingInput('{"alg":"EdDSA","x5c":["' . self::SECRET . '"]}', self::SECRET),
                    self::SECRET,
                )->expose())->certificates(),
            ],
            'a bundle whose key is not its certificate\'s' => [
                static fn(): mixed => Crypto\Pkcs12::bundled(
                    Crypto\SelfSigned::of([Crypto\Named::dns('localhost')])
                        ->sign(Crypto\PrivateKey::drawn(Crypto\KeyKind::Ed25519)),
                    Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'))),
                    Crypto\Bundling::of(new Secret(self::SECRET)),
                ),
            ],
            'a bundle under a password that is no text' => [
                static fn(): mixed => Crypto\Bundling::of(new Secret(self::SECRET . "\xFF")),
            ],
            'a bundle that is none, read by a password' => [
                static fn(): mixed => Crypto\Pkcs12::unbundled(
                    new Secret(self::SECRET),
                    Crypto\Unbundling::of(new Secret(self::SECRET)),
                ),
            ],
            'a bundle read by a password that is no text' => [
                static fn(): mixed => Crypto\Unbundling::of(new Secret(self::SECRET . "\xFF")),
            ],
            'an authority whose certificate is none' => [
                static fn(): mixed => Crypto\Authority::of(
                    Crypto\SelfSigned::of([Crypto\Named::dns('localhost')])
                        ->sign(Crypto\PrivateKey::drawn(Crypto\KeyKind::Ed25519)),
                    Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'))),
                ),
            ],
            'a password hash that is no form' => [
                static fn(): mixed => Crypto\PasswordHash::read(self::SECRET),
            ],
            'a password bcrypt does not read' => [
                static fn(): mixed => Crypto\PasswordHash::salted(
                    Crypto\Hashing::bcrypt(4)->belowFloor(),
                    new Secret(self::SECRET . "\0"),
                    str_repeat("\x01", Crypto\PasswordHash::SALT_LENGTH),
                ),
            ],
            'a salt no hash is made with' => [
                static fn(): mixed => Crypto\PasswordHash::salted(
                    Crypto\Hashing::bcrypt(4)->belowFloor(),
                    new Secret('a'),
                    self::SECRET,
                ),
            ],
            'a VAPID key of another curve' => [
                static fn(): mixed => Crypto\VapidKey::of(
                    Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'), 'VAPID_KEY')),
                ),
            ],
            'a VAPID key whose scalar is no base64url' => [
                static fn(): mixed => Crypto\VapidKey::fromBase64url(
                    'BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8',
                    new Secret(self::SECRET . '!', 'VAPID_KEY'),
                ),
            ],
            'a VAPID token that is no text' => [
                static fn(): mixed => Crypto\Vapid::authorization(
                    new Secret(self::SECRET . "\xFF"),
                    Crypto\VapidKey::of(Crypto\PrivateKey::drawn(Crypto\KeyKind::EcP256)),
                ),
            ],
            'a key drawn from too few bytes' => [
                static fn(): mixed => Crypto\PrivateKey::drawn(
                    Crypto\KeyKind::Ed25519,
                    new Randomizer(new Handed(self::SHOWN)),
                ),
            ],
            'an expression that is no schedule' => [static fn(): mixed => Schedule\Cron::parse(self::SECRET)],
            'a window that is no window' => [static fn(): mixed => Schedule\Quiet::parse(self::SECRET, 'UTC')],
            'days that are no days' => [static fn(): mixed => Schedule\Days::parse(self::SECRET)],
            'a part that is no part' => [static fn(): mixed => Schedule\Part::parse(self::SECRET)],
            'a weekly window that is none' => [static fn(): mixed => Schedule\Weekly::parse(self::SECRET, 'UTC')],
            'a problem told to wait less than nothing' => [static fn(): mixed => self::problem()->withRetryAfter(-1)],
            'a document that is no event' => [static fn(): mixed => CloudEvents\Event::fromJson(self::SECRET)],
            'a batch that is none' => [static fn(): mixed => CloudEvents\Event::batchFromJson(self::SECRET)],
            'an extension of a control character' => [
                static fn(): mixed => new CloudEvents\Event('1', '/', 't')->withExtension('a', self::SECRET . "\n"),
            ],
            'an event whose data is not JSON' => [
                static fn(): mixed => new CloudEvents\Event('1', '/', 't')->withJson(self::SECRET),
            ],
            'a message whose body is no event' => [
                static fn(): mixed => CloudEvents\Received::read(
                    Http\Headers::received([['content-type', CloudEvents\Message::EVENT_JSON]]),
                    self::SECRET,
                ),
            ],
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
            'a host name that is none' => [static fn(): mixed => Http\HostName::of(self::SECRET . ' ')],
            'a Basic password that is no UTF-8' => [
                static fn(): mixed => Http\Authorization::basicHeader('token', new Secret(self::SECRET . "\xFF")),
            ],
            'received headers that are no pairs' => [
                static fn(): mixed => Http\Headers::received([['Authorization', self::SECRET, self::SECRET]]),
            ],
            'a header whose value is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Http\Headers()->with('Authorization', [self::SECRET]),
            ],
            'a cookie header whose value holds a semicolon' => [
                static fn(): mixed => Http\Cookies::header([['session', self::SECRET . ';']]),
            ],
            'a request body that is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Http\Request(Http\Method::Post, 'https://api.example/')->body([self::SECRET]),
            ],
            'a credential with a control byte' => [
                static fn(): mixed => Http\Credential::of(new Secret(self::SECRET . "\x7f")),
            ],
            'a percent-encoded text that is no UTF-8' => [
                static fn(): mixed => Http\Percent::decodeText(self::SECRET . '%FF'),
            ],
            'a nonce that is too long' => [static fn(): mixed => Http\Nonce::fromRandom(self::SECRET)],
            'a structured field that is not read' => [static fn(): mixed => Http\Structured::item(self::SECRET . '"')],
            'a link that is not closed' => [static fn(): mixed => Http\Link::parse('<' . self::SECRET)],
            'a target not in the origin form' => [static fn(): mixed => Http\Target::read(self::SECRET)],
            'a base with a login' => [
                static fn(): mixed => Http\Base::new('https://token:' . self::SECRET . '@api.example/'),
            ],
            'an authority whose port is none' => [static fn(): mixed => Http\Base::hostAndPort(self::SECRET . ':x')],
            'an idempotency key with a line break' => [
                static fn(): mixed => Http\IdempotencyKey::of(self::SECRET . "\n"),
            ],
            'a form past its bytes' => [
                static fn(): mixed => Http\Form::read('password=' . self::SECRET, new Http\FormLimits(4)),
            ],
            'a form in parts past its bytes' => [
                static fn(): mixed => Http\Multipart::read(
                    "--b\r\nContent-Disposition: form-data; name=\"password\"\r\n\r\n" . self::SECRET . "\r\n--b--",
                    Http\Boundary::read('b') ?? throw new RuntimeException('a boundary'),
                    new Http\MultipartLimits(4),
                ),
            ],
            'a path template that is relative' => [static fn(): mixed => new Http\PathTemplate(self::SECRET)],
            'a template filled with a dot segment' => [
                static fn(): mixed => new Http\PathTemplate('/v1/{id}/{key}')
                    ->fill(['id' => '..', 'key' => self::SECRET]),
            ],
            'a range that is no range' => [static fn(): mixed => Http\ByteRanges::read(self::SECRET)],
            'a cookie whose value holds a semicolon' => [
                static fn(): mixed => new Http\SetCookie('session', new Secret(self::SECRET . ';')),
            ],
            'a host cookie set over plain HTTP' => [
                static function (): void {
                    new Http\Jar(new StoppedClock(new DateTimeImmutable('@0')))->set(
                        'http://api.example/',
                        Http\SetCookie::parse('__Host-session=' . self::SECRET)
                            ?? throw new RuntimeException('a cookie'),
                    );
                },
            ],
            'a request to a host a local API is not' => [
                static function (): void {
                    Http\Listening::here(8080)->admits(Http\Headers::received([['Host', self::SHOWN . '.example']]));
                },
            ],
            'a call refused with a token in its body' => [
                static fn(): mixed => new Http\Response(401, null, '{"token":"' . self::SECRET . '"}')->jsonBody(),
            ],
            'a next page at another origin' => [
                static fn(): mixed => new Http\Response(
                    200,
                    Http\Headers::received([['Link', '<https://elsewhere.example/?t=' . self::SECRET . '>; rel=next']]),
                )->nextPage('https://api.example/?t=' . self::SECRET),
            ],
            'a response whose status is none' => [
                static fn(): mixed => new Http\Response(99, null, self::SECRET),
            ],
            'a request whose header no client sends' => [
                static fn(): mixed => Http\Session::handed(new Http\Jar(), 'X-Session')->run(
                    new Sending(
                        new Http\Request(Http\Method::Get, 'https://api.example/')
                            ->header('Authorization', new Secret(self::SECRET . "\n")),
                    ),
                    static fn(): Http\Response => new Http\Response(200),
                ),
            ],
            'an item whose time is no date' => [
                // @phpstan-ignore argument.type (a time that is none, on purpose, to be refused)
                static fn(): mixed => new Http\Stamped(self::SECRET, new stdClass()),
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
     * Each method that refuses a private key on purpose, or reads bytes that may be one, handed a real
     * key: its `PRIVATE KEY` block, or its PKCS#8 DER.
     *
     * @return array<string, array{Closure(): mixed}>
     */
    public static function handedAKey(): array
    {
        return [
            'a private block unarmoured' => [static fn(): mixed => Crypto\Pem::unarmour(self::pem())],
            'a private key armoured' => [static fn(): mixed => Crypto\Pem::armour('PRIVATE KEY', self::der())],
            'a private block read as a public key' => [static fn(): mixed => Crypto\PublicKey::fromPem(self::pem())],
            'PKCS#8 read as a SubjectPublicKeyInfo' => [static fn(): mixed => Crypto\PublicKey::fromSpki(self::der())],
            'PKCS#8 read as PKCS#1' => [static fn(): mixed => Crypto\PublicKey::fromPkcs1(self::der())],
            'PKCS#8 read as a COSE key' => [static fn(): mixed => Crypto\PublicKey::fromCose(self::der())],
            'PKCS#8 read as the bytes of a key' => [
                static fn(): mixed => Crypto\PublicKey::raw(Crypto\KeyKind::Ed25519, self::der()),
            ],
            'PKCS#8 read as a certificate' => [static fn(): mixed => Crypto\Certificate::read(self::der())],
            // What reads and writes DER refuses nothing it is handed, so each is handed one argument
            // more than it takes, or one it does not take, which it refuses in its own frame.
            'PKCS#8 handed to a reader' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => new Crypto\DerReader(self::der(), 1),
            ],
            'PKCS#8 read whole' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::whole(self::der(), Crypto\Tag::explicit(0), 1),
            ],
            'PKCS#8 read as an integer' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::unsigned(self::der(), 1),
            ],
            'PKCS#8 read as a bit string' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::bits(self::der(), 1),
            ],
            'PKCS#8 written as an integer' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::integer(self::der(), 1),
            ],
            'PKCS#8 written in an element' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Der::write(Crypto\Tag::explicit(0), self::der(), []),
            ],
        ];
    }

    /**
     * No part of a private key handed where none is taken is in the trace of its refusal: neither in
     * its frames' arguments nor in the trace as a string, which here writes each argument whole.
     *
     * @param Closure(): mixed $refused
     */
    #[DataProvider('handedAKey')]
    public function testNoTraceShowsAPrivateKeyItRefuses(Closure $refused): void
    {
        $previous = ini_set('zend.exception_ignore_args', '0');
        $length = ini_set('zend.exception_string_param_max_len', '1000000');
        try {
            $refused();
            self::fail('it was not refused');
        } catch (Throwable $thrown) {
            for ($exception = $thrown; $exception !== null; $exception = $exception->getPrevious()) {
                $trace = $exception->getTraceAsString();
                $arguments = '';
                foreach ($exception->getTrace() as $frame) {
                    if (str_starts_with($frame['class'] ?? '', 'Lunarlight\\')) {
                        $arguments .= print_r($frame['args'] ?? [], true);
                    }
                }
                self::assertNotSame('', $arguments, 'the frame of the refusal keeps its arguments');
                foreach (self::keyParts() as $part) {
                    self::assertStringNotContainsString($part, $exception->getMessage());
                    self::assertStringNotContainsString(self::escaped($part), $trace);
                    self::assertStringNotContainsString($part, $arguments);
                }
            }
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
            ini_set('zend.exception_string_param_max_len', (string) $length);
        }
    }

    /** The key {@see self::pem()} and {@see self::der()} write, drawn once. */
    private static function key(): Crypto\PrivateKey
    {
        return self::$key ??= Crypto\PrivateKey::drawn(Crypto\KeyKind::Ed25519);
    }

    /** The key's `PRIVATE KEY` block. */
    private static function pem(): string
    {
        return self::key()->exposePem();
    }

    /** The key's PKCS#8 DER. */
    private static function der(): string
    {
        return self::key()->exposePkcs8();
    }

    /**
     * What no trace may hold of the key: each line of its block's body, and its seed, the last 32
     * bytes of its PKCS#8.
     *
     * @return list<string>
     */
    private static function keyParts(): array
    {
        $body = array_filter(
            explode("\n", self::pem()),
            static fn(string $line): bool => $line !== '' && !str_starts_with($line, '-----'),
        );

        return [...array_values($body), substr(self::der(), -32)];
    }

    /** `bytes` as a trace writes a string argument: each byte outside printable ASCII escaped. */
    private static function escaped(string $bytes): string
    {
        return (string) preg_replace_callback(
            '/[^\x20-\x5b\x5d-\x7e]/',
            static fn(array $byte): string => match ($byte[0]) {
                "\n" => '\n',
                "\r" => '\r',
                "\t" => '\t',
                "\f" => '\f',
                "\v" => '\v',
                '\\' => '\\\\',
                "\e" => '\e',
                default => \sprintf('\x%02X', \ord($byte[0])),
            },
            $bytes,
        );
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
}
