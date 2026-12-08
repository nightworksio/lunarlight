<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

use Closure;
use SensitiveParameter;

/**
 * A URL's host name in the ASCII form the WHATWG URL parser writes it in: domain to ASCII, with
 * the tables of UTS 46 where ext-intl holds them.
 *
 * The parser maps a name through UTS 46 (non-transitional, with the checks of bidirectional text
 * and of joiners, without the checks of hyphens and of lengths), which needs Unicode's tables.
 * Where ext-intl is loaded its ICU maps the name, and the answer is the parser's. Where it is not,
 * a name in ASCII with no label in IDNA's ASCII form is put in lower case, which is all UTS 46
 * does to one; a label in IDNA's ASCII form is taken where its Punycode decodes, not held to the
 * tables; and a name beyond ASCII is refused. So the same host may be taken on one machine and
 * refused on another, and a label of Punycode the tables refuse is taken where ext-intl is not.
 *
 * @internal
 */
final class Domain
{
    /** The prefix of a label in IDNA's ASCII form, in the lower case it is compared in. */
    private const string ACE = 'xn--';

    /**
     * `name`, the host of a URL with its escapes decoded, in ASCII as the parser writes it, mapped
     * by `idna` where a mapping is needed and there is one: null where it is refused.
     *
     * @param ?Closure(string): ?string $idna
     */
    public static function ascii(#[SensitiveParameter] string $name, ?Closure $idna): ?string
    {
        if ($name === '') {
            return null;
        }
        $ascii = preg_match('/[\x80-\xFF]/', $name) === 0;
        if ($ascii && !str_contains(strtolower($name), self::ACE)) {
            return strtolower($name);
        }
        if ($idna !== null) {
            return $idna($name);
        }
        if (!$ascii) {
            return null;
        }
        $name = strtolower($name);
        foreach (explode('.', $name) as $label) {
            if (str_starts_with($label, self::ACE) && Punycode::decode(substr($label, \strlen(self::ACE))) === null) {
                return null;
            }
        }

        return $name;
    }

    /**
     * The mapping of UTS 46 as the parser applies it, where ext-intl is loaded.
     *
     * @return ?Closure(string): ?string
     */
    public static function idna(): ?Closure
    {
        return \extension_loaded('intl') ? self::icu(...) : null;
    }

    /**
     * `name` mapped by ICU, or null where ICU finds a fault the parser holds against it. A fault
     * of a hyphen or of a length is not held: the parser asks for neither check. ICU gives no
     * answer for a name whose ASCII form is longer than 254 bytes, and such a name is refused.
     */
    private static function icu(#[SensitiveParameter] string $name): ?string
    {
        $ignored = IDNA_ERROR_EMPTY_LABEL | IDNA_ERROR_LABEL_TOO_LONG | IDNA_ERROR_DOMAIN_NAME_TOO_LONG
            | IDNA_ERROR_LEADING_HYPHEN | IDNA_ERROR_TRAILING_HYPHEN | IDNA_ERROR_HYPHEN_3_4;
        $info = [];
        idn_to_ascii(
            $name,
            IDNA_NONTRANSITIONAL_TO_ASCII | IDNA_CHECK_BIDI | IDNA_CHECK_CONTEXTJ,
            INTL_IDNA_VARIANT_UTS46,
            $info,
        );
        // ICU fills it in, with no keys where it gives no answer.
        $info = \is_array($info) ? $info : [];
        $result = $info['result'] ?? null;
        $errors = $info['errors'] ?? null;
        // @infection-ignore-all equivalent: ICU gives its errors with its result, and neither where it gives none
        $answered = \is_string($result) && \is_int($errors);

        return $answered && ($errors & ~$ignored) === 0 ? $result : null;
    }
}
