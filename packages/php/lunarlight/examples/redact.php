<?php

declare(strict_types=1);

use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Lunarlight\Secret\Secret;

// Written anywhere, a secret shows its name. Only expose() gives its value.
$password = Secret::named('DATABASE_PASSWORD', 'hunter2');
echo "connecting with {$password}", PHP_EOL;

// A text that holds the value all the same is cleaned before it is written.
$redactor = new Redactor(new Rules(
    known: ['DATABASE_PASSWORD' => $password->expose()],
    namedKnown: true,
));
echo $redactor->text('login failed for hunter2'), PHP_EOL;
