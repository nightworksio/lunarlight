<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

/** The delimiter a writer cuts cells with: one that every spreadsheet reads and a reading finds. */
enum Delimiter: string
{
    /** `,`, RFC 4180's. */
    case Comma = ',';
    /** `;`, which a spreadsheet whose decimal sign is the comma reads. */
    case Semicolon = ';';
    /** A tab. */
    case Tab = "\t";
    /** `|`. */
    case Pipe = '|';
}
