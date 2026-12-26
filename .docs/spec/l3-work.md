# Lunarlight — specification, L3 edges that carry an application's work

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the edges an
application's own work runs over; the others are in [L3 edges](l3.md) and
[L3 edges that keep data](l3-storage.md). [Moth](moth.md) joins each to
an application, and a program takes each with no crate of Moth, as
[Moth's engines](moth-engines.md) says.

## L3 `lunarlight-queue` (Rust only)

- A queue of messages of an application's own type. A message is written as
  JSON through `json` and read back, sent under an id through the `Sender`
  port, and handed to its queue's handler with that id and the number of
  its try.
- The handler answers that the work was done, or a `Failure` of `pace`'s:
  that it failed in a way that may pass, naming its wait or not, or that it
  never will. A handler whose work was a request answers as `pace` decides
  whether that request would be sent again.
- `Queues` holds a consumer for each queue by its name, a name taken once.
  Whatever is handed a delivery hands it on with the name of its queue, and
  does what the `Verdict` says: lets the message go, delivers it again
  after a wait, or sets it aside.
- A message that failed in a way that may pass is tried again after
  `backoff`'s doubling wait, spread at random, or after the wait it named.
  A queue tries each message five times, half a minute apart at first,
  unless it says otherwise.
- A message is set aside after its last try, and at once where it never
  will pass, cannot be read as its queue's message, or names a wait longer
  than its queue waits. It keeps the reason.
- A message is delivered at least once. Its id names the work and not the
  sending: a message sent twice under one id is handled once, by the table
  where the queue is one, and through a mark `Once` keeps in a store's `Kv`
  where the queue cannot tell.
- Each mark is listed under the day it was written as well, so that the
  marks older than a queue keeps a message are let go of a day at a time,
  and never read all at once. A mark dated by a clock that is behind moves
  back the first day not yet let go of, so every mark is let go of in the
  end.
- `SqlQueue` is a queue in the table `lunarlight_queue` of a store's `Sql`.
  A consumer claims a batch of the messages that are due, each for a while,
  in one statement that holds it to messages still due, so that two
  consumers never take one message. A message whose consumer stopped is due
  again once that while is over, its try counted, and a consumer writes
  what came of a message only where its claim still holds.
- Messages are claimed in the order they are due and handed over in the
  order they were sent, but two consumers handle their batches at once, so
  the table is not first in, first out.
- Nothing prints a message. `testkit`'s `FakeSender` keeps what it is sent.
