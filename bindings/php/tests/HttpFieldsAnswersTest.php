<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Http\Authorization;
use Lunarlight\Http\Base;
use Lunarlight\Http\ContentCoding;
use Lunarlight\Http\Cookies;
use Lunarlight\Http\Credential;
use Lunarlight\Http\FillError;
use Lunarlight\Http\FillFault;
use Lunarlight\Http\Form;
use Lunarlight\Http\FormLimits;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HostName;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Link;
use Lunarlight\Http\MediaType;
use Lunarlight\Http\PathTemplate;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Reference;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use Lunarlight\Http\StructuredFault;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Http\WrittenLink;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use TypeError;
use ValueError;

/**
 * What the extension's readers of fields and URLs answer, held to the value: the credentials of an
 * `Authorization`, a credential under a scheme, a base and where it leads, a host name as written,
 * cookies handed over as secrets, headers received as bytes and only as pairs of texts, links and
 * their parameters, a media type's parameter, a form's repeated field and its limits, a reference
 * split, a segment escaped, a structured decimal and a template that is not filled, for each reason
 * a parameter is named. Each holds a value no default holds, so that a method that answered
 * anything else would be told apart.
 */
final class HttpFieldsAnswersTest extends TestCase
{
    public function testAnAnswersCodingIsChosenAndSaidBesideIt(): void
    {
        $offered = ['gzip', 'identity'];
        self::assertSame('gzip', ContentCoding::choose($offered, 'br, gzip;q=0.5'));
        self::assertSame('identity', ContentCoding::choose($offered));
        self::assertNull(ContentCoding::choose($offered, '*;q=0'));
        self::assertSame('Origin, Accept-Encoding', ContentCoding::vary('Accept-Encoding', 'Origin'));
        self::assertSame('Accept-Encoding', ContentCoding::vary('Accept-Encoding'));
        self::assertSame('W/"v1"', ContentCoding::weakened('"v1"'));
        self::assertNull(ContentCoding::weakened('v1'));
    }

    public function testAnAuthorizationSaysItsSchemeAndEachParameterInAnyCase(): void
    {
        $digest = Authorization::parse('Digest Username="ada", realm="vault-7"');
        self::assertNotNull($digest);
        self::assertSame(['scheme' => 'Digest', 'parameters' => ['username', 'realm']], $digest->__debugInfo());

        self::assertSame(
            [true, true, false],
            [$digest->is('digest'), $digest->is('DIGEST'), $digest->is('Bearer')],
        );
        self::assertSame('vault-7', $digest->parameter('REALM')?->expose());
        self::assertSame('ada', $digest->parameter('username')?->expose());
        self::assertNull($digest->parameter('nonce'));
        self::assertNull($digest->token68());
    }

    public function testACredentialIsWrittenUnderATokenSchemeAndHandsItsSecretBack(): void
    {
        $credential = Credential::of(new Secret('k-5521', 'API_KEY'));

        self::assertSame('Token k-5521', $credential->under('Token')->expose());
        self::assertSame('k-5521', $credential->secret()->expose());
        self::assertSame(['credential' => '[REDACTED:API_KEY]'], $credential->__debugInfo());

        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a scheme is a token of RFC 9110');
        $credential->under('Two words');
    }

    public function testABaseSaysWhetherItIsPlainAndWhetherItIsAnOriginAlone(): void
    {
        $plain = Base::new('http://intranet.example/', Plain::Allowed);
        $deep = Base::new('https://api.example/v3/', Plain::Allowed);

        self::assertSame([true, true], [$plain->isPlain(), $plain->isOrigin()]);
        self::assertSame([false, false], [$deep->isPlain(), $deep->isOrigin()]);
        self::assertSame(['http://intranet.example/', 'https://api.example/v3/'], [$plain->url(), $deep->url()]);
    }

    public function testADumpOfABaseShowsItsUrlWithoutItsCredentials(): void
    {
        $root = Base::new('https://api.example/v3/');
        $endpoint = Base::endpoint('https://api.example/v3/?token=hunter2');

        self::assertSame(['url' => 'https://api.example/v3/'], $root->__debugInfo());
        self::assertSame(['url' => 'https://api.example/v3/?[REDACTED]'], $endpoint->__debugInfo());
    }

    public function testAHostNameKeepsItsNameAsWrittenAndSaysWhatItIsUnder(): void
    {
        $customary = HostName::of('Printer.LAN.');
        $special = HostName::of('db.Internal');

        self::assertSame(
            ['Printer.LAN.', 'printer.lan', true, ['Printer', 'LAN'], null, 'lan'],
            [
                $customary->name,
                $customary->folded,
                $customary->rooted,
                $customary->labels,
                $customary->specialUse,
                $customary->customary,
            ],
        );
        self::assertSame(
            ['db.Internal', 'internal', null],
            [$special->name, $special->specialUse, $special->customary],
        );
    }

    public function testALinkAServiceLedToShowsItsOriginAndHoldsTheRestAsASecret(): void
    {
        $led = Base::led('https://files.example/d/9?sig=x7Q', 'DOWNLOAD');
        $named = Base::led('https://files.example/d/9?sig=x7Q');

        self::assertSame('https://files.example/d/9?sig=x7Q', $led->expose());
        self::assertSame('https://files.example[REDACTED:DOWNLOAD]', $led->redacted());
        self::assertSame('https://files.example[REDACTED:' . Base::LED . ']', $named->redacted());
        self::assertSame('[REDACTED:NOTHING]', Base::led('no origin', 'NOTHING')->redacted());
    }

    public function testACookieHeaderCarriesAValueHandedOverAsASecret(): void
    {
        $header = Cookies::header([['session', new Secret('s-8812', 'SESSION')], ['theme', 'dark']]);

        self::assertSame('session=s-8812; theme=dark', $header->expose());
        self::assertStringNotContainsString('s-8812', $header->redacted());
    }

    public function testHeadersReceivedAsBytesReadEachByteAsTheCharacterOfItsNumber(): void
    {
        $headers = Headers::receivedBytes([['X-Name', "Jos\xE9"], ['Content-Type', 'text/plain']]);

        self::assertSame("Jos\u{E9}", $headers->get('x-name')?->expose());
        self::assertSame('text/plain', $headers->get('Content-Type')?->redacted());
        self::assertSame(
            ['headers' => [['X-Name', '[REDACTED]'], ['Content-Type', 'text/plain']]],
            $headers->__debugInfo(),
        );
    }

    /** @return iterable<string, array{array<mixed>, string}> */
    public static function unpaired(): iterable
    {
        yield 'a name that is no text' => [[[42, 'v']], 'a text of UTF-8 was expected'];
        yield 'a pair of one' => [[['X-Name']], 'each is a pair of a name and a value'];
        yield 'a line' => [['X-Name: v'], 'each is a pair of a name and a value'];
    }

    /** @param array<mixed> $given */
    #[DataProvider('unpaired')]
    public function testHeadersAreReceivedAsPairsOfTexts(array $given, string $message): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage($message);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Headers::received($given);
    }

    public function testALinkAndALinkAsWrittenSayTheirRelationsAndParameters(): void
    {
        $field = '</p/2>; rel="next last"; title="Page 2", <bad target>; rel=prev';
        $strict = Link::parseLenient($field);
        $written = Link::parseAsWritten('</p/3>; rel=next; hreflang=nl');

        self::assertCount(1, $strict);
        self::assertSame(
            [true, true, false],
            [$strict[0]->is('next'), $strict[0]->is('LAST'), $strict[0]->is('prev')],
        );
        self::assertSame('Page 2', $strict[0]->parameter('Title')?->expose());
        self::assertNull($strict[0]->parameter('type'));
        self::assertSame(
            ['relations' => ['next', 'last'], 'parameters' => ['rel', 'title']],
            $strict[0]->__debugInfo(),
        );

        self::assertInstanceOf(WrittenLink::class, $written[0]);
        self::assertSame([true, false], [$written[0]->is('NEXT'), $written[0]->is('last')]);
        self::assertSame('nl', $written[0]->parameter('hreflang')?->expose());
        self::assertNull($written[0]->parameter('title'));
    }

    public function testAMediaTypeNamesTheValueOfAParameterInAnyCase(): void
    {
        $type = MediaType::parse('text/html; Charset=ISO-8859-1');
        self::assertNotNull($type);

        self::assertSame('ISO-8859-1', $type->parameter('charset'));
        self::assertSame('ISO-8859-1', $type->parameter('CHARSET'));
        self::assertNull($type->parameter('boundary'));
    }

    public function testAFormHandsOverEveryValueOfARepeatedField(): void
    {
        $form = Form::read('tag=red&size=9&tag=blue');

        self::assertSame(
            ['red', 'blue'],
            array_map(static fn(Secret $value): string => $value->expose(), $form->all('tag')),
        );
        self::assertSame([], $form->all('colour'));
        self::assertSame(['names' => ['tag', 'size', 'tag']], $form->__debugInfo());
    }

    public function testAReferenceIsSplitIntoItsFiveParts(): void
    {
        self::assertSame(
            [
                'scheme' => 'https',
                'authority' => 'ada@host.example:8443',
                'path' => '/a/b',
                'query' => 'q=1',
                'fragment' => 'top',
            ],
            Reference::split('https://ada@host.example:8443/a/b?q=1#top'),
        );
        self::assertSame(
            ['scheme' => null, 'authority' => null, 'path' => 'rel/x', 'query' => null, 'fragment' => null],
            Reference::split('rel/x'),
        );
    }

    public function testASegmentEscapesEachByteButLettersDigitsAndFourMarks(): void
    {
        self::assertSame('a%2Fb%20c-._~%3F%C3%A9', PathTemplate::encodeSegment('a/b c-._~?é'));
    }

    public function testADecimalIsReadAsAFloatAndAsThousandthsAndNothingElseHasThousandths(): void
    {
        $decimal = Structured::item('-12.375')->bare;
        $integer = Structured::item('42')->bare;

        self::assertSame([-12.375, -12_375], [$decimal->value(), $decimal->thousandths()]);
        self::assertSame([42, null], [$integer->value(), $integer->thousandths()]);
        self::assertNull(Structured::item('?1')->bare->thousandths());
        self::assertSame(
            [['kind' => 'decimal'], ['kind' => 'integer']],
            [$decimal->__debugInfo(), $integer->__debugInfo()],
        );
    }

    public function testAStructuredFieldNotReadSaysTheByteWhereReadingStopped(): void
    {
        try {
            Structured::item('12 x');
            self::fail('a field with more after its item is read');
        } catch (StructuredError $refused) {
            self::assertSame(
                [2, StructuredFault::Malformed, StructuredFault::Malformed, 'malformed'],
                [$refused->at, $refused->reason, $refused->reason(), $refused->kind()],
            );
        }
    }

    public function testARefusalAndAnErrorExplainThemselvesAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0071', 502, 'No answer', 'Try again later.', 'https://acme.example/errors');
        try {
            Structured::item('12 x');
            self::fail('a field with more after its item is read');
        } catch (StructuredError $refused) {
            $structured = self::explained($refused, $code);
        }
        $error = HttpError::of(UnansweredKind::Broken, 'https://api.example/v2/sync', 'reset by peer', 4);
        $unanswered = self::explained($error, $code);

        self::assertSame(
            [
                'ACME_E0071',
                'A structured field could not be read.',
                'Nothing of the field is used, as if it were not there.',
                'Report it to whoever sent it: the field is not written as RFC 9651 says.',
                'the field is not written as RFC 9651 writes one, at byte 2',
            ],
            $structured,
        );
        self::assertSame(
            [
                'ACME_E0071',
                'https://api.example/v2/sync broke off before it answered.',
                'The request may have been acted on before the answer was lost.',
                'Check whether it was acted on, then try again if it was not.',
                'reset by peer; still failing after 4 attempts',
            ],
            $unanswered,
        );
    }

    public function testATemplateNamesTheParameterThatTakesTheRestOfAPath(): void
    {
        self::assertSame('path', new PathTemplate('/files/{owner}/{+path}')->rest);
        self::assertNull(new PathTemplate('/files/{owner}/{path}')->rest);
    }

    public function testATemplateNotFilledNamesTheParameterOrNoneForItsBase(): void
    {
        $template = new PathTemplate('/notes/{id}');

        $missing = self::unfilled(static fn(): string => $template->fill([]));
        $unknown = self::unfilled(static fn(): string => $template->fill(['id' => '7', 'shelf' => '2']));
        $empty = self::unfilled(static fn(): string => $template->fill(['id' => '']));
        $base = self::unfilled(static fn(): string => $template->under('https://api.example/v1?x=1', ['id' => '7']));

        self::assertSame([FillFault::Missing, 'id'], [$missing->reason, $missing->parameter]);
        self::assertSame([FillFault::Unknown, 'shelf'], [$unknown->reason, $unknown->parameter]);
        self::assertSame([FillFault::Empty, 'id'], [$empty->reason, $empty->parameter]);
        self::assertSame([FillFault::Base, null], [$base->reason, $base->parameter]);
        self::assertSame('/notes/{id}', $template->template);
    }

    public function testAFormsLimitsAreThoseGivenOrTheReadersOwn(): void
    {
        $given = new FormLimits(7, 3);
        $own = new FormLimits();

        self::assertSame([7, 3], [$given->mostBytes, $given->mostFields]);
        self::assertSame([1_048_576, 1000], [$own->mostBytes, $own->mostFields]);
    }

    /**
     * `error`, explained as the problem `code`, through the interface alone: its code, what
     * happened, what it means, what to do and its detail.
     *
     * @return list<?string>
     */
    private static function explained(Explain $error, Code $code): array
    {
        $problem = $error->explain($code);

        return [$problem->code->code, $problem->what, $problem->means, $problem->todo, $problem->detail()];
    }

    /** @param Closure(): string $fill */
    private static function unfilled(Closure $fill): FillError
    {
        try {
            $fill();
        } catch (FillError $refused) {
            return $refused;
        }
        self::fail('the template is filled');
    }
}
