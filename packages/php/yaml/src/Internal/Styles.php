<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Style;
use SensitiveParameter;

/**
 * The scalars of YAML as they are written: in a block, in quotes, and plain. Part of the scanner
 * written after that of `saphyr-parser`, whose licence is in `LICENSE-saphyr-parser.txt`.
 *
 * @internal
 */
final class Styles
{
    /** What an escape of one character after `\` stands for. */
    private const array ESCAPES = [
        '0' => "\0", 'a' => "\x07", 'b' => "\x08", 't' => "\t", "\t" => "\t", 'n' => "\n", 'v' => "\x0B",
        'f' => "\x0C", 'r' => "\r", 'e' => "\x1B", ' ' => ' ', '"' => '"', '/' => '/', '\\' => '\\',
        'N' => "\u{85}", '_' => "\u{A0}", 'L' => "\u{2028}", 'P' => "\u{2029}",
    ];

    /** How many hexadecimal digits follow each escape of a code. */
    private const array HEX_ESCAPES = ['x' => 2, 'u' => 4, 'U' => 8];

    /** A literal or a folded scalar, in a block whose indentation is `blockIndent`. */
    public static function scanBlockScalar(Cursor $cursor, bool $literal, int $blockIndent): Token
    {
        $start = $cursor->mark();
        $chomping = 'clip';
        $increment = 0;
        $leadingBlank = false;
        $text = '';
        $leadingBreak = '';
        $trailing = '';
        $input = $cursor->input;
        $indicator = static function () use ($cursor, $input, $start, &$increment): void {
            if ($input->peek() === '0') {
                throw new ScanError($start, 'while scanning a block scalar, found an indentation indicator equal to 0');
            }
            $increment = (int) $input->peek();
            $cursor->skipNonBlank();
        };

        // `|` or `>`
        $cursor->skipNonBlank();
        if ($input->peek() === '+' || $input->peek() === '-') {
            $chomping = $input->peek() === '+' ? 'keep' : 'strip';
            $cursor->skipNonBlank();
            if ($input->nextIsDigit()) {
                $indicator();
            }
        } elseif ($input->nextIsDigit()) {
            $indicator();
            if ($input->peek() === '+' || $input->peek() === '-') {
                $chomping = $input->peek() === '+' ? 'keep' : 'strip';
                $cursor->skipNonBlank();
            }
        }
        $cursor->skipWsToEol(true);
        if (!$input->nextIsBreakz()) {
            throw new ScanError($start, 'while scanning a block scalar, did not find expected comment or line break');
        }
        if ($input->nextIsBreak()) {
            $cursor->skipBreak();
        }
        if ($input->peek() === "\t") {
            throw new ScanError($start, 'a block scalar content cannot start with a tab');
        }
        // The leading line breaks, and the indentation where no indicator gave it.
        if ($increment > 0) {
            $indent = $blockIndent >= 0 ? $blockIndent + $increment : $increment;
            self::skipBlockScalarIndent($cursor, $indent, $trailing);
        } else {
            $indent = self::skipBlockScalarFirstLineIndent($cursor, $blockIndent, $trailing);
        }
        // The text ends with no content, as `- |+` does.
        if ($input->nextIsZ()) {
            // The line break that ends the header is no content, so with no content line there
            // is nothing to strip or clip. Kept, the breaks after the header stay, and a last
            // line of white space alone is a line.
            $contents = match (true) {
                $chomping !== 'keep' => '',
                $trailing === '' && $cursor->line > $start->line && $cursor->col > 0 => "\n",
                default => $trailing,
            };

            return new Token(
                TokenKind::Scalar,
                $start,
                $cursor->mark(),
                $contents,
                style: $literal ? Style::Literal : Style::Folded,
            );
        }
        if ($cursor->col < $indent && $cursor->col > $blockIndent) {
            throw new ScanError($cursor->mark(), 'wrongly indented line in block scalar');
        }
        while ($cursor->col === $indent && Characters::isYamlNonBreak($input->peek())) {
            // A document marker ends the scalar, whether it starts another document or not.
            if ($indent === 0 && $input->nextIsDocumentIndicator()) {
                break;
            }
            // At the first content character of a content line.
            $trailingBlank = $input->nextIsBlank();
            if (!$literal && $leadingBreak !== '' && !$leadingBlank && !$trailingBlank) {
                $text .= $trailing === '' ? ' ' : $trailing;
            } else {
                $text .= $leadingBreak . $trailing;
            }
            $leadingBreak = '';
            $trailing = '';
            $leadingBlank = $input->nextIsBlank();
            for ($c = $input->peek(); Characters::isYamlNonBreak($c); $c = $input->peek()) {
                $text .= $c;
                $cursor->skipBlank();
            }
            $leadingBreak = "\n";
            if (!$input->nextIsBreak()) {
                // The end of the text ends the content line as a line break would.
                break;
            }
            $cursor->skipBreak();
            self::skipBlockScalarIndent($cursor, $indent, $trailing);
            // A last line holding the whole indentation and ended by the end of the text is an
            // empty line.
            if (Characters::isZ($input->peek()) && $cursor->col >= max($indent, 1)) {
                $trailing .= "\n";
            }
        }
        if ($chomping !== 'strip') {
            $text .= $leadingBreak;
        }
        if ($chomping === 'keep') {
            $text .= $trailing;
        }

        return new Token(
            TokenKind::Scalar,
            $start,
            $cursor->mark(),
            $text,
            style: $literal ? Style::Literal : Style::Folded,
        );
    }

    /** Skips a block scalar's indentation and its empty lines, each kept in `trailing`. */
    private static function skipBlockScalarIndent(
        Cursor $cursor,
        int $indent,
        #[SensitiveParameter]
        string &$trailing,
    ): void {
        for (;;) {
            // Tabs are no indentation.
            while ($cursor->col < $indent && $cursor->input->peek() === ' ') {
                $cursor->skipBlank();
            }
            if (!$cursor->input->nextIsBreak()) {
                return;
            }
            $cursor->skipBreak();
            $trailing .= "\n";
        }
    }

    /**
     * The indentation of a block scalar, from its first lines: the longest of the lines of white
     * space before its first content, and at least one more than the block it is in.
     */
    private static function skipBlockScalarFirstLineIndent(
        Cursor $cursor,
        int $blockIndent,
        #[SensitiveParameter]
        string &$trailing,
    ): int {
        $most = 0;
        for (;;) {
            while ($cursor->input->peek() === ' ') {
                $cursor->skipBlank();
            }
            $most = max($most, $cursor->col);
            if (!$cursor->input->nextIsBreak()) {
                break;
            }
            $cursor->skipBreak();
            $trailing .= "\n";
        }
        // At the top of a text, `|` and a first line that is not indented is indented 0.
        $indent = max($most, $blockIndent + 1);

        return $blockIndent > 0 ? max($indent, 1) : $indent;
    }

    /**
     * A single- or double-quoted scalar, in a flow collection where `inFlow` says so, and in a block
     * whose indentation is `blockIndent`.
     */
    public static function scanFlowScalar(Cursor $cursor, bool $single, bool $inFlow, int $blockIndent): Token
    {
        $start = $cursor->mark();
        $text = '';
        $leadingBreak = '';
        $trailingBreaks = '';
        $whitespaces = '';
        $input = $cursor->input;
        $quote = $single ? "'" : '"';
        // The left quote.
        $cursor->skipNonBlank();
        for (;;) {
            if ($cursor->col === 0 && $input->nextIsDocumentIndicator()) {
                throw new ScanError($start, 'while scanning a quoted scalar, found unexpected document indicator');
            }
            if ($input->nextIsZ()) {
                throw new ScanError($start, 'while scanning a quoted scalar, found unexpected end of stream');
            }
            if ($cursor->col < $blockIndent) {
                throw new ScanError($start, 'invalid indentation in quoted scalar');
            }
            [$taken, $leadingBlanks] = self::consumeFlowScalarNonWhitespaceChars($cursor, $single, $start);
            $text .= $taken;
            if ($input->peek() === $quote) {
                break;
            }
            while ($input->nextIsBlankOrBreak()) {
                if ($input->nextIsBlank()) {
                    if (!$leadingBlanks) {
                        $whitespaces .= $input->peek();
                    } elseif ($input->peek() === "\t" && $cursor->col < $blockIndent) {
                        throw new ScanError($cursor->mark(), 'tab cannot be used as indentation');
                    }
                    $cursor->skipBlank();
                } elseif ($leadingBlanks) {
                    $cursor->skipBreak();
                    $trailingBreaks .= "\n";
                } else {
                    $whitespaces = '';
                    $cursor->skipBreak();
                    $leadingBreak .= "\n";
                    $leadingBlanks = true;
                }
            }
            // The white space is kept, or the line breaks folded.
            if (!$leadingBlanks) {
                $text .= $whitespaces;
                $whitespaces = '';
            } elseif ($leadingBreak === '') {
                $text .= $trailingBreaks;
                $trailingBreaks = '';
            } else {
                $text .= $trailingBreaks === '' ? ' ' : $trailingBreaks;
                $trailingBreaks = '';
                $leadingBreak = '';
            }
        }
        // The right quote, and nothing after it on its line but what may follow a scalar.
        $cursor->skipNonBlank();
        $cursor->skipWsToEol(true);
        $next = $input->peek();
        $followed = (\in_array($next, [',', '}', ']'], true) && $inFlow)
            || Characters::isBreakz($next)
            || ($next === ':' && ($inFlow || $start->line === $cursor->line));
        if (!$followed) {
            throw new ScanError($cursor->mark(), 'invalid trailing content after double-quoted scalar');
        }

        return new Token(
            TokenKind::Scalar,
            $start,
            $cursor->mark(),
            $text,
            style: $single ? Style::Single : Style::Double,
        );
    }

    /**
     * The characters of a quoted scalar up to white space, its end or its closing quote, escapes
     * read. The flag is whether an escaped line break ended them.
     *
     * @return array{string, bool}
     */
    private static function consumeFlowScalarNonWhitespaceChars(Cursor $cursor, bool $single, Marker $start): array
    {
        $text = '';
        $input = $cursor->input;
        while (!Characters::isBlankOrBreakz($input->peek())) {
            $c = $input->peek();
            if ($c === "'" && $single && $input->peekNth(1) === "'") {
                $text .= "'";
                $cursor->skipNNonBlank(2);
            } elseif (($c === "'" && $single) || ($c === '"' && !$single)) {
                break;
            } elseif ($c === '\\' && !$single && Characters::isBreak($input->peekNth(1))) {
                $cursor->skipNonBlank();
                $cursor->skipLinebreak();

                return [$text, true];
            } elseif ($c === '\\' && !$single) {
                $text .= self::resolveFlowScalarEscapeSequence($cursor, $start);
            } else {
                $text .= $c;
                $cursor->skipNonBlank();
            }
        }

        return [$text, false];
    }

    /** The character an escape of a double-quoted scalar stands for, at its `\`. */
    private static function resolveFlowScalarEscapeSequence(Cursor $cursor, Marker $start): string
    {
        $escaped = $cursor->input->peekNth(1);
        $named = self::ESCAPES[$escaped] ?? null;
        $length = self::HEX_ESCAPES[$escaped] ?? 0;
        if ($named === null && $length === 0) {
            throw new ScanError($start, 'while parsing a quoted scalar, found unknown escape character');
        }
        $cursor->skipNNonBlank(2);
        if ($named !== null) {
            return $named;
        }
        $digits = '';
        for ($at = 0; $at < $length; ++$at) {
            $c = $cursor->input->peekNth($at);
            if (!Characters::isHex($c)) {
                throw new ScanError($start, 'while parsing a quoted scalar, did not find expected hexadecimal number');
            }
            $digits .= $c;
        }
        $character = Characters::of(
            (int) hexdec($digits),
            $start,
            'while parsing a quoted scalar, found invalid Unicode character escape code',
        );
        $cursor->skipNNonBlank($length);

        return $character;
    }

    /**
     * A plain scalar, which may go on over several lines where it is indented to `indent` at least,
     * and where a comment cut it off, where one did. In a flow collection, a flow indicator ends it.
     *
     * @return array{Token, ?Marker}
     */
    public static function scanPlainScalar(Cursor $cursor, int $indent, bool $inFlow): array
    {
        $start = $cursor->mark();
        if ($inFlow && $start->col < $indent) {
            throw new ScanError($start, 'invalid indentation in flow construct');
        }
        $text = '';
        $whitespaces = '';
        $leadingBreak = '';
        $trailingBreaks = '';
        $interrupted = null;
        $end = $start;
        $input = $cursor->input;
        for (;;) {
            if (($cursor->col === 0 && $input->nextIsDocumentIndicator()) || $input->peek() === '#') {
                // A comment after the scalar and white space, in a block, is refused once a next
                // line would go on with the scalar, which is not known yet.
                if ($input->peek() === '#' && $text !== '' && $whitespaces !== '' && !$inFlow) {
                    $interrupted = $cursor->mark();
                }
                break;
            }
            if ($inFlow && $text === '' && $input->peek() === '-' && Characters::isFlow($input->peekNth(1))) {
                throw new ScanError($cursor->mark(), "plain scalar cannot start with '-' followed by ,[]{}");
            }
            if (!$input->nextIsBlankOrBreakz() && $input->nextCanBePlainScalar($inFlow)) {
                if ($cursor->leadingWhitespace) {
                    if ($leadingBreak === '') {
                        $text .= $trailingBreaks;
                    } else {
                        $text .= $trailingBreaks === '' ? ' ' : $trailingBreaks;
                    }
                    $trailingBreaks = '';
                    $leadingBreak = '';
                    $cursor->leadingWhitespace = false;
                } else {
                    $text .= $whitespaces;
                    $whitespaces = '';
                }
                do {
                    $text .= $input->peek();
                    $cursor->skipNonBlank();
                } while (!$input->nextIsBlankOrBreakz() && $input->nextCanBePlainScalar($inFlow));
                $end = $cursor->mark();
            }
            // The scalar ends at the end of the text, at `: `, or at a flow indicator in a flow.
            if (!$input->nextIsBlankOrBreak()) {
                break;
            }
            while ($input->nextIsBlankOrBreak()) {
                if ($input->nextIsBlank()) {
                    if (!$cursor->leadingWhitespace) {
                        $whitespaces .= $input->peek();
                        $cursor->skipBlank();
                    } elseif ($cursor->col < $indent && $input->peek() === "\t") {
                        // A tab in the indentation is allowed only on a line with nothing else.
                        $cursor->skipWsToEol(true);
                        if (!$input->nextIsBreakz()) {
                            throw new ScanError($start, 'while scanning a plain scalar, found a tab');
                        }
                    } else {
                        $cursor->skipBlank();
                    }
                } elseif ($cursor->leadingWhitespace) {
                    $cursor->skipBreak();
                    $trailingBreaks .= "\n";
                } else {
                    $whitespaces = '';
                    $cursor->skipBreak();
                    $leadingBreak .= "\n";
                    $cursor->leadingWhitespace = true;
                }
            }
            if (!$inFlow && $cursor->col < $indent) {
                break;
            }
        }
        // A plain scalar takes at least a character: the scanner starts one only at a character
        // that can begin it, and comments, document markers and tabs are passed over before.
        return [new Token(TokenKind::Scalar, $start, $end, $text), $interrupted];
    }
}
