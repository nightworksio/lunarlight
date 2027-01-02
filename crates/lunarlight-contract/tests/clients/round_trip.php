<?php

// The notes client in PHP, run over a transport that answers as each call below
// says: what it sends, and the types it reads back.

declare(strict_types=1);

use Contract\Client;
use Contract\ClientError;
use Contract\Download;
use Contract\Events;
use Contract\IdempotencyKey;
use Contract\Opened;
use Contract\Refusal;
use Contract\Streams;
use Contract\Transport;
use Contract\Types\NewNote;
use Contract\Types\Note;
use Contract\Types\Owner;
use Contract\Types\ShapeCircle;
use Contract\Types\ShapeSquare;
use Contract\Types\_Unset;

$directory = $argv[1];
spl_autoload_register(static function (string $class) use ($directory): void {
    $file = $directory . '/' . str_replace('\\', '/', substr($class, strlen('Contract\\'))) . '.php';
    if (is_file($file)) {
        require $file;
    }
});

/** A transport that keeps what it is sent and answers in turn. */
final class Fake implements Streams
{
    /** @var list<array{string, string, array<string, string>, ?string}> */
    public array $sent = [];

    /** @param list<array{int, string}> $answers */
    public function __construct(private array $answers)
    {
    }

    public function send(string $method, string $target, array $headers, ?string $body): array
    {
        $this->sent[] = [$method, $target, $headers, $body];
        $answer = array_shift($this->answers);
        return [$answer[0], $answer[1], $answer[2] ?? []];
    }

    public function open(string $method, string $target, array $headers, ?string $body): array
    {
        [$status, $answer, $answered] = $this->send($method, $target, $headers, $body);
        return [$status, $answered === [] ? ['content-type' => 'text/event-stream'] : $answered, $answer];
    }
}

function holds(bool $held, string $what): void
{
    if (!$held) {
        throw new RuntimeException($what);
    }
}

$note = [
    'text' => 'hi',
    'created-at' => '2026-12-14',
    'owner' => ['id' => 'o 1', 'pinned' => ['text' => 'p']],
    'tags' => ['a'],
    'meta' => ['n' => 2],
];
$fake = new Fake([
    [200, json_encode($note, JSON_THROW_ON_ERROR)],
    [201, '{"text": "new"}'],
    [204, ''],
    [204, ''],
    [200, '{"kind": "square", "side": 3}'],
    [404, '{"title": "Not Found", "status": 404}'],
    [200, '{"text": 3}'],
    [200, '{"text": "kept"}'],
    [202, '{"id": "o 2"}'],
    [204, ''],
    [206, '{"text": "kept"}'],
    [202, '{"text": "kept"}'],
    [200, '{"text": "found"}'],
    [200, '{"text": "found"}'],
]);
$client = new Client($fake, 's3cret');
ob_start();
var_dump($client);
print_r($client);
$printed = (string) ob_get_clean();
holds(!str_contains($printed, 's3cret') && str_contains($printed, '[REDACTED]'), 'the client printed its credential ' . $printed);

$read = $client->showNote('a/b c', '2');
holds($fake->sent[0][0] === 'GET' && $fake->sent[0][1] === '/notes/a%2Fb%20c?version=2', 'show note sent ' . $fake->sent[0][1]);
holds($fake->sent[0][3] === null, 'show note sent a body');
holds(($fake->sent[0][2]['x-token'] ?? '') === 's3cret', 'show note sent no credential');
holds($read->text === 'hi' && $read->createdAt === '2026-12-14', 'the note read ' . var_export($read, true));
holds($read->owner instanceof Owner && $read->owner->id === 'o 1', 'the owner read ' . var_export($read->owner, true));
holds($read->owner->pinned instanceof Note && $read->owner->pinned->text === 'p', 'the pinned note read');
holds($read->tags === ['a'] && $read->meta === ['n' => 2], 'the tags and the map read ' . var_export($read, true));

$written = $client->writeNote('yes', new NewNote('new'));
holds($fake->sent[1][0] === 'POST' && $fake->sent[1][1] === '/notes?draft=yes', 'write note sent ' . $fake->sent[1][1]);
holds(($fake->sent[1][2]['content-type'] ?? '') === 'application/json', 'write note sent no content type');
holds(json_decode((string) $fake->sent[1][3], true) === ['text' => 'new'], 'write note sent ' . $fake->sent[1][3]);
holds($written->text === 'new' && $written->owner === _Unset::Unset, 'the note written read ' . var_export($written, true));

$client->forgetNote('x');
holds($fake->sent[2][0] === 'DELETE' && $fake->sent[2][1] === '/notes/x', 'forget note sent ' . $fake->sent[2][1]);
holds(!isset($fake->sent[2][2]['x-token']), 'forget note, which is public, sent the credential');

$client->draw('c', new ShapeCircle(2.5));
holds($fake->sent[3][0] === 'PUT' && $fake->sent[3][1] === '/shapes/c:draw', 'draw sent ' . $fake->sent[3][1]);
holds(json_decode((string) $fake->sent[3][3], true) == ['kind' => 'circle', 'radius' => 2.5], 'draw sent ' . $fake->sent[3][3]);

try {
    $client->draw('c', new ShapeCircle(NAN));
    throw new RuntimeException('a number that is not finite was sent');
} catch (JsonException) {
}
holds(count($fake->sent) === 4, 'a body that was not written was sent');

$shape = $client->showShape('s');
holds($shape instanceof ShapeSquare && $shape->side === 3.0, 'the shape read ' . var_export($shape, true));

foreach ([404, 200] as $status) {
    try {
        $client->showNote('x');
        throw new RuntimeException("an answer of {$status} was taken");
    } catch (ClientError $error) {
        holds($error->status === $status, "the error of {$status} said {$error->status}");
    }
}

$archived = $client->archiveNote('a');
holds($fake->sent[7][0] === 'POST' && $fake->sent[7][1] === '/notes/a/archive', 'archive note sent ' . $fake->sent[7][1]);
holds($archived['status'] === 200 && $archived['body'] instanceof Note && $archived['body']->text === 'kept', 'the note archived read ' . var_export($archived, true));
$archived = $client->archiveNote('a');
holds($archived['status'] === 202 && $archived['body'] instanceof Owner && $archived['body']->id === 'o 2', 'the owner read ' . var_export($archived, true));
$archived = $client->archiveNote('a');
holds($archived === ['status' => 204, 'body' => null], 'nothing read ' . var_export($archived, true));
foreach ([206, 202] as $status) {
    try {
        $client->archiveNote('a');
        throw new RuntimeException("an answer of {$status} was taken");
    } catch (ClientError $error) {
        holds($error->status === $status, "the error of {$status} said {$error->status}");
    }
}

holds($client->findNotes(['a b', 'c'])->text === 'found', 'the note found read');
holds(end($fake->sent)[1] === '/notes?tag=a%20b&tag=c', 'find notes sent ' . end($fake->sent)[1]);
$client->findNotes([], ['d']);
holds(end($fake->sent)[1] === '/notes?not=d', 'find notes sent ' . end($fake->sent)[1]);
holds((end($fake->sent)[2]['x-token'] ?? '') === 's3cret', 'find notes sent no credential');

$refusing = new Fake([
    [409, '{"title": "Taken", "code": "NOTE_TAKEN"}'],
    [409, '{"code": "NOTE_SHIPPED"}'],
    [410, '{"code": "NOTE_GONE"}'],
    [206, '{"code": "NOTE_SHIPPED"}'],
    [500, 'not a problem'],
]);
$refused = new Client($refusing, 's3cret');
foreach ([
    [static fn () => $refused->writeNote('no', new NewNote('new')), Refusal::NoteTaken, 409],
    [static fn () => $refused->writeNote('no', new NewNote('new')), null, 409],
    [static fn () => $refused->archiveNote('a'), Refusal::NoteGone, 410],
    [static fn () => $refused->archiveNote('a'), null, 206],
    [static fn () => $refused->archiveNote('a'), null, 500],
] as [$call, $refusal, $status]) {
    try {
        $call();
        throw new RuntimeException("an answer of {$status} was taken");
    } catch (ClientError $error) {
        holds($error->refusal === $refusal && $error->status === $status, "the error of {$status} said {$error->status}");
    }
}
holds(Refusal::NoteShipped->value === 'NOTE_SHIPPED', 'the refusal of NOTE_SHIPPED is named otherwise');

$unheld = new Fake([[204, '']]);
(new Client($unheld))->archiveNote('a');
holds(!isset($unheld->sent[0][2]['x-token']), 'a client of no credential sent one');

// The places a `422` names are read from its problem, and none from a body
// that names them otherwise or not at all.
$places = '{"status":422,"errors":[{"pointer":"/text","reason":"minLength","more":1}],"errors_cut":true}';
holds(
    (new ClientError(422, $places, 'off'))->invalid() === ['errors' => [['pointer' => '/text', 'reason' => 'minLength']], 'cut' => true],
    'the places of a 422 read',
);
holds(
    (new ClientError(422, '{"errors":[],"errors_cut":false}', 'off'))->invalid() === ['errors' => [], 'cut' => false],
    'no place of a 422 read',
);
foreach (['{"title":"Not Found"}', '', '[]', 'null', '{"errors":[],"errors_cut":0}', '{"errors":[{"pointer":1,"reason":"type"}],"errors_cut":false}', '{"errors":[{"pointer":"/a"}],"errors_cut":false}', '{"errors":[null],"errors_cut":false}', '{"errors":{},"errors_cut":false}', '{"errors_cut":false}'] as $body) {
    holds((new ClientError(422, $body, 'off'))->invalid() === null, 'places read of ' . $body);
}

$streaming = new Fake([[200, "data: {\"text\": \"a\"}\n\n"], [410, '{"code": "NOTE_GONE"}'], [404, '']]);
$streamed = new Client($streaming, 's3cret');
$events = $streamed->followNote('n 1');
holds($events instanceof Events, 'a stream was not handed over');
holds($events->opened->status === 200 && $events->opened->body() === "data: {\"text\": \"a\"}\n\n", 'the stream was not handed over unread');
holds($events->opened->headers() === ['content-type' => 'text/event-stream'], 'the headers of the stream were not handed over');
[$method, $target, $headers, $body] = $streaming->sent[0];
holds([$method, $target, $body] === ['GET', '/notes/n%201/events', null], "the stream was asked for at {$target}");
holds($headers === ['accept' => 'text/event-stream', 'x-token' => 's3cret'], 'the stream was asked for with other headers');
holds($events->read('{"text": "a"}') == new Note('a'), 'an event was not read as its type');
try {
    $events->read('{"text": 3}');
    throw new RuntimeException('an event not of its type was read');
} catch (ClientError $error) {
    holds($error->getMessage() === 'the event is not of its type', $error->getMessage());
}
foreach ([[410, Refusal::NoteGone], [404, null]] as [$status, $refusal]) {
    try {
        $streamed->followNote('n');
        throw new RuntimeException("an answer of {$status} was taken");
    } catch (ClientError $error) {
        holds($error->status === $status && $error->refusal === $refusal, "the error of {$status} said {$error->status}");
    }
}

$filing = new Fake([
    [200, 'a note', ['content-type' => 'text/plain', 'content-disposition' => "attachment; filename=\"plain.txt\"; filename*=UTF-8''n%C3%B6te.txt"]],
    [200, 'a stream', ['content-type' => 'text/plain', 'content-disposition' => 'attachment; filename="plain.txt"']],
    [404, ''],
]);
$filed = new Client($filing, 's3cret');
$download = $filed->exportNote('n');
holds($download == new Download("n\u{f6}te.txt", 'text/plain', 'a note'), 'the file was not read with its name and its content type');
holds($download->__debugInfo() === ['name' => "n\u{f6}te.txt", 'contentType' => 'text/plain', 'bytes' => 6], 'the file is dumped as ' . print_r($download, true));
holds($filing->sent[0][2]['accept'] === '*/*', 'the file was asked for as another media type');
$opened = $filed->downloadNote('n');
holds([$opened->fileName(), $opened->contentType(), $opened->body()] === ['plain.txt', 'text/plain', 'a stream'], 'the streamed file was not handed over with its name');
holds($opened->__debugInfo() === ['status' => 200, 'headers' => ['content-type', 'content-disposition']], 'the streamed file is dumped as ' . print_r($opened, true));
$dumped = (new ClientError(500, 's3cret', 'off'))->__debugInfo();
holds($dumped === ['message' => 'off', 'status' => 500, 'body' => 6, 'refusal' => null], 'an error is dumped as ' . var_export($dumped, true));
holds($download->bytes() === 'a note' && (new ClientError(500, 's3cret', 'off'))->body() === 's3cret', 'what is hidden is not handed over');
foreach ([
    's3cret' => [new ClientError(500, 's3cret', 'off'), new Opened(200, ['x-token' => 's3cret'], 's3cret'), new Download(null, null, 's3cret'), new Client($filing, 's3cret')],
] as $secret => $holders) {
    foreach ($holders as $holder) {
        // The transport of a client keeps what it sent, which is the test's own.
        $parts = array_filter((array) $holder, static fn (mixed $part): bool => !$part instanceof Fake);
        $shown = print_r($parts, true) . json_encode($holder) . ($holder instanceof Client ? '' : print_r($holder, true) . var_export($holder, true));
        holds(!str_contains($shown, $secret), $holder::class . ' is exported as ' . $shown);
    }
}
// What a trace holds of a call whose transport fails, where PHP keeps the arguments.
ini_set('zend.exception_ignore_args', '0');
$failing = new class implements Transport {
    public function send(string $method, string $target, #[\SensitiveParameter] array $headers, #[\SensitiveParameter] ?string $body): array
    {
        holds($headers['x-token'] === 's3cret', 'the credential is not sent');
        throw new LogicException('the service is not reached');
    }
};
try {
    (new Client($failing, 's3cret'))->showNote('n');
    throw new RuntimeException('a failure was taken');
} catch (LogicException $error) {
    holds(!str_contains(print_r($error->getTrace(), true), 's3cret'), 'a trace holds the credential');
}
try {
    $filed->exportNote('n');
    throw new RuntimeException('an answer of 404 was taken');
} catch (ClientError $error) {
    holds($error->status === 404, "the error of 404 said {$error->status}");
}

// The name of a file is the one `filename*` gives in UTF-8, and the one
// `filename` gives where that is in another charset or is not escaped as one.
foreach ([
    ["attachment; filename*=latin-1''x.txt; filename=bare.txt", 'bare.txt'],
    ["attachment; filename*=UTF-8''%FF.txt", null],
    ["attachment; filename*=UTF-8''%F", null],
    ["attachment; filename*=UTF-8''100%; filename=kept.txt", 'kept.txt'],
    ["attachment; filename*=UTF-8''%+5.txt; filename=kept.txt", 'kept.txt'],
    [null, null],
] as [$disposition, $name]) {
    $named = new Fake([[200, 'a note', $disposition === null ? [] : ['Content-Disposition' => $disposition]]]);
    $read = (new Client($named, 's3cret'))->exportNote('n')->name;
    holds($read === $name, 'the file of ' . var_export($disposition, true) . ' was named ' . var_export($read, true));
}

$listing = new Fake([
    [200, '[{"text": "a"}, {"text": "b"}]'],
    [200, '[]'],
    [200, '{"text": "a"}'],
    [200, '[{"text": "a"}, {"text": 3}]'],
    [200, '[{"text": "kept"}]'],
    [202, ''],
]);
$listed = new Client($listing, 's3cret');
holds($listed->listNotes() == [new Note('a'), new Note('b')], 'the list of notes was not read as its type');
holds(array_slice($listing->sent[0], 0, 2) === ['GET', '/notebook'], 'the list was asked for at ' . $listing->sent[0][1]);
holds($listing->sent[0][2]['accept'] === 'application/json', 'the list was asked for as another media type');
holds($listed->listNotes() === [], 'a list of no notes was not read as one');
foreach (['one note', 'a list that holds what is no note'] as $what) {
    try {
        $listed->listNotes();
        throw new RuntimeException("{$what} was read as a list of notes");
    } catch (ClientError $error) {
        holds($error->getMessage() === 'the answer is not of its type', $error->getMessage());
    }
}
$replaced = $listed->replaceNotes([new NewNote('x'), new NewNote('y')]);
holds(array_slice($listing->sent[4], 0, 2) === ['PUT', '/notebook'], 'the list was sent to ' . $listing->sent[4][1]);
holds($listing->sent[4][3] === '[{"text":"x"},{"text":"y"}]', 'the list was sent as ' . $listing->sent[4][3]);
holds($replaced['status'] === 200 && $replaced['body'] == [new Note('kept')], 'the list answered on 200 was not read');
holds($listed->replaceNotes([]) === ['status' => 202, 'body' => null], 'the answer of 202 was not read as nothing');
holds($listing->sent[5][3] === '[]', 'a list of nothing was sent as ' . $listing->sent[5][3]);
foreach ([[new NewNote('x'), new Note('y')], ['first' => new NewNote('x')]] as $unfit) {
    try {
        $listed->replaceNotes($unfit);
        throw new RuntimeException('a body that is no list of its type was sent');
    } catch (TypeError $error) {
        holds($error->getMessage() === 'the body is not a list of its type', $error->getMessage());
    }
}
holds(count($listing->sent) === 6, 'a body that is no list of its type was sent');

$picturing = new Fake([[200, "\x89PNG", ['content-type' => 'image/png']]]);
$picture = (new Client($picturing, 's3cret'))->showPicture('n 1');
holds($picture == new Download(null, 'image/png', "\x89PNG"), 'the picture was not read with its content type');
holds(array_slice($picturing->sent[0], 0, 2) === ['GET', '/notes/n%201/picture'], 'the picture was asked for at ' . $picturing->sent[0][1]);
holds($picturing->sent[0][2]['accept'] === 'image/png', 'the picture was asked for as ' . $picturing->sent[0][2]['accept']);
holds(($picturing->sent[0][2]['x-token'] ?? '') === 's3cret', 'the picture was asked for with no credential');

$keyed = new Fake([[503, ''], [204, ''], [201, '{"text": "copy"}'], [201, '{"text": "copy"}']]);
$keying = new Client($keyed, 's3cret');
$key = IdempotencyKey::random();
holds(preg_match('/\A[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\z/', $key->value) === 1, 'the key drawn is ' . $key->value);
holds($key->value !== IdempotencyKey::random()->value, 'two keys drawn are one');
try {
    $keying->shipNote('a', $key);
    throw new RuntimeException('an answer of 503 was taken');
} catch (ClientError $error) {
    holds($error->status === 503, "the error of 503 said {$error->status}");
}
$keying->shipNote('a', $key);
$keying->copyNote('a', 'b', $key);
$keying->copyNote('a');
$named = array_map(static fn (array $sent): ?string => $sent[2]['idempotency-key'] ?? null, $keyed->sent);
holds($named === [$key->value, $key->value, $key->value, null], 'the keys sent are ' . var_export($named, true));
holds($keyed->sent[2][1] === '/notes/a/copy?to=b', 'the copy was asked for at ' . $keyed->sent[2][1]);
foreach ($keyed->sent as $sent) {
    holds($sent[2]['x-token'] === 's3cret', 'a request with a key was sent with no credential');
}
foreach (['a', 'a b', '~!', 'a"', str_repeat('k', 255)] as $text) {
    holds((new IdempotencyKey($text))->value === $text, "the key {$text} is not as it was given");
}
foreach (['', ' a', 'a ', '"a', "a\nb", "a\n", "caf\u{e9}", str_repeat('k', 256)] as $text) {
    try {
        new IdempotencyKey($text);
        throw new RuntimeException('a text that is no key was taken: ' . $text);
    } catch (InvalidArgumentException) {
    }
}

// A note archived before is answered with the note that is there,
// and a problem of the same status is an error.
$problem = ['Content-Type' => ' Application/Problem+JSON; charset=utf-8'];
$archiving = new Client(new Fake([
    [200, '{"text": "mine"}', []],
    [409, '{"text": "theirs"}', []],
    [409, '{"code": "NOTE_SHIPPED", "text": "none"}', $problem],
    [409, '{"text": "none"}', $problem],
    [410, '{"text": "none"}', []],
]), 's3cret');
foreach ([[200, 'mine'], [409, 'theirs']] as [$status, $text]) {
    $archived = $archiving->archiveNote('a');
    holds($archived['status'] === $status && $archived['body']->text === $text, 'the note archived read ' . var_export($archived, true));
}
foreach ([[409, Refusal::NoteShipped], [409, null], [410, null]] as [$status, $refusal]) {
    try {
        $archiving->archiveNote('a');
        throw new RuntimeException("an error of {$status} was taken");
    } catch (ClientError $error) {
        holds($error->status === $status && $error->refusal === $refusal, "the error of {$status} said {$error->status}");
    }
}

echo "it conforms\n";
