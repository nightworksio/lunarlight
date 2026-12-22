<?php

// The notes client in PHP, run over a transport that answers as each call below
// says: what it sends, and the types it reads back.

declare(strict_types=1);

use Contract\Client;
use Contract\ClientError;
use Contract\Download;
use Contract\Events;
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
holds($events->opened->status === 200 && $events->opened->body === "data: {\"text\": \"a\"}\n\n", 'the stream was not handed over unread');
holds($events->opened->headers === ['content-type' => 'text/event-stream'], 'the headers of the stream were not handed over');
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
holds($filing->sent[0][2]['accept'] === '*/*', 'the file was asked for as another media type');
$opened = $filed->downloadNote('n');
holds([$opened->fileName(), $opened->contentType(), $opened->body] === ['plain.txt', 'text/plain', 'a stream'], 'the streamed file was not handed over with its name');
try {
    $filed->exportNote('n');
    throw new RuntimeException('an answer of 404 was taken');
} catch (ClientError $error) {
    holds($error->status === 404, "the error of 404 said {$error->status}");
}

echo "it conforms\n";
