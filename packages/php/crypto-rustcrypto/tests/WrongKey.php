<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto\Tests;

use RuntimeException;

/** A key handed to an algorithm that does not take its kind, as the port refuses it with `wrong_key`. */
final class WrongKey extends RuntimeException {}
