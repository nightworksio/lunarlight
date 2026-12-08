<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * The directives, the tags and the anchors of YAML, each read as one token. Part of the scanner
 * written after that of `saphyr-parser`, whose licence is in `LICENSE-saphyr-parser.txt`.
 *
 * @internal
 */
final class Tags
{
    public static function scanDirective(Cursor $cursor): Token
    {
        $start = $cursor->mark();
        $cursor->skipNonBlank();
        $name = self::scanDirectiveName($cursor);
        if ($name === 'YAML') {
            $token = self::scanVersionDirectiveValue($cursor, $start);
        } elseif ($name === 'TAG') {
            $token = self::scanTagDirectiveValue($cursor, $start);
        } else {
            $input = $cursor->input;
            while ($input->nextIsBlank()) {
                $cursor->moved($input->skipWhileBlank());
                if (!Characters::isBlankOrBreakz($input->peek())) {
                    $cursor->moved($input->fetchWhileIsYamlNonSpace()[1]);
                }
            }
            $token = new Token(TokenKind::ReservedDirective, $start, $cursor->mark());
        }
        $cursor->skipWsToEol(true);
        if (!$cursor->input->nextIsBreakz()) {
            throw new ScanError($start, 'while scanning a directive, did not find expected comment or line break');
        }
        $cursor->skipLinebreak();

        return $token;
    }

    private static function scanVersionDirectiveValue(Cursor $cursor, Marker $mark): Token
    {
        $cursor->moved($cursor->input->skipWhileBlank());
        self::scanVersionDirectiveNumber($cursor, $mark);
        if ($cursor->input->peek() !== '.') {
            throw new ScanError($mark, "while scanning a YAML directive, did not find expected digit or '.' character");
        }
        $cursor->skipNonBlank();
        self::scanVersionDirectiveNumber($cursor, $mark);

        return new Token(TokenKind::VersionDirective, $mark, $cursor->mark());
    }

    private static function scanDirectiveName(Cursor $cursor): string
    {
        $start = $cursor->mark();
        [$name, $bytes] = $cursor->input->fetchWhileIsYamlNonSpace();
        $cursor->moved($bytes);
        if ($name === '') {
            throw new ScanError($start, 'while scanning a directive, could not find expected directive name');
        }
        if (!Characters::isBlankOrBreakz($cursor->input->peek())) {
            throw new ScanError($start, 'while scanning a directive, found unexpected non-alphabetical character');
        }

        return $name;
    }

    private static function scanVersionDirectiveNumber(Cursor $cursor, Marker $mark): void
    {
        $length = 0;
        while ($cursor->input->nextIsDigit()) {
            if ($length + 1 > 9) {
                throw new ScanError($mark, 'while scanning a YAML directive, found extremely long version number');
            }
            ++$length;
            $cursor->skipNonBlank();
        }
        if ($length === 0) {
            throw new ScanError($mark, 'while scanning a YAML directive, did not find expected version number');
        }
    }

    private static function scanTagDirectiveValue(Cursor $cursor, Marker $mark): Token
    {
        $cursor->moved($cursor->input->skipWhileBlank());
        $handle = self::scanTagHandle($cursor, true, $mark);
        $cursor->moved($cursor->input->skipWhileBlank());
        $prefix = self::scanTagPrefix($cursor, $mark);
        if (!$cursor->input->nextIsBlankOrBreakz()) {
            throw new ScanError($mark, 'while scanning TAG, did not find expected whitespace or line break');
        }

        return new Token(TokenKind::TagDirective, $mark, $cursor->mark(), $handle, $prefix);
    }

    public static function scanTag(Cursor $cursor, bool $inFlow): Token
    {
        $start = $cursor->mark();
        $handle = '';
        if ($cursor->input->peekNth(1) === '<') {
            $suffix = self::scanVerbatimTag($cursor, $start);
        } else {
            // The tag is `!suffix` or `!handle!suffix`.
            $handle = self::scanTagHandle($cursor, false, $start);
            if (\strlen($handle) >= 2 && str_starts_with($handle, '!') && str_ends_with($handle, '!')) {
                $suffix = self::scanTagShorthandSuffix($cursor, '', $start);
            } else {
                $suffix = self::scanTagShorthandSuffix($cursor, $handle, $start);
                $handle = '!';
                // The tag `!` alone is the handle `` and the suffix `!`.
                if ($suffix === '') {
                    $handle = '';
                    $suffix = '!';
                }
            }
        }
        if (
            Characters::isBlankOrBreakz($cursor->input->peek())
            || ($inFlow && $cursor->input->nextIsFlow())
        ) {
            return new Token(TokenKind::Tag, $start, $cursor->mark(), $handle, $suffix);
        }
        throw new ScanError($start, 'while scanning a tag, did not find expected whitespace or line break');
    }

    private static function scanTagHandle(Cursor $cursor, bool $directive, Marker $mark): string
    {
        if ($cursor->input->peek() !== '!') {
            throw new ScanError($mark, "while scanning a tag, did not find expected '!'");
        }
        $cursor->skipNonBlank();
        [$letters, $bytes] = $cursor->input->fetchWhileIsAlpha();
        $handle = "!{$letters}";
        $cursor->moved($bytes);
        if ($cursor->input->peek() === '!') {
            $handle .= '!';
            $cursor->skipNonBlank();
        } elseif ($directive && $handle !== '!') {
            // In a `%TAG` directive a handle is `!`, `!!` or `!name!`.
            throw new ScanError($mark, "while parsing a tag directive, did not find expected '!'");
        }

        return $handle;
    }

    /** A tag prefix: local, `!` and URI characters, or global, a tag character and URI ones. */
    private static function scanTagPrefix(Cursor $cursor, Marker $start): string
    {
        $input = $cursor->input;
        if ($input->peek() === '!') {
            $prefix = '!';
            $cursor->skipNonBlank();
        } elseif (!Characters::isTagChar($input->peek())) {
            throw new ScanError($start, 'invalid global tag character');
        } elseif ($input->peek() === '%') {
            $prefix = self::scanUriEscapes($cursor, $start);
        } else {
            $prefix = $input->peek();
            $cursor->skipNonBlank();
        }
        while (Characters::isUriChar($input->peek())) {
            if ($input->peek() === '%') {
                $prefix .= self::scanUriEscapes($cursor, $start);
            } else {
                $prefix .= $input->peek();
                $cursor->skipNonBlank();
            }
        }

        return $prefix;
    }

    private static function scanVerbatimTag(Cursor $cursor, Marker $start): string
    {
        // `!<`
        $cursor->skipNonBlank();
        $cursor->skipNonBlank();
        $tag = '';
        $input = $cursor->input;
        while (Characters::isUriChar($input->peek())) {
            if ($input->peek() === '%') {
                $tag .= self::scanUriEscapes($cursor, $start);
            } else {
                $tag .= $input->peek();
                $cursor->skipNonBlank();
            }
        }
        if ($input->peek() !== '>') {
            throw new ScanError($start, "while scanning a verbatim tag, did not find the expected '>'");
        }
        $cursor->skipNonBlank();

        return $tag;
    }

    private static function scanTagShorthandSuffix(
        Cursor $cursor,
        #[SensitiveParameter]
        string $head,
        Marker $mark,
    ): string {
        // The head's bytes count, and its `!` is not copied.
        $length = \strlen($head);
        $suffix = $length > 1 ? substr($head, 1) : '';
        $input = $cursor->input;
        while (Characters::isTagChar($input->peek())) {
            if ($input->peek() === '%') {
                $suffix .= self::scanUriEscapes($cursor, $mark);
            } else {
                $suffix .= $input->peek();
                $cursor->skipNonBlank();
            }
            ++$length;
        }
        if ($length === 0) {
            throw new ScanError($mark, 'while parsing a tag, did not find expected tag URI');
        }

        return $suffix;
    }

    /** One character written as the `%` escapes of its UTF-8. */
    private static function scanUriEscapes(Cursor $cursor, Marker $mark): string
    {
        $width = 0;
        $code = 0;
        $input = $cursor->input;
        do {
            $c = $input->peekNth(1);
            $nc = $input->peekNth(2);
            if (!($input->peek() === '%' && Characters::isHex($c) && Characters::isHex($nc))) {
                throw new ScanError($mark, 'while parsing a tag, found an invalid escape sequence');
            }
            $byte = (int) hexdec($c . $nc);
            if ($width === 0) {
                $width = match (true) {
                    ($byte & 0x80) === 0 => 1,
                    ($byte & 0xE0) === 0xC0 => 2,
                    ($byte & 0xF0) === 0xE0 => 3,
                    ($byte & 0xF8) === 0xF0 => 4,
                    default => throw new ScanError($mark, 'while parsing a tag, found an incorrect leading UTF-8 byte'),
                };
                $code = $byte;
            } else {
                if (($byte & 0xC0) !== 0x80) {
                    throw new ScanError($mark, 'while parsing a tag, found an incorrect trailing UTF-8 byte');
                }
                // The bytes are put side by side, as the parser does, not decoded.
                $code = $code * 256 + $byte;
            }
            $cursor->skipNNonBlank(3);
            --$width;
        } while ($width > 0);

        return Characters::of($code, $mark, 'while parsing a tag, found an invalid UTF-8 codepoint');
    }

    public static function scanAnchor(Cursor $cursor, bool $alias): Token
    {
        $start = $cursor->mark();
        $cursor->skipNonBlank();
        $name = '';
        while (Characters::isAnchorChar($cursor->input->peek())) {
            $name .= $cursor->input->peek();
            $cursor->skipNonBlank();
        }
        if ($name === '') {
            throw new ScanError(
                $start,
                'while scanning an anchor or alias, did not find expected alphabetic or numeric character',
            );
        }

        return new Token($alias ? TokenKind::Alias : TokenKind::Anchor, $start, $cursor->mark(), $name);
    }
}
