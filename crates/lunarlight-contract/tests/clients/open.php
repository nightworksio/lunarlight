<?php

// The canvas client in PHP with open types: the answers it takes that its contract
// does not name, and those it refuses all the same.

declare(strict_types=1);

use Contract\Client;
use Contract\ClientError;
use Contract\Transport;
use Contract\Types\BodySettingFontFamily;
use Contract\Types\BodySettingFontSize;
use Contract\Types\BodySettingLineHeight;
use Contract\Types\CanvasReachOnly;
use Contract\Types\CanvasReachOption1;
use Contract\Types\CanvasReachUnrecognised;
use Contract\Types\CanvasTone;
use Contract\Types\Dash;
use Contract\Types\ShapeCircle;
use Contract\Types\ShapeUnrecognised;
use Contract\Types\Stroke;

$directory = $argv[1];
spl_autoload_register(static function (string $class) use ($directory): void {
    $file = $directory . '/' . str_replace('\\', '/', substr($class, strlen('Contract\\'))) . '.php';
    if (is_file($file)) {
        require $file;
    }
});

/** A transport that keeps what it is sent and answers in turn. */
final class Fake implements Transport
{
    public ?string $sent = null;

    /** @param list<array{int, string}> $answers */
    public function __construct(private array $answers)
    {
    }

    public function send(string $method, string $target, array $headers, ?string $body): array
    {
        $this->sent = $body;
        return array_shift($this->answers) ?? [204, ''];
    }
}

function holds(bool $held, mixed $what): void
{
    if (!$held) {
        throw new RuntimeException(var_export($what, true));
    }
}

$taken = [
    '{"tone":"calm","shapes":[{"kind":"circle","radius":2.5}],"reach":"all"}',
    '{"tone":"calm","shapes":[],"reach":{"only":["a"]}}',
    '{"tone":"odd","shapes":[{"kind":"star","points":{"n":5}}],"reach":"some"}',
    '{"tone":"calm","shapes":[],"reach":{"except":["a"]}}',
];
$refused = [
    '{"tone":1,"shapes":[]}',
    '{"tone":"calm","shapes":[{"kind":"circle"}]}',
    '{"tone":"calm","shapes":[{"kind":1}]}',
    '{"tone":"calm","shapes":[{"points":5}]}',
    '{"tone":"calm","shapes":["star"]}',
    '{"tone":"calm","shapes":[],"reach":{"only":1}}',
    '{"tone":"calm","shapes":[],"reach":{"except":1,"but":2}}',
    '{"tone":"calm","shapes":[],"reach":3}',
    '{"tone":"calm","shapes":[],"reach":[3]}',
];
$marks = [
    '{"width":2,"ink":"red"}',
    '{"gap":3}',
    '{"width":2}',
];
$settings = [
    '{"font-size":12}',
    '{"line-height":{"gap":2}}',
    '{"font-size":"big"}',
];
$answers = [...$taken, ...$refused, ...$marks, ...$settings];
$fake = new Fake(array_map(static fn (string $body): array => [200, $body], $answers));
$client = new Client($fake);

$canvases = array_map(static fn (string $body): object => $client->showCanvas(), $taken);
holds($canvases[0]->tone === CanvasTone::Calm, $canvases[0]);
holds($canvases[0]->shapes[0] instanceof ShapeCircle, $canvases[0]);
holds($canvases[0]->reach === CanvasReachOption1::All, $canvases[0]);
holds($canvases[1]->reach instanceof CanvasReachOnly, $canvases[1]);
holds($canvases[2]->tone === 'odd', $canvases[2]);
$star = $canvases[2]->shapes[0];
holds($star instanceof ShapeUnrecognised && $star->value === ['kind' => 'star', 'points' => ['n' => 5]], $star);
$some = $canvases[2]->reach;
holds($some instanceof CanvasReachUnrecognised && $some->value === 'some', $some);
$except = $canvases[3]->reach;
holds($except instanceof CanvasReachUnrecognised && $except->value === ['except' => ['a']], $except);

foreach ($refused as $body) {
    try {
        $client->showCanvas();
    } catch (ClientError) {
        continue;
    }
    throw new RuntimeException("{$body} was taken");
}

$stroke = $client->showMark();
holds($stroke instanceof Stroke && $stroke->width === 2 && $stroke->ink === 'red', $stroke);
$dash = $client->showMark();
holds($dash instanceof Dash && $dash->gap === 3, $dash);
try {
    $client->showMark();
    throw new RuntimeException('a mark that is neither was taken');
} catch (ClientError) {
}

$size = $client->showSetting();
holds($size instanceof BodySettingFontSize && $size->fontSize === 12, $size);
$height = $client->showSetting();
holds($height instanceof BodySettingLineHeight && $height->lineHeight instanceof Dash && $height->lineHeight->gap === 2, $height);
try {
    $client->showSetting();
    throw new RuntimeException('a setting of another type was taken');
} catch (ClientError) {
}
$client->set(new BodySettingFontFamily('serif'));
holds(json_decode((string) $fake->sent) == json_decode('{"font-family":"serif"}'), $fake->sent);

foreach ($canvases as $at => $canvas) {
    $client->hangCanvas($canvas);
    holds(json_decode((string) $fake->sent) == json_decode($taken[$at]), $fake->sent);
}

echo "it conforms\n";
