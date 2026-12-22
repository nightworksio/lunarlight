//! The files a PHP client of an operation that streams its answer
//! writes beside its client, each after its namespace.

/// `Streams.php`, after its namespace.
pub(super) const STREAMS: &str = r"/** A transport that also hands over the body of an answer unread, for an operation that streams it. */
interface Streams extends Transport
{
    /**
     * Sends a request to the service, as `send` does, and answers its
     * status, its headers, each by its name in lower case, and its body:
     * unread where the status is a success, and its text read whole
     * otherwise.
     *
     * @param array<string, string> $headers
     * @return array{int, array<string, string>, mixed}
     */
    public function open(string $method, string $target, array $headers, ?string $body): array;
}";

/// `Opened.php`, after its namespace.
pub(super) const OPENED: &str = r"/** An answer whose body the transport hands over unread, as it streams it. */
final class Opened
{
    /**
     * @param int $status Its status, a success.
     * @param array<string, string> $headers Each of its headers, by its name in lower case.
     * @param mixed $body Its body, as the transport streams it.
     */
    public function __construct(
        public readonly int $status,
        public readonly array $headers,
        public readonly mixed $body,
    ) {
    }
}";

/// `Events.php`, after its namespace.
pub(super) const EVENTS: &str = r"/**
 * A stream of server-sent events, each one's data JSON of `E`, handed over
 * unread: how heartbeats and resuming are read is the caller's own.
 *
 * @template E
 */
final class Events
{
    /** @param \Closure(string): E $reader */
    public function __construct(
        public readonly Opened $opened,
        private readonly \Closure $reader,
    ) {
    }

    /**
     * The data of one event, read as JSON of its type.
     *
     * @return E
     * @throws ClientError where it is not JSON of its type.
     */
    public function read(string $data): mixed
    {
        return ($this->reader)($data);
    }
}";
