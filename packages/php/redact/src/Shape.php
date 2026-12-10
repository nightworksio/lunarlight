<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Lists;
use Lunarlight\Native\Redact\Shape as NativeShape;
use Lunarlight\Redact\Internal\KeyLines;
use Lunarlight\Redact\Internal\Pattern;
use Lunarlight\Redact\Internal\Syntax;
use Lunarlight\Secret\Withholder;
use SensitiveParameter;

/**
 * Text that only a credential is written as, as a pattern.
 *
 * The pattern is written without delimiters and flags. It is read within one line and
 * never across a line break or a marker, over bytes, with classes that are ASCII. (A
 * private key, which ships, is the one that goes on.) Its first group is what is
 * removed, so that what is around it stays readable; without a group, all of the match
 * is.
 *
 * A pattern keeps to what the Rust, PCRE and JavaScript engines read alike, and is refused,
 * as {@see InvalidRule} of kind `pattern`, where it does not:
 *
 * - characters, which are matched as their UTF-8 bytes;
 * - `.` for any byte but a line break, and `^` and `$` for the start and the end of the
 *   text, with no count after them;
 * - the escapes `\d`, `\w` and `\s` in their ASCII sense, `\t`, `\n`, `\v`, `\f`, `\r`,
 *   `\xHH`, and a backslash before an ASCII sign to mean the sign;
 * - classes `[…]` and `[^…]` of ASCII characters, ranges and those escapes, with no `[`
 *   within and no `&&`, `--` or `~~`;
 * - groups `(…)` and `(?:…)`, and `|` between alternatives;
 * - `*`, `+`, `?`, `{n}`, `{n,}` and `{n,m}`, each also with `?` after it.
 *
 * Refused are flags such as `(?i)`, look-around, back-references, named groups, `\b`, `\D`,
 * `\W`, `\S`, `\x{…}` and other escapes, a count of a count such as `a**`, `{,n}`, POSIX
 * classes, characters past ASCII within a class, groups more than 100 deep, a pattern that
 * makes more than 1 800 steps when its counts are written out, such as `(?:a{900}){3}`,
 * and one that is not UTF-8. A step is a byte or a class, an anchor, an alternative, and
 * what a count or a group that captures adds.
 *
 * A pattern that backtracks can need more steps than PCRE takes. A line it gives up on
 * is removed whole, because nobody knows what is in it.
 *
 * Where ext-lunarlight of this version is loaded, the extension reads the pattern, and the
 * code here compiles none until a redactor of this code asks for it.
 */
final readonly class Shape
{
    /** What a random value has and a word does not: a digit beside a letter, or
     * capitals inside it more than once. Once is how a product is spelled.
     *
     * @internal
     */
    public const string RANDOM = '[0-9][A-Za-z]|[A-Za-z][0-9]|[a-z][A-Z].*[a-z][A-Z]';

    /**
     * The shapes that ship: a name, a pattern, for some a proof, and for some a checksum.
     *
     * Each is anchored on a prefix that only a credential carries, so an ordinary line
     * is never touched. Where the prefix is also written in prose or in a program's own
     * names (`Basic`, `sk_test_` at the end of `task_test_`), the proof is what tells a
     * random value from a word. An IBAN and a BSN have no prefix: what is found is a code
     * or a number of the right length, and the checksum is what tells one from an order
     * number.
     *
     * Where a vendor documents a checksum in its tokens, as npm and Cloudflare do, it is
     * not checked: the prefix and the length are specific enough, and a sum whose alphabet
     * is not published could only let a real token through.
     *
     * They are the Rust crate's, and a test holds them to it. They read in linear time in
     * PCRE too, which goes back to try another way where Rust does not.
     *
     * @internal
     */
    public const array STANDARD = [
        // The one shape that goes on past its line. `KeyLines` reads it, and this is
        // where it begins.
        [KeyLines::NAME, KeyLines::PATTERN, null, null],
        // The header, as a line and as a pair in JSON or a dumped map. What follows the
        // scheme goes whatever it looks like.
        [
            'authorization',
            '[Aa][Uu][Tt][Hh][Oo][Rr][Ii][Zz][Aa][Tt][Ii][Oo][Nn][\]\\\\"\' \t]*[:=][>\[\\\\"\' \t]*'
                . '(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([^\x00-\x20"\'\\\\]+)',
            null,
            null,
        ],
        // Without the header's name, `Basic` and `bearer` are English words and what
        // follows is usually another one.
        [
            'scheme',
            '(?:[Bb][Ee][Aa][Rr][Ee][Rr]|[Bb][Aa][Ss][Ii][Cc])[ \t]+([A-Za-z0-9._~+/=|-]{8,})',
            self::RANDOM,
            null,
        ],
        // A connection string carries its password in front of the host, which no key
        // reaches. Up to the last `@` of the authority, because that is the one every
        // client splits on.
        ['login', '://([^\x00-\x20/?#:@"<>]*:[^\x00-\x20/?#"<>]+)@', null, null],
        // What an OAuth client is given for a token, and what signs a link. Both are
        // ordinary words outside a query or a form, so one of its signs is asked for.
        ['query', '[?&](?:[Cc]ode|[Ss]ig(?:nature)?)=([A-Za-z0-9._~%+/=*-]{16,})', self::RANDOM, null],
        ['query', '(?:code|sig(?:nature)?)=([A-Za-z0-9._~%+/*-]{16,}=*)&', self::RANDOM, null],
        [
            'netrc',
            'machine[ \t]+[^ \t]+[ \t]+login[ \t]+[^ \t]+[ \t]+password[ \t]+([^ \t"\'\\\\]+)',
            null,
            null,
        ],
        // A JWT, by the one rule every reader of one holds to, which the secret package's withholder
        // keeps and says the reasons for.
        ['jwt', Withholder::JWT, null, null],
        ['github', 'gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}', null, null],
        ['gitlab', 'glpat-[A-Za-z0-9._-]{20,}', null, null],
        [
            'google',
            'ya29\.[A-Za-z0-9._-]{10,}|GOCSPX-[A-Za-z0-9_-]{10,}|AIza[A-Za-z0-9_-]{30,}',
            null,
            null,
        ],
        ['slack', 'xox[abeoprs]-[A-Za-z0-9-]{10,}', null, null],
        ['stripe', '(?:[rs]k_(?:live|test)|whsec)_[A-Za-z0-9+/=]{10,}', self::RANDOM, null],
        ['aws', 'A(?:KIA|SIA)[A-Z0-9]{16,}', '^A(?:KIA|SIA)[A-Z]*[0-9]', null],
        // Anthropic's keys: `sk-ant-`, the kind and version of the key (`api03`, `admin01`,
        // `oat01`), and the key. Its documentation writes those three, at
        // https://platform.claude.com/docs/en/manage-claude/admin-api-keys and the pages of API keys
        // and OAuth; the pattern takes any kind, so a new one is taken too.
        ['anthropic', 'sk-ant-[a-z]{2,8}[0-9]{2}-[A-Za-z0-9_-]{20,}', null, null],
        // OpenAI's keys: `sk-proj-` for a project, `sk-admin-` for the Admin API and `sk-svcacct-` for
        // a service account, as its API reference at https://developers.openai.com/api/reference
        // writes the first two, and `sk-` and letters and digits for a user's key of the older kind,
        // which other services issue in the same form. `sk-` ends `task-`, `desk-` and `risk-`, so what
        // is before it is asked for, and a name of words such as `sk-admin-panel-component` is told
        // from a key by its proof.
        [
            'openai',
            '(?:^|[^A-Za-z0-9_-]|\\\\[nrt]|%[0-9A-Fa-f]{2})'
                . '(sk-(?:(?:proj|admin|svcacct)-[A-Za-z0-9_-]{20,}|[A-Za-z0-9]{32,}))',
            self::RANDOM,
            null,
        ],
        // Linear's personal API keys, `lin_api_`, and its OAuth access tokens, `lin_oauth_`, each
        // followed by forty letters and digits or more: the two kinds Linear has GitHub's secret
        // scanning look for.
        ['linear', 'lin_(?:api|oauth)_[A-Za-z0-9]{40,}', null, null],
        // npm's access tokens: `npm_` and 36 letters and digits, of which the last six are a CRC32 of
        // the rest in Base62, as GitHub's changelog of 2021-09-23 says.
        ['npm', 'npm_[A-Za-z0-9]{36,}', null, null],
        // Shopify's tokens: `shpat_` for an access token, `shppa_` for a delegated one and `shprt_`
        // for a refresh token, as
        // https://shopify.dev/docs/apps/build/authentication-authorization/access-tokens writes them,
        // and `shpca_` and `shpss_` for a custom app's token and an app's shared secret; each with 32
        // characters.
        ['shopify', 'shp(?:at|ca|pa|rt|ss)_[A-Za-z0-9]{32,}', null, null],
        // SendGrid's API keys: `SG.`, the key's id, `.` and its secret, 22 and 43 characters long.
        // Twilio's documentation of them says a key may be longer than its 69 characters, so the parts
        // are as long as they come.
        ['sendgrid', 'SG\.[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{40,}', null, null],
        // Cloudflare's keys and tokens: `cfk_` for a global API key, `cfut_` for a user's token and
        // `cfat_` for an account's, each forty characters and a checksum, and `cfoat_` for the OAuth
        // token Wrangler is given, as
        // https://developers.cloudflare.com/fundamentals/api/get-started/token-formats/ writes them.
        // Those made before the prefixes are forty characters with nothing to tell them by.
        ['cloudflare', 'cf(?:k|ut|at)_[A-Za-z0-9_-]{40,}|cfoat_[A-Za-z0-9._-]{20,}', null, null],
        // A signed token of `lunarlight-token`'s form. Its first part, `llt1`, is there for
        // scanners to find, and every part after it is held to the form, so a dotted name that
        // starts with it is left alone.
        [
            'lunarlight_token',
            'llt1\.[A-Za-z0-9_-]{1,64}\.[A-Za-z0-9_-]{1,64}\.(?:0|[1-9][0-9]{0,10})\.[1-9][0-9]{0,10}'
                . '\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{0,171}\.[A-Za-z0-9_-]{43,86}',
            null,
            null,
        ],
        // An IBAN, electronically or in groups of four, as ISO 13616 writes one, and what is glued to
        // its end, so that its checksum can tell whether it goes on past its length. What is before
        // it is asked for as before a JWT: a code inside a longer one is none.
        [
            'iban',
            '(?:^|[^A-Za-z0-9]|\\\\[nrt]|%[0-9A-Fa-f]{2})([A-Z]{2}[0-9]{2}'
                . '(?:[A-Za-z0-9]{11,30}|(?: [A-Za-z0-9]{4}){2,7}(?: [A-Za-z0-9]{1,4})?)[A-Za-z0-9]*)',
            null,
            Checksum::Iban,
        ],
        // A Dutch citizen service number: a number on its own, which the checksum holds to nine
        // digits. A number glued to a letter, or to a `.` or a `,` that makes it part of an amount,
        // is taken whole and is no BSN, and so is one after a `-` or a `_`, which is part of a name.
        // An escape before it is asked for first, as `%20` is followed by digits.
        [
            'bsn',
            '(?:^|%[0-9A-Fa-f]{2}|\\\\[nrt]|[^A-Za-z0-9.,_-])([0-9][A-Za-z0-9]*(?:[.,][A-Za-z0-9]+)*)',
            null,
            Checksum::Bsn,
        ],
    ];

    /**
     * Whether what it finds may go on past its line.
     *
     * @internal
     */
    public bool $block;

    /** What it is matched by, unless the extension matches it. */
    private ?Pattern $reads;

    private ?Pattern $proves;

    private ?NativeShape $native;

    /**
     * The shape `name`, which is what a report calls it, matched by `pattern`.
     *
     * With a `proof`, it fires only where that is found in what would be removed. It is
     * the second look a pattern without look-ahead cannot take: `Basic` and eight
     * letters is a header in one line and `Basic subscription` in the next.
     *
     * With a `checksum`, it fires only where what would be removed starts with a value
     * whose sum holds, and removes that value: a number of nine digits is a BSN where its
     * 11-test holds, and an amount where it does not. A proof, where there is one too, is
     * asked of the value.
     *
     * @throws InvalidRule where a pattern cannot be read
     */
    public function __construct(
        public string $name,
        private string $pattern,
        private ?string $proof = null,
        private ?Checksum $checksum = null,
    ) {
        $this->block = $pattern === KeyLines::PATTERN;
        if (Extension::answers('redact')) {
            $this->native = new NativeShape($name, $pattern, $proof, $checksum?->value);
            $this->reads = $this->proves = null;

            return;
        }
        $this->native = null;
        $this->reads = new Pattern($name, Syntax::written($name, $pattern));
        $this->proves = $proof === null ? null : new Pattern($name, Syntax::written($name, $proof));
    }

    /**
     * The shapes that ship, for a list that adds to them or leaves some out.
     *
     * @return list<self>
     */
    public static function standard(): array
    {
        return Lists::map(static fn(#[SensitiveParameter] array $shape): self => new self(...$shape), self::STANDARD);
    }

    /**
     * This shape as the extension reads it, for a redactor of the extension.
     *
     * @internal
     */
    public function native(): NativeShape
    {
        return $this->native ?? new NativeShape($this->name, $this->pattern, $this->proof, $this->checksum?->value);
    }

    /**
     * This shape as the code here reads it, for a redactor of this code.
     *
     * @internal
     */
    public function own(): self
    {
        return $this->reads !== null
            ? $this
            : Extension::without(fn(): self => new self($this->name, $this->pattern, $this->proof, $this->checksum));
    }

    /**
     * Where in `line` there is something to remove.
     *
     * @internal
     *
     * @return list<array{int, int}>
     */
    public function found(#[SensitiveParameter] string $line): array
    {
        $pattern = $this->reads;
        \assert($pattern !== null, 'a shape of the extension is never read here');
        $matches = $pattern->all($line);
        if ($matches === null) {
            return [[0, \strlen($line)]];
        }
        $found = [];
        foreach ($matches as $groups) {
            [$text, $start] = isset($groups[1][0]) ? $groups[1] : $groups[0];
            // The whole match is never null, only a group can be: this tells the type.
            $text = /* @infection-ignore-all equivalent: the whole match is text already */ (string) $text;
            if ($this->checksum !== null) {
                $kept = $this->checksum->kept($text);
                if ($kept === null) {
                    continue;
                }
                $text = substr($text, 0, $kept);
            }
            if ($text !== '' && $this->proves?->in($text) !== false) {
                $found[] = [$start, $start + \strlen($text)];
            }
        }

        return $found;
    }
}
