<?php

declare(strict_types=1);

namespace Lunarlight\Config;

/** The format of a file a value is reached in by a path, by the name every language gives it. */
enum Format: string
{
    /** YAML, read and edited by the yaml package. */
    case Yaml = 'yaml';
    /** An INI file, as {@see Ini} reads it. */
    case Ini = 'ini';
    /** An environment file, as {@see Dotenv} reads it. */
    case Dotenv = 'dotenv';
}
