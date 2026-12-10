<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use InvalidArgumentException;
use Lunarlight\Secret\Internal\Names;
use Lunarlight\Secret\Withholder;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** The cases of the Rust crate's own tests, and the edges between them. */
final class WithholderTest extends TestCase
{
    private const string SECRET = 'hunter2' . 'hunter2';

    /** A key as a service puts one in a path. */
    private const string KEY = '0123456789abcdef0123456789abcdef';

    /** @return iterable<array{string, string}> */
    public static function withheld(): iterable
    {
        $secret = self::SECRET;
        $key = self::KEY;
        yield [
            "upstream https://ana:{$secret}@api.example/v1 refused",
            'upstream https://[REDACTED]@api.example/v1 refused',
        ];
        yield ["INDEXER_APIKEY={$secret}", 'INDEXER_APIKEY= [REDACTED]'];
        yield ["  MAIL_PASS: {$secret}", '  MAIL_PASS: [REDACTED]'];
        yield ["      SERVICE_API_KEY: {$secret}:more", '      SERVICE_API_KEY: [REDACTED]'];
        yield ["WIREGUARD_PRIVATE_KEY={$secret}=more", 'WIREGUARD_PRIVATE_KEY= [REDACTED]'];
        yield ["home-var-key={$secret}", 'home-var-key= [REDACTED]'];
        yield ["service refused: api_key={$secret}", 'service refused: api_key=[REDACTED]'];
        yield ["service refused: api_key: {$secret}", 'service refused: api_key: [REDACTED]'];
        yield ["service refused: api_key:{$secret}", 'service refused: api_key:[REDACTED]'];
        yield ["service said: X-Api-Key: {$secret} was rejected", 'service said: X-Api-Key: [REDACTED] was rejected'];
        yield ["service said: APIKEY: {$secret}", 'service said: APIKEY: [REDACTED]'];
        yield ["service said: apiKey: {$secret}", 'service said: apiKey: [REDACTED]'];
        yield ["set PASSWORD={$secret} in the file", 'set PASSWORD=[REDACTED] in the file'];
        yield ["password: {$secret}", 'password: [REDACTED]'];
        yield ["token={$secret}", 'token= [REDACTED]'];
        yield ["api_key={$secret}", 'api_key= [REDACTED]'];
        yield ["GET https://api.example/v1?t=search&q=foo&apikey={$secret} failed",
            'GET https://api.example/v1?[REDACTED] failed'];
        yield ["Authorization: Bearer {$secret}", 'Authorization: [REDACTED]'];
        yield ["authorization: Basic {$secret}", 'authorization: [REDACTED]'];
        yield ["Proxy-Authorization: Basic {$secret}", 'Proxy-Authorization: [REDACTED]'];
        yield ["Cookie: SID={$secret}; theme=dark", 'Cookie: [REDACTED]'];
        yield ["Set-Cookie: session={$secret}; Path=/", 'Set-Cookie: [REDACTED]'];
        yield ["the request sent Authorization: Bearer {$secret} and was refused",
            'the request sent Authorization: [REDACTED]'];
        yield ["the client answered SID={$secret}", 'the client answered SID=[REDACTED]'];
        yield ["signed in with session={$secret}", 'signed in with session=[REDACTED]'];
        yield ["Tracker error: https://tracker.example/{$key}/announce answered unregistered",
            'Tracker error: https://tracker.example/[REDACTED]/announce answered unregistered'];
        yield ["the  client\tsaid key={$secret}", 'the client said key=[REDACTED]'];
        yield ["said: api_key: [REDACTED]", 'said: api_key: [REDACTED]'];
        yield ["said: api_key:\u{2003}{$secret}", 'said: api_key: [REDACTED]'];
        yield ["said: token: {$secret}", "said: token: {$secret}"];
        yield ["said: https://{$secret}@api.example/ and more", 'said: https://[REDACTED]@api.example/ and more'];
        yield ["said: https://api.example/Auth/Keys/{$secret} and more",
            'said: https://api.example/Auth/Keys/[REDACTED] and more'];
        yield ["said: https://api.example/v1?x and more", "said: https://api.example/v1?x and more"];
        yield ["said: api_key= and more", 'said: api_key= and more'];
        yield ["said: data=x and more", 'said: data=x and more'];
        yield ["said: Authorization and more", 'said: Authorization and more'];
        yield ["said: Token: and more", 'said: Token: and more'];
        yield ["said: url: https://a.example/ ok", 'said: url: https://a.example/ ok'];
        yield ["SECRET:\u{2003}", "SECRET:\u{2003}"];
        yield ["Authorization: x", 'Authorization: [REDACTED]'];
        yield [" Cookie = a b", ' Cookie = [REDACTED]'];
        yield ["Name: {$secret}", 'Name: hunter2hunter2'];
        yield ["Password: {$secret}", 'Password: [REDACTED]'];
        yield ["NAME_PASS: two words", 'NAME_PASS: [REDACTED]'];
        yield ["É_PASS: x", 'É_PASS: [REDACTED]'];
        yield ["ⅷ_PASS: x", 'ⅷ_PASS: [REDACTED]'];
        yield ["Ÿpass: x", 'Ÿpass: [REDACTED]'];
        yield ["Éßpass: two words", 'Éßpass: two words'];
        yield ["ÉPASS: two words", 'ÉPASS: [REDACTED]'];
        yield ["said: ÉPASS: two words", 'said: ÉPASS: [REDACTED] words'];
        yield ["said: Éßpass: two words", 'said: Éßpass: two words'];
        yield ["said:\u{2003}api_key=x", "said: api_key=[REDACTED]"];
        yield ["Pass word: x", 'Pass word: x'];
        yield ["pass/word: x", 'pass/word: [REDACTED]'];
        yield ["pass word: x", 'pass word: x'];
        yield ["pass.word: x", 'pass.word: [REDACTED]'];
        yield ["bad \xFF token={$secret}", "bad \u{FFFD} token=[REDACTED]"];
        yield [
            "said: https://ana:{$secret}@h/v1?q=search and more",
            'said: https://[REDACTED]@h/v1?[REDACTED] and more',
        ];
        yield ["said: api_key={$secret}?x=1 and more", 'said: api_key=[REDACTED] and more'];
        // No rule shows a credential another rule is there to withhold.
        yield ["said: https://ana:{$secret}@api.example/v1?apikey={$secret} and more",
            'said: https://[REDACTED]@api.example/v1?[REDACTED] and more'];
        yield ["said: https://user:{$secret}@api.example/v1?q=1 and more",
            'said: https://[REDACTED]@api.example/v1?[REDACTED] and more'];
        yield ["said: https://ana:{$secret}@auth.example/v1?q=1 and more",
            'said: https://[REDACTED]@auth.example/v1?[REDACTED] and more'];
        yield ["said: https://ana@api.example/v1?apikey={$secret} and more",
            'said: https://[REDACTED]@api.example/v1?[REDACTED] and more'];
        yield ["said: https://user:{$secret}={$secret}@api.example/ and more",
            'said: https://[REDACTED]@api.example/ and more'];
        yield ["said: https://ana%40mail.example%3A{$secret}@api.example/v1?apikey=x and more",
            'said: https://[REDACTED]@api.example/v1?[REDACTED] and more'];
        yield ["said: https://ana%3A{$secret}@api.example/ and more", 'said: https://[REDACTED]@api.example/ and more'];
        yield ["url=https://ana:{$secret}@api.example/v1", 'url=https://[REDACTED]@api.example/v1'];
        yield ["said: url=https://ana:{$secret}@api.example/v1?apikey={$secret} and more",
            'said: url=https://[REDACTED]@api.example/v1?[REDACTED] and more'];
        yield ["said: api_key:https://ana:{$secret}@api.example/x?k=v and more", 'said: api_key:[REDACTED] and more'];
        yield ["PEERS=https://ana:{$secret}@one.example,https://bob:{$secret}@two.example",
            'PEERS=https://[REDACTED]@one.example,https://[REDACTED]@two.example'];
        yield ["said: https://one.example/,https://bob:{$secret}@two.example/ and more",
            'said: https://one.example/,https://[REDACTED]@two.example/ and more'];
        yield [
            "from https://ana:{$secret}@one.example/v1?apikey={$secret} to https://bob:{$secret}@two.example/ failed",
            'from https://[REDACTED]@one.example/v1?[REDACTED] to https://[REDACTED]@two.example/ failed',
        ];
        yield ["said: https://api.example/Auth/Keys/{$secret}?apikey=x and more",
            'said: https://api.example/Auth/Keys/[REDACTED]?[REDACTED] and more'];
        yield ["said: https://tracker.example/{$key}/announce?passkey=x and more",
            'said: https://tracker.example/[REDACTED]/announce?[REDACTED] and more'];
        yield ["said: https://api.example/Auth/Keys/{$secret}=x and more",
            'said: https://api.example/Auth/Keys/[REDACTED] and more'];
        yield ["https://ana:{$secret}@api.example/v1?apikey={$secret}", 'https://[REDACTED]@api.example/v1?[REDACTED]'];
        yield ["said: api_key:{$secret}= and more", 'said: api_key:[REDACTED] and more'];
        yield ["said: token={$secret}:{$secret} and more", 'said: token=[REDACTED] and more'];
        yield ["said: https://api.example/token={$secret}/x and more",
            'said: https://api.example/token=[REDACTED] and more'];
        // A credential behind one the first rule does not reach.
        yield ["said: https://app.example/cb#state=1&access_token={$secret} and more",
            'said: https://app.example/cb#[REDACTED] and more'];
        yield ["said: https://app.example/cb#access_token={$secret} and more",
            'said: https://app.example/cb#[REDACTED] and more'];
        yield ["said: a=1&token={$secret} and more", 'said: a=1&token=[REDACTED] and more'];
        yield ["said: a=1&token={$secret}&b=2&api_key:{$secret} and more",
            'said: a=1&token=[REDACTED]&b=2&api_key:[REDACTED] and more'];
        yield ["said: theme=dark;session={$secret} and more", 'said: theme=dark;session=[REDACTED] and more'];
        yield [
            "said: https://ana:p/{$secret}@api.example/v1 and more",
            'said: https://[REDACTED]@api.example/v1 and more',
        ];
        yield ["said: https://ana:p?{$secret}@api.example/v1?apikey=x and more",
            'said: https://[REDACTED]@api.example/v1?[REDACTED] and more'];
        yield ["said: https://ana:p#{$secret}@api.example/ and more", 'said: https://[REDACTED]@api.example/ and more'];
        yield ["said: https://ana:p/{$secret}@x@api.example/v1 and more",
            'said: https://[REDACTED]@api.example/v1 and more'];
    }

    #[DataProvider('withheld')]
    public function testALineLosesWhatIsACredentialAndKeepsTheRest(string $line, string $shown): void
    {
        $withheld = Withholder::standard()->withheld($line);
        self::assertSame($shown, $withheld);
        self::assertSame($withheld, Withholder::standard()->withheld($withheld), 'a second pass changes nothing');
    }

    /** @return iterable<array{string}> */
    public static function kept(): iterable
    {
        yield ['the service at http://localhost:8989/api did not answer'];
        yield ['https://api.example:8443/ refused the connection'];
        yield ['Authentication failed: the server refused, try again later'];
        yield ['Grabbed Passengers: 2016.1080p.WEB-DL'];
        yield ['the service refused the key: your subscription has expired'];
        yield ['the service is rate-limiting this key (once a minute); try again shortly'];
        yield ['the client recorded: Authentication failed, check the account'];
        yield ['the disk is full: nothing was imported'];
        yield ['    AUTH_SETTINGS:'];
        yield ['services:'];
        yield [''];
        yield ['  # a comment'];
        yield ['the service keeps restarting'];
        yield ['    image: ghcr.io/example/app:4.0'];
        yield ['      PUID: 1000'];
        yield ['DATA_ROOT=/srv/media'];
        yield ['service said: is it reachable? nothing answered'];
        yield ['Unauthorized: the request was refused'];
        yield ['Token: the session had already expired'];
        yield ['Password: the account is locked until tomorrow'];
        yield ['service refused: api_key=[REDACTED]'];
        yield ['INDEXER_APIKEY=[REDACTED]'];
        yield ['INDEXER_APIKEY= [REDACTED]'];
        yield ['INDEXER_APIKEY=[RED'];
        yield ['https://api.example/v1?[REDACTED]'];
        yield ['http://127.0.0.1:8096/Auth/Keys/[REDACTED]'];
        yield ['a  b: c'];
        // Shapes that only resemble a fragment of parameters, pairs, or a password cut short.
        yield ['said: https://app.example/docs#top and more'];
        yield ['said: https://app.example/#/settings/profile and more'];
        yield ['said: issue #3=closed and more'];
        yield ['said: a=1&b=2;c=3 and more'];
        yield ['said: salt&pepper; nothing else'];
        yield ['said: https://social.example/@ana and more'];
        yield ['said: http://localhost:3000/@vite/client and more'];
        yield ['said: http://[::1]:5173/@vite/client and more'];
        yield ['said: https://h:x/a and b@c'];
        yield ['said: https://h:x/a,https://two.example/ and more'];
        // A password of digits before its slash reads as a port, as `localhost:3000` must.
        yield ['said: https://ana:12/34@api.example/ and more'];
    }

    #[DataProvider('kept')]
    public function testALineWithNothingToWithholdComesBackAsItWas(string $line): void
    {
        self::assertSame($line, Withholder::standard()->withheld($line));
    }

    /** A URL's password is known by the `@` after it, which a cut before it takes away. */
    public function testAnExcerptIsWithheldBeforeItIsCut(): void
    {
        $standard = Withholder::standard();
        $said = 'refused https://ana:' . str_repeat('x', 40) . '@host.example';
        $withheld = 'refused https://[REDACTED]@host.example';
        for ($most = 0; $most <= \strlen($said); ++$most) {
            self::assertSame(substr($withheld, 0, $most), $standard->excerpt($said, $most), (string) $most);
        }
        self::assertSame("é€\u{1F600}", $standard->excerpt("é€\u{1F600}b", 3));
        self::assertSame('abc', $standard->excerpt('abc', PHP_INT_MAX));
        self::assertSame('token: [REDACTED]', $standard->excerpt('token: a b', 8), 'the cut is withheld again');
        self::assertSame("a\u{FFFD}", $standard->excerpt("a\xFFb", 2), 'what is no UTF-8 is a replacement character');
        try {
            $standard->excerpt('abc', -1);
            self::fail('a negative count');
        } catch (InvalidArgumentException $error) {
            self::assertSame('a limit is a count, not -1', $error->getMessage());
        }
        self::assertSame(
            'refused https://(set, not shown)@host.example',
            Withholder::marking('(set, not shown)')?->excerpt($said, 100),
        );
    }

    public function testEveryLineOfATextIsReadOnItsOwn(): void
    {
        $withholder = Withholder::standard();
        $secret = self::SECRET;
        self::assertSame(
            "the key: it expired\nINDEXER_APIKEY= [REDACTED]",
            $withholder->withheldText("the key: it expired\r\nINDEXER_APIKEY={$secret}\n"),
        );
        self::assertSame("a: b c\ntoken= [REDACTED]", $withholder->withheldText("a: b c\ntoken={$secret}"));
        self::assertSame("a\r", $withholder->withheldText("a\r"), 'a carriage return that ends no line is kept');
        self::assertSame("\na", $withholder->withheldText("\r\na"));
        self::assertSame('', $withholder->withheldText(''));
        self::assertSame('', $withholder->withheldText("\n"));
        self::assertSame("\n", $withholder->withheldText("\n\n"));
    }

    public function testANameAListDoesNotVouchForLosesItsValue(): void
    {
        $vouched = static fn(string $name): bool => $name === 'DATA_ROOT';
        $withholder = Withholder::standard();
        self::assertSame('OPENVPN_USER= [REDACTED]', $withholder->withheldBy('OPENVPN_USER=p1234567', $vouched));
        self::assertSame('PUID= [REDACTED]', $withholder->withheldBy('PUID=1000', $vouched));
        self::assertSame('DATA_ROOT=/srv/media', $withholder->withheldBy('DATA_ROOT=/srv/media', $vouched));
        self::assertSame(
            ' DATA_ROOT = /srv/media',
            $withholder->withheldBy(' DATA_ROOT = /srv/media', $vouched),
            'the name is asked about trimmed',
        );
        self::assertSame(
            'DATA_ROOT=https://[REDACTED]@a.example/',
            $withholder->withheldBy('DATA_ROOT=https://u:p@a.example/', $vouched),
        );
    }

    public function testAnAddressKeepsItsAddressAndLosesItsQuery(): void
    {
        $withholder = Withholder::standard();
        self::assertSame('https://api.example/v1', $withholder->withoutQuery('https://api.example/v1'));
        $query = $withholder->withoutQuery('https://api.example/v1?r=x?y');
        self::assertSame('https://api.example/v1?[REDACTED]', $query);
        self::assertSame("a?\u{FFFD}", Withholder::marking("\u{FFFD}")?->withoutQuery("a?\xFF"));
        self::assertSame("\u{FFFD}?[REDACTED]", $withholder->withoutQuery("\xFF?a"));
    }

    /** @return iterable<array{string, string}> */
    public static function addresses(): iterable
    {
        $secret = self::SECRET;
        $key = self::KEY;
        yield ["https://operator:{$secret}@api.example/v1", 'https://[REDACTED]@api.example/v1'];
        yield ["https://{$secret}@api.example/v1", 'https://[REDACTED]@api.example/v1'];
        yield ["https://{$secret}@api.example/", 'https://[REDACTED]@api.example/'];
        yield ["http://127.0.0.1:8096/Auth/Keys/{$key}", 'http://127.0.0.1:8096/Auth/Keys/[REDACTED]'];
        yield ["https://tracker.example/{$key}/announce", 'https://tracker.example/[REDACTED]/announce'];
        yield ['http://127.0.0.1:8096/Auth/Keys/short', 'http://127.0.0.1:8096/Auth/Keys/[REDACTED]'];
        yield ['http://h/Keys/Keys/x', 'http://h/Keys/Keys/[REDACTED]'];
        yield ['http://h/token/', 'http://h/token/'];
        yield ['http://h/token//x', 'http://h/token//x'];
        yield ['http://h/token/[REDACTED]x', 'http://h/token/[REDACTED]'];
        yield ['http://h/token/[RED', 'http://h/token/[RED'];
        yield ["https://a:{$secret}@h/Auth/Keys/{$secret}?apikey={$secret}#top",
            'https://[REDACTED]@h/Auth/Keys/[REDACTED]?[REDACTED]'];
        yield ['http://h/Keys/a#x/b', 'http://h/Keys/[REDACTED]#x/b'];
        yield ['http://h/abcdefghij0123456789', 'http://h/[REDACTED]'];
        yield ['http://h/abcdefghij012345678', 'http://h/abcdefghij012345678'];
        yield ['http://h/abcdefghijklmnopqrst', 'http://h/abcdefghijklmnopqrst'];
        yield ['http://h/01234567890123456789', 'http://h/01234567890123456789'];
        yield ['http://h/abcdefghij-0123456789', 'http://h/abcdefghij-0123456789'];
        yield ['http://h/abcdefghij0123456789é', 'http://h/abcdefghij0123456789é'];
        yield ["https://ana:{$secret}@one.example,https://bob:{$secret}@two.example/x",
            'https://[REDACTED]@one.example,https://[REDACTED]@two.example/x'];
        yield ["https://proxy.example/via/https://bob:{$secret}@two.example/x",
            'https://proxy.example/via/https://[REDACTED]@two.example/x'];
        yield ["https://app.example/cb#state=1&access_token={$secret}", 'https://app.example/cb#[REDACTED]'];
    }

    #[DataProvider('addresses')]
    public function testAnAddressLosesEveryPlaceItCanCarryACredentialIn(string $address, string $shown): void
    {
        self::assertSame($shown, Withholder::standard()->withoutCredentials($address));
    }

    /** @return iterable<array{string}> */
    public static function plainAddresses(): iterable
    {
        foreach ([
            'http://localhost:8989/api/v3/series/12345', 'https://api.example/api/v3/system/status',
            'http://127.0.0.1:8096/Users/AuthenticateByName', 'http://127.0.0.1:8080/api/v2/auth/login',
            'http://127.0.0.1:8096/Users/Me', 'https://api.example/v1', 'https://api.example/v1/v3:search/user@host',
            '/srv/media/tv', 'Europe/Amsterdam', '127.0.0.1:8989', '', 'https://h',
            'http://h/-abcdefghij0123456789', "http://h/abcdefghij0123456789\n",
            'https://one.example/,https://two.example/x', 'https://app.example/docs#top',
        ] as $address) {
            yield $address === '' ? 'nothing' : $address => [$address];
        }
    }

    #[DataProvider('plainAddresses')]
    public function testAnAddressThatCarriesNoCredentialIsShownAsItWasWritten(string $address): void
    {
        self::assertSame($address, Withholder::standard()->withoutCredentials($address));
    }

    public function testALoginIsFoundInTheAuthorityAndNowhereElse(): void
    {
        self::assertSame(['https', 'ana:pw', '@api.example/v1'], Withholder::login('https://ana:pw@api.example/v1'));
        self::assertSame(['https', 'a@b', '@api.example'], Withholder::login('https://a@b@api.example'));
        self::assertSame(['https', 'tok', '@api.example?x=1'], Withholder::login('https://tok@api.example?x=1'));
        self::assertSame(['https', 'tok', '@api.example#top'], Withholder::login('https://tok@api.example#top'));
        self::assertSame(['https', '', '@h'], Withholder::login('https://@h'));
        self::assertSame(
            ['https', 'ana:p/ss', '@api.example/v1'],
            Withholder::login('https://ana:p/ss@api.example/v1'),
        );
        self::assertSame(
            ['https', 'ana:p/s@s', '@api.example/v1'],
            Withholder::login('https://ana:p/s@s@api.example/v1'),
        );
        self::assertSame(
            ['https', 'ana:p/ss', "@h\u{2003}more@x"],
            Withholder::login("https://ana:p/ss@h\u{2003}more@x"),
        );
        foreach (['https://ana:p/x more@h', "https://ana:p/x\u{2003}@h", 'https://ana:p/x,https://bob@h',
            'http://localhost:3000/@vite', 'http://[::1]:5173/@vite', 'https://ana:/x@h', 'https://ana:p/x'] as $none) {
            self::assertNull(Withholder::login($none), $none);
        }
        foreach (['https://api.example/user@host', 'https://api.example?mail=user@host',
            'https://api.example#user@host', 'https://api.example', 'user@host', ''] as $none) {
            self::assertNull(Withholder::login($none), $none);
        }
    }

    /** A name and a word are read to the end of the text, a line break at the end among it. */
    public function testANameOrAWordIsNothingButItsCharacters(): void
    {
        self::assertTrue(Names::readsAsName('api_key'));
        self::assertFalse(Names::readsAsName("api_key\n"));
        self::assertFalse(Names::namesAField('pass'));
        self::assertTrue(Names::namesAField("pass\n"));
    }

    /** Starts of token after token, finished or not, are read in time linear in the text. */
    public function testStartsOfTokenAfterTokenAreReadInTimeLinearInTheText(): void
    {
        $run = str_repeat('eyJ', 200_000);
        self::assertSame($run, Withholder::standard()->withheld($run));
        $unfinished = str_repeat('eyJhbGciOiIifQ..a.%0A', 50_000);
        self::assertSame($unfinished, Withholder::standard()->withheld($unfinished));
        $finished = str_repeat('eyJhbGciOiIifQ.eyJ.%0A', 50_000);
        self::assertSame(str_repeat('[REDACTED]%0A', 50_000), Withholder::standard()->withheld($finished));
    }

    /**
     * A long word is read as a short one is: written like a word, it is the front of a sentence and
     * not a field's name, so a sentence after it is kept.
     */
    public function testALongWordReadsAsAWordAsAShortOneDoes(): void
    {
        $word = 'Token' . str_repeat("\u{E9}a", 20_000);
        self::assertFalse(Names::namesAField($word));
        self::assertTrue(Names::namesAField("{$word}A"));
        $line = "{$word}: the request was refused by the indexer";
        self::assertSame($line, Withholder::standard()->withheld($line));
    }

    public function testAMarkerWordIsReadOutOfANameAndNotOutOfASentence(): void
    {
        foreach (['INDEXER_APIKEY', 'USENET_PASS', 'some_token', 'VPN_AUTH', 'SID', 'qbt_sid', 'SESSION_TOKEN',
            'OPENVPN_USER', 'a-sid-b', 'sid', 'x.SID', 'éSID', 'cookie', 'bearer', 'secret', 'private',
            'credential'] as $name) {
            self::assertTrue(Withholder::isSecret($name), "{$name} holds a credential");
        }
        foreach (['DATA_ROOT', 'TZ', 'EXAMPLE_USENET', 'INSIDE', 'RESIDENT', 'SIDE', 'ASID', ''] as $name) {
            self::assertFalse(Withholder::isSecret($name), "{$name} does not");
        }
    }

    public function testANameIsComparedInLowerCaseWithoutWhatPartsItsWords(): void
    {
        self::assertSame("tokenofa\tb", Withholder::plainName("To_KEN-of a\tB"));
        self::assertSame('', Withholder::plainName('_- '));
        self::assertTrue(Withholder::isSecret('TO_KEN') && Withholder::isSecret('api key'));
    }

    public function testAProjectsOwnMarkerStandsWhereverTheDefaultWould(): void
    {
        $worded = Withholder::marking('(set, not shown)');
        self::assertNotNull($worded);
        self::assertSame('(set, not shown)', $worded->marker);
        self::assertSame('[REDACTED]', Withholder::standard()->marker);
        $secret = self::SECRET;
        self::assertSame('INDEXER_APIKEY= (set, not shown)', $worded->withheld("INDEXER_APIKEY={$secret}"));
        self::assertSame(
            'service refused: api_key: (set, not shown) twice',
            $worded->withheld("service refused: api_key: {$secret} twice"),
        );
        self::assertSame('Authorization: (set, not shown)', $worded->withheld("Authorization: Bearer {$secret}"));
        self::assertSame(
            'https://(set, not shown)@h/Auth/Keys/(set, not shown)?(set, not shown)',
            $worded->withoutCredentials("https://a:{$secret}@h/Auth/Keys/{$secret}?apikey={$secret}#top"),
        );
        foreach ([
            'service refused: api_key=(set, not shown)', 'service refused: api_key: (set, not shown)',
            'INDEXER_APIKEY=(set, not shown)', 'INDEXER_APIKEY= (set, not shown)',
            'https://api.example/v1?(set, not shown)', 'Authorization: (set, not shown)',
        ] as $line) {
            self::assertSame($line, $worded->withheld($line), 'the marker was read as a value');
        }
    }

    public function testAMarkerThatShowsNothingIsRefused(): void
    {
        self::assertNull(Withholder::marking(''));
        self::assertNull(Withholder::marking(" \t\u{2003}"));
        self::assertSame('x', Withholder::marking('x')?->marker);
        self::assertSame(' x ', Withholder::marking(' x ')?->marker);
    }
}
