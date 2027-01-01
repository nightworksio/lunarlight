# Lunarlight — specification, L3 edges that keep data

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the edges a program
keeps what it stores through: SQL, keys and values, and leases, and files
and the objects they are kept as; the others are in [L3 edges](l3.md).

## L3 `lunarlight-store` (Rust only)

- The ports a project keeps its state behind: `Kv`, whose versionstamps make a
  write conditional on what was read, and `Sql`, with parameters and answers.
  An answer of rows names its columns as the database reports them, in the
  order of a row's values, and two of one name twice. A database that hands
  a row over by its names, as D1 does, names none where no row was returned
  and hands over one column of each name.
  A migration runner over `Sql`, and `SqlKv`, a `Kv` kept in a table of any
  `Sql`. No other tables: those belong to the application. Every `Sql`
  refuses a statement that begins or ends a transaction, before any runs:
  the store begins and ends each itself, and one that ended it early would
  keep what came before it however the rest went. `Kv`'s `keys` answers
  the keys its `list` would, in the same order, without their values: a
  store that reads its keys apart from them, as a branch reads one tree,
  does so, and every other drops the values of its list.
- `Kv`'s `one_wins` says whether it is known that of several writers that
  expect the same, one wins. Every store says so but `store-fastly-kv`, whose
  host does not promise it, and `Sealed` and `Pieced` say what the store
  beneath them does. A queue whose messages are claimed asks it as it is made.
- `Kv`'s `write_together` makes a batch of `Write`s, sets and deletes
  each held to the versionstamp it read, all or none, and answers
  `Together`: each set's new versionstamp, or the first write whose key
  had moved. A `Write::Check` writes nothing and holds the batch to a
  key it only read, at a versionstamp or absent: of two batches that
  each write what the other checks, one is written. A key is named once
  in a batch. `together` says how many writes a store makes in one step
  of its host's, and is none where the host has no such step: that store
  refuses every batch, and none writes one in turn. `MemoryKv` makes a
  batch under its lock, and `SqlKv` in one transaction whose every write
  fails where its key moved, and which holds a key that is checked as it
  holds one it writes. `DynamoDb` makes up to 100 in one
  `TransactWriteItems` once it is told the table is in one region, as a
  table with multi-Region strong consistency refuses transactions.
  `DenoKv` makes up to 100 in one atomic operation, and reads each key
  after a failed check to name the one that moved. `Sealed` and `Pieced`
  say what the store beneath them does; Spin's store and a forge's
  branch write nothing together.
- `Kv` names `MOST_KEY_BYTES`, 512, the longest key every store keeps, its
  parts' bytes and one for each part, and a store's `most_key` and
  `most_value` say its own bounds: `MOST_KEY_BYTES` on every store but
  `Pieced`, 28 bytes less, and Fastly's, 341, and the largest value as its database or host
  documents it. Every store refuses a key or a value past them before it is
  asked, in a batch as alone, through `key_held` and `value_held`, in one sentence and as
  `refused`, and a value's bound before its versionstamp is looked at. The
  `Sql` port's `most_bytes` says the most bytes of a row, which `SqlKv`
  draws its value's bound from. `kv_conformance` holds each store at both
  bounds and one past them.
- `MemoryKv` is a `Kv` in the process's memory, for a program with no store. A
  stop empties it, and a write past its bytes, 64 MiB unless told, is not made.
- `Kv`'s `page` answers at most a `PageSize` of the keys under a prefix,
  one to 1000 and refused as a `NoPage` outside that, with the `Cursor` the
  next page is asked with, or none where the listing is done. The order is
  each store's own: a key that stays under the prefix is answered once, and
  one made or deleted between two pages once or not at all. A page may
  hold fewer keys than asked, and none, while it has a cursor. A cursor
  stands after a key under its prefix, is refused under another prefix,
  prints as a marker, and is written by `expose` as the `names` of its
  prefix and its key with a `.` between them, which `read` reads back. The
  port cuts a page from `keys`, in the order of the keys' parts; `SqlKv`
  reads the names after the cursor's, one more than the page holds, and
  `Sealed` and `Pieced` hand on the page of the store beneath. `list` and
  `keys` stay beside it, for what is known to be small.
- **How each backend pages.** The key a cursor stands after is all any of
  them goes on from, and none keeps a token of its host's. DynamoDB is asked
  one query, or one scan of the whole table, of as many items as the page
  holds, begun after that key: its order is that of the sort keys, and of a
  scan its own. It stops at its limit with nothing left as well, so the last
  page may hold no key. Deno KV is asked for the keys from the first there
  can be after the cursor's, one more than the page holds, in the order of
  the keys' parts.
- Spin and Fastly KV promise no order of their names, so `store-spin` and
  `store-fastly-kv` list the names, cut the page from them in the order of
  the keys' parts, and read the cells or the items of the page's own keys
  alone. Spin keeps the cell of a deleted key for ever, so it is passed over
  and a page is full while keys are left; on Fastly, which keeps one for a
  day, it takes its place on the page and is left out.
- A forge answers a tree whole, so `store-forge` cuts a page from it.
  `testkit`'s `reads_a_page_alone` holds every other of these to what a page
  may read, by what a fake counts.
- `Current` is the promise that a read sees every write answered before it. It
  has no method: an adapter has it where its store promises as much by its
  own documentation, or is known to do so by its source, and a wrapper where
  what it wraps has it. `CurrentKv` keeps such a store as one type and
  `CurrentSql` such a database, and neither `dyn DynKv` nor `dyn DynSql` is
  ever `Current`.
- `Fleeting` is the promise that nothing of a store outlives its process, which
  `MemoryKv` has, and a wrapper of it. What keeps an answer that says `no-store`
  asks for it.
- **Who asks for it.** What acts on what it read asks for `Kv + Current`:
  `signin`, `workflow`, and `queue`'s `Once` and `KvQueue::new`. `Lease`,
  `Limiter` and `Once` here do not, as each is decided by a conditional write,
  which a store that lags refuses where the value moved. A limit that fails
  open lets through what comes while the reads are old. `cache` does not ask
  either, and may serve a value that was forgotten for as long as the store
  lags.
- **Who has it.** SQLite, Postgres, D1, a Durable Object, Spin's three, Deno KV,
  DynamoDB and `MemoryKv`. Over Postgres a standby is refused as `standby`,
  natively as a connection is made and in Spin before each transaction; D1
  refuses a session of its Sessions API. Fastly KV and a branch on a forge are
  not `Current`.
- `scan` reads a text of SQL as a `Dialect` reads it, for every caller
  that cuts one or checks one: where each statement ends, with a body of
  statements, a trigger's of SQLite's or a function's or a procedure's
  of Postgres's begun `BEGIN ATOMIC`, held whole, and where it names a
  parameter, `$n` in both and `?n` in SQLite's. A string, an `E'…'`
  string of Postgres's, whose backslash takes the character after it, a
  quoted name, a comment, nested in Postgres's, and a body between
  dollar quotes, in Postgres's, are text that ends nothing and names
  none, and a quote or a comment not closed runs to the end of the text.
  A parameter of SQLite's begun by `$`, `@`, `:` or `#` is read as
  SQLite reads it, a name with `::` in it and a `(` part to the first
  `)` included, so a quote or an end in that part is the parameter's.
  `numbered` writes each `$n` as a dialect numbers its parameters, so
  one text serves both. SQLite's check of one statement and Postgres's
  count of parameters read each statement through it.
- A `StoreError` says which side failed and why, in words that print
  anywhere: the store could not be reached (`unavailable`), it refused
  (`refused`), the address it was given could not be read
  (`unaddressed`), the server that answered follows another and may answer
  what was there before (`standby`), or what stands where it keeps a value is
  not one it wrote (`foreign`), which a caller passes over and goes on from. An
  address may hold a login, so that error quotes none
  of it, and a caller words it by its kind. What the database's driver
  said is kept beside them for a
  caller that words the error itself: structured, as a `Said` (the
  message; Postgres's severity, SQLSTATE, detail, hint and constraint;
  SQLite's result code, and the statement and offset it could not read; a
  column the store would not read for what it held, by its place, its
  name and its kind), where the message, the detail and the hint, which
  may quote a value, are `Secret`s; and as the error's `source`, where an
  adapter puts only an error whose words quote no value. An error that
  came after a connection closed keeps why it closed beside it, as a
  `Closing`, given by `with_closing` and read by `closing`: what was said
  as it closed, as a `Said` too, or that nothing was, `Silent`, with how
  long was waited. It tells the closing apart from the side the error
  failed on, which is the new connection's. Postgres waits for any answer
  as long as its statement timeout and its connect timeout together, or
  as long as an answer bound the caller sets, and never without a bound.
  Each of the three is a `Timeout`, `clock`'s held by a type of its own
  to `Timeout::MOST`, 2³¹ − 1 milliseconds, and one of no time, or
  longer, is refused as `clock`'s `NoTimeout`, which names that ceiling,
  where it is made, and `problem` explains it behind its `clock` feature: the
  server reads a statement timeout of zero as none and refuses the login
  of one longer, and a connection or an answer given no time is given up
  before the server says anything. The statement timeout is told to the
  server in whole milliseconds, rounded up, and the server cancels a
  statement at it either way. A connection that says
  nothing for that long is closed there, and so is an idle one whose check
  is not answered within its connect timeout. Why either closed says so in
  words, naming the bound, with nothing kept as said, and as a `Silent`
  closing of that time. Every other store keeps no closing. Postgres reads
  `int2`, `int4` and `int8` as integers, `text`, `varchar`, `bpchar` and
  `name` as text and `bytea` as bytes; held to integers and text, it reads
  `int4`, `int8`, `text` and `varchar` alone. A column of any other type
  is refused as `Unreadable::Type`, named in `Said`, as its rows are read,
  so its transaction is rolled back and keeps nothing.
  Postgres tells a server's error by its SQLSTATE and its constraint
  (`error 57P01`), unless `Options::quoting` is `Quoting::Messages`: then
  an error of a class whose messages name no row's data, 08, 28, 53 or
  57, or the code 3D000, is told by the server's message with the code
  after it in parentheses (`terminating connection due to administrator
  command (error 57P01)`), never with its detail or its hint, and any
  other by its code.
- `Records` keeps typed values in a `Kv`: a change is written at the
  versionstamp it read, and tried again at once, as often as `Attempts`
  says, where another writer came first. Nothing waits (that is
  `pace`'s), so a record many writers change at once fails as
  `Contended`. A write the store did not answer is read back, and made
  again where the key is at the versionstamp it was made at. Anything
  else fails as `Unsettled`: the write may lie beneath another writer's,
  and a value that is the one sent may be another's, as two that count
  write alike. So is a change that, asked for again, leaves the record:
  the first write may still land. So a change is made once or not at
  all. A `Limiter` counts such a request again and gives nothing back
  twice, which errs on the side of the limit.
- `Records`' `update_together` does the same for `Several` records, each an
  `At` of a type of its own: each is read with its versionstamp, one
  function decides on all of them, and all are written in one batch or none.
  Each is held to what was read, one that is left or was not there by a
  `Write::Check`, so a decision to leave them all is held too. Nothing of
  it is tried over a store whose `together` is less than the records, or
  with two at one key: that is refused before any is read.
- A list, a `Vec` or a slice, is `Several` too, of one shape and any length,
  and nests with the pairs and triples. It is held to `together` by every
  record of it, and its places are counted through as a tuple's are. A list
  of changes of another length is refused as `Unmatched` and not tried again.
  A list of none asks for the change once, and nothing of the store.
- After a batch the store did not answer, the records are read back, and it
  is made again only where each is as it was and the batch replaces or
  removes one that was there, as then one of the two lands at most.
  Anything else is `Unsettled`. `RecordError::place` says which record
  could not be read or written, by its place and never by its key.
- `Lease` (the `lease` feature, off by default) is a lock held for a
  while at one key of a `Kv`, for work that outlives a process, written
  only through its conditional write, so of the runners that ask at once
  one holds it. It holds until a time it names, judged by each runner's
  `Clock`, and a lease past its time is taken over only while it is still
  the one found past its time. The caller gives its lifetime; there is no
  default and no maximum. A holder renews it while more of its lifetime is
  left than a renewal takes, and stops where a renewal is refused or its
  own clock passes the lease's end. A lease taken over past its time counts
  the lapse, a renewal keeps the count and a release ends it, so the runner
  that takes up the work knows how many holders in a row stopped in it,
  goes on from what the work kept, and sets aside work that lapsed as
  often as it allows. `Leases` keeps the leases of one kind of work under a
  prefix, each at the prefix and the work's name, and lists those past
  their time as `Lapsed`, for a runner that looks for work to take up.
- `Limiter` (the `limit` feature, off by default) holds requests coming in
  to a chain of `Limit`s, each a name and a `Mode`: a `backoff` `Rate` or a
  fixed `Window`, so many requests in each window of a set length, the
  windows starting at whole multiples of it since 1970, or at a subject's
  first request after its last window ended (`Starts::AtFirst`). The step
  is public and pure, `Tally::take(window, now, cost)` over a `Tally` the
  caller keeps, which counts what goes, marks a window's first refusal and
  otherwise leaves the tally as it was, so a caller that keeps a window in
  a record of its own writes it with compare-and-set only where it
  changed. A limit is held by
  a subject for each: an address, an account, a key. Each subject's bucket
  is `backoff`'s `Bucket`, and its window a tally kept as
  `{ "start_ms", "count", "refused" }`, kept at the limiter's prefix, the
  limit's name and the subject, and changed only through the conditional
  write, so of the isolates that take a bucket's or window's last request
  at once one is let through. The clock is read once a request. A request
  goes where every limit lets it; the first that refuses it ends the
  chain, the limits after it are only read, and what the limits before it
  took is given back, a window's only while that window lasts, so a
  refused request costs nothing. The `Verdict` names the limit that
  decided, by its place: the one with the fewest left where it went, the
  one with the longest wait where it was refused. Where that is a window,
  its refusal is marked through the conditional write, and the one
  isolate whose mark is written is told it is the window's `first`, so a
  caller logs once a window; a mark the store fails is not first, and
  leaves the next refusal to be. `sweep` removes a limit's buckets that are
  full, or windows that ended, only while still so, and `sweep_subject` one
  subject's. A store that
  fails fails the request and gives back what was taken; whether to let a
  request through then is the caller's.
- `Once` (the `once` feature, off by default) has work that is asked for
  twice done once. `begin` takes who asks, the key they name the attempt by
  and the parts of the request, and answers what became of it, a `Begun`:
  `First` with a `Claim`, for the one that does the work; `Answered` with the
  answer it had; `Unkept` where that is not given again; `Busy` with how long
  to wait; `Unsettled` where nobody can tell; `Other` where the key named
  another request.

  `settle` says what became of a claim's work, a `Done`: `Answered`,
  `Unkept`, `Unsettled`, `Undone`, which frees the key, or `Broke`, which frees
  it once whoever waits was told. A claim that
  is dropped, by a crash or a cancelled request, leaves its key held until
  its end, a day unless `keeping` says otherwise, so work is never done
  twice while its key is kept. `OnceBounds::freeing` has one this process dropped
  free its key, as `Broke` does. `working`, a minute, only says how long
  whoever asks again is told to wait.

  Work that runs keeps its key past its end: for its process while the claim is
  held, and for every other where `renew` is called each `renewed_within`.
  `begin_after` asks for one that waited for the work `Busy` named, and is told
  `Broke` where that broke off, whoever took it up since. `OnceBounds::attempts`
  bounds the keys of one caller: those that ended make room, then those answered
  longest ago, and never one that is under way, not known, or another caller's;
  where there is none, `Full`.

  One value is kept at the prefix, the SHA-256 of the caller, and that of the
  caller and the key,
  each framed with its length: the attempt, sixteen bytes drawn; the SHA-256
  of the request's parts; when it began; the end; the attempt that broke off before
  it; and the state with the answer, of at most
  `most` bytes, 60,000.

  It is written through the conditional write alone,
  so of the callers that ask at once one is `First`, and an attempt whose
  write the store took and did not answer knows its own. A value that is
  none of these is refused and never replaced. `sweep` removes the keys past
  their end, a page at a time.
- A sweep of any kind answers the one `Swept`: how many keys it removed,
  how many hold what it did not write and were left alone (`foreign`),
  and the cursor of the next page. `Once`, `remote::KvSeen`, `cache` and
  `signin` each answer it, so a job that sweeps several reads each alike.
- `SqlKv` is a `Kv` kept in one table, `lunarlight_kv`, of any `Sql`: the
  name of the store a row belongs to, the name of its key, its value, and
  its versionstamp as an epoch and a version. Stores share the table by
  their names, which are bound to each statement as values and are never
  part of one. A key is named as `names` names it, so the keys under a
  prefix are the names between the prefix's and that name with a
  character after it that no name holds, compared byte by byte, which
  Postgres's columns are made to do. A key is made at an epoch the
  database draws, sixteen random bytes in SQLite and a random UUID's 32
  hexadecimal digits (122 random bits) in Postgres, and each replacement
  counts its version up, so a key deleted and made again never takes an
  earlier versionstamp back. A write and a delete are conditional in their
  `WHERE`, and the count of the rows changed says whether they were.
  `lay_out` makes the table through `migrate`, under the history
  `lunarlight-kv`. So every SQL backend is a key-value backend as well,
  and holds a lease and limits on requests coming in.
- `Sealed` (the `seal` feature, off by default) is a `Kv` whose values are
  sealed through `crypto`'s `Sealer` and bound to their key, each part as
  its length in eight big-endian bytes and its UTF-8. Under another key,
  sealed otherwise or changed, a value does not open, and reads as a
  refusal. Keys are not sealed.
- `Pieced` (the `pieces` feature, off by default) is a `Kv` over another
  whose values are small, as an edge store's. A value shorter than a piece
  is its head alone, at its key with the part `0` after it; a longer one is
  cut into pieces of at most the caller's size, at its key with a
  generation drawn through `rand`'s `Random` and the piece's number from 1
  after it, and its head names the generation and the count. A write
  writes its pieces first and then swaps the head at the versionstamp it
  was given, so it is taken whole or not at all, and the versionstamp is
  the head's. The pieces of a value replaced or deleted, and of a write
  not taken, are deleted after; a piece left by a writer that stopped is
  read by nothing. A value is kept in at most as many pieces as the caller
  says, and a longer one is refused before anything is written. A piece
  gone while its head stays is refused, and so is a head the store did not
  write.
- One adapter crate per backend, `lunarlight-store-<backend>`: SQLite,
  Postgres, D1, Durable Objects, Spin's SQLite and a Postgres server Spin
  reaches for `Sql`; Deno KV,
  Fastly KV, DynamoDB, Spin's key-value store and a branch on GitHub,
  GitLab or Forgejo for `Kv`. Those behind a JavaScript binding are written with
  `lunarlight-store-js`, so they answer as the native ones do, and those
  over one database with `lunarlight-store-sqlite-dialect` or
  `lunarlight-store-postgres-dialect`, so the ports hold nothing of one
  database.
  `store-sqlite`'s file is its owner's alone: one that is made is made so,
  and on Unix one that is there, with the log and journal beside it, has
  group and others taken off as it is opened.
  `store-durable-object` serves the code in an object, and a Worker through
  a stub of the object made in each transaction, as a stub made in one
  request cannot be used in another: the object's class hands what its
  method was given to `DurableObject::answer`, which runs the statements in
  its storage as one transaction and sends back the answers, or the error
  in its parts, which the Worker makes again as the object made it. A call
  that is not answered, or answered with what is no answer, is a store
  that could not be reached.
  A rollout has the two run two versions, so each reads what crosses from
  the other's: what may be added to it, and that nothing is taken away, is
  in the crate's docs.
  `store-d1` and `store-durable-object` pass the suites inside workerd,
  and in Node over the binding made of Node's own SQLite.
  Fastly KV is in a workspace of its own, `standalone/`, because its
  library brings second versions of crates, and its protection against lost
  updates is Fastly's promise, not proven here. A deleted key is kept
  there as an empty item, a day unless `remembering` says otherwise, so
  that a write that read it before it was deleted fails. `laid_out` reads
  and writes a store another program writes, in its layout: an item named
  by its key's parts joined with a character that is neither `%` nor a
  hexadecimal digit, the generation Fastly gives each write
  as the versionstamp, read back and answered only where the value read
  back is the one written, and its own text as the tombstone. A store
  whose versionstamps are generations is made with no `Random`, as a
  generation draws nothing, and takes no layout whose versionstamps are
  drawn. Every error names the store. A store that names an item by one text (Fastly KV in
  its own layout, Spin) names it by `store`'s `names`: each part closed
  by `~`, with any byte but a letter, a digit and `-` as `_` and two
  lower-case hexadecimal digits. In either coding a name is a key only
  where writing that key gives the name back, so an item another program
  named otherwise is listed under no key. DynamoDB's table is laid out as
  the crate says, and every expression names its attributes through
  placeholders. Its store is made by `one_region_or_mrsc` alone: every host
  reaches the table in one region, or it is a global table with multi-Region
  strong consistency. A global table whose regions lag checks a write in each
  region alone, so two writers come first and it is no `Kv`. A table over
  plain HTTP in a private network is reached by `DynamoDb::in_private_network`
  alone, and each request is signed with what `aws`'s `Provide` answers as
  it is sent.
  One given the process's nonce
  (`DynamoDb::with_nonce`) draws nothing: each versionstamp is the nonce,
  a `-` and how many had been made from it in the process before, which
  the stores of one process given one nonce count together. No other
  process that writes the table is ever given that nonce, and a drawn
  versionstamp holds no `-`, so none is ever one of them. Over Spin's built-in store
  a write is a swap of an eight-byte cell the host's count makes, so making
  a key has one winner too (proven in Spin 4.4.0, which CI pins); `store-spin`
  claims that store alone, and a deleted key keeps its cell. Its `sweep`,
  on the application's schedule, deletes a row of a value no cell named at
  two sweeps in a row, so a write stopped between its row and its cell
  leaves nothing for good, and one still in flight loses nothing. Over Spin's
  SQLite each transaction is a connection of its own, which waits as long
  as the caller says, keeps foreign keys and takes the write lock as it
  begins, and each statement is held to being one before any runs. The
  host hands over SQLite's message without its code, so an error is told
  by SQLite's words alone: a failure that may work later is unavailable, a
  constraint of the table is told without what follows its words, which a
  trigger could have written, what quotes the statement's own text is told
  whole, and any other is refused in the store's own words, with all that
  was said kept in its `Said`. `store-sqlite-dialect` holds those words
  beside each code, and the statement check, for every backend over SQLite.
  Over a Postgres server Spin reaches, through `spin:postgres@4.1.0`, which
  Spin 4.4.0 has, each transaction is a connection of the host's pool of
  its own, begun with a `ROLLBACK` of what another left on it, and each
  statement is held to as many values as its text has parameters before
  any runs. An error is told by its SQLSTATE, with the server's message
  where `SpinPostgresSql::quoting` asks for it, and values are read as
  `store-postgres` tells and reads them; an integer is bound as an `int8`
  and text as `text`, so a statement casts a parameter Postgres would read
  as another type. An address that names no `sslmode`, or `prefer`, is
  held to TLS. `SpinPostgres::within(connect, statement)` writes the two
  timeouts into the address as a caller would, `connect_timeout` in whole
  seconds and `options=-c statement_timeout=…` in whole milliseconds, each
  rounded up and held to `store-postgres-dialect`'s `MOST_TIMEOUT`, which
  `store-postgres`'s `Timeout::MOST` is too, and which
  `MOST_TIMEOUT_SIGNED` writes as a `jiff::SignedDuration` for a
  caller that holds its deadlines as times; what the address sets itself
  wins, its own `options` kept after the statement timeout.
  `store-postgres-dialect` holds the classes of SQLSTATE that may work later, the
  words an error is told by with what the server said, and with the
  server's message before them where a backend is asked to and the message
  names no row's data (`Quoting`, `QUOTED`), the count of a statement's
  parameters and the refusal of a column no value holds, for every backend
  over Postgres.
- A backend gives every write a versionstamp no other value of that key has
  had, and keeps a value until it is deleted. A git branch is a backend for
  a key-value port only where each stored file carries a write stamp no
  earlier value of it had, and compare-and-set compares that stamp, not the
  blob sha: a blob sha is the hash of the content, so a value written back
  as it was would compare equal to a write it never saw. A CI cache does not
  keep a value until it is deleted: it evicts what it chooses, so it is no
  backend.
- `store-forge` keeps a `Kv` in one branch through `forge`'s requests,
  sent by any `Http`. Each part of a key is a directory, written with `_`
  before it and every byte but a lower-case letter, a digit, `-` and `_`
  escaped, and the value is the file `value` in the last one, so a key and
  a longer one under it never need one path. The file holds 32
  hexadecimal digits of a write stamp drawn for that write, a line feed,
  and the value. A part written in more than 255 bytes goes on in a
  directory below, whose name starts with `-`, no escaped byte in two
  names, and a key whose path is past `forge`'s `MOST_FILE_PATH` is
  refused on every forge alike. A write reads the file, compares its stamp, and writes it
  naming the revision it read, which the forge compares: the blob sha on
  GitHub and Forgejo, the last commit that changed it on GitLab. GitLab
  checks that revision apart from the commit it makes, so there each value
  is kept beside the file `stamp-` and its stamp, and a write deletes the
  mark of the stamp it read and makes its own in its commit: Gitaly makes
  the commit on the branch's head and refuses one that deletes a file not
  there, so of two writes that read one stamp one alone is taken. Where the
  forge refuses it and the file still holds what was expected, as GitHub
  does when the branch moved on by another commit, the write is tried
  again, five times in all. GitHub may answer a read of the branch as it
  was before a write it took, so on GitHub the store keeps, for each path it
  wrote (at most 1024), the commit of its last write and the revisions the
  path had before (at most 16): a read or a tree of the branch that answers
  one of those reads the path at that commit, and anything else makes it
  read at the branch again, as a write that made no commit does. The
  branch is read before the store's first write and after each refusal,
  and a write on no branch is refused, unless the store was given the
  first commit of its branch (`making_branch`): then the write makes the
  branch with `forge`'s `create_orphan_branch`, and one refused as
  `conflict`, as another store made it first, goes on where the branch
  is read there and is unavailable where it is not yet. A list reads the
  prefix's tree, and
  is refused where the tree is not read whole, then the values: through
  GitHub's and GitLab's GraphQL APIs a hundred blobs a query, each as its
  text, and through the REST API each file the query does not answer whole
  as text, and every file on Forgejo, which has no GraphQL API, on a GitLab
  project named by its number, or where the query is refused. `keys` reads
  the tree alone, for a caller that wants no value, and `parts` the parts
  that come next after a prefix, by the listing of one directory. What
  stands at a key's path and is no file with a stamp, or is longer than an
  answer is read within, is `foreign`: `get`
  and a write refuse it, a list, which has nowhere to name it, is refused
  whole, and `listing` answers every value beside it and names its key.
  `message_for` makes each write's commit message of its key.
- `store-forge` refuses a value it could not read back before it asks
  anything: one whose file, in base64 with its path and its members beside
  it, is past `Limits::most_answer`. So the store's own value is never taken
  for another's by its length. A write on no branch is `refused`, and came
  from `NoBranch`, which a caller that makes the branch tells it by, and so
  is one of a store that makes its branch where the forge makes none.
- `store_error` is a refusal of the forge as the store's: what may pass is
  `unavailable` and the rest `refused`, with the forge's error kept as the
  source. It is public, for an application that asks the forge beside its
  store.
- GitLab and Forgejo list a tree page by page, so `store-forge` lists one
  there at the commit the branch is at, and no write between two pages
  hides a key. It lists by `forge`'s `confirmed_tree`, so a store Forgejo
  did not read is refused and never taken for an empty one.
- `store-forge` writes many values in as few commits of at most `forge`'s
  `MOST_CHANGED` files as it takes, a value being one file, and two on
  GitLab with its mark. `import` writes each whose key holds none.
  `moving` takes values an application kept in files of its own form, and
  makes each in the commit that removes its old files, each of those
  compared with the revision it was read at, so no commit parts a value
  from its old files: a move stopped between two commits leaves each value
  moved or as it was, and run again it finishes. Where the key holds the
  same value, the old files that still stand are removed; where it holds
  another, neither is touched and the answer is `Moved::Other`. GitLab
  compares an old file's revision apart from its commit, so there a write
  over one that lands between the two is in the history alone.
  `creating` adds one value's files to a caller's own change. Both read the
  tree below the parts all their keys begin with, and no more of the store.
- On GitHub such a commit is made through the GraphQL API, in two requests
  whatever its files, and through the REST API where the token may not use
  that. One refused is made once more from the store's own last commit, as
  the branch may still be answered without it, and every path made so is
  remembered, past 1024 of them too, so none reads as absent right after.
  A store of another process knows of no such write.
- `forge`'s commit of several files through GitHub's Git data API makes the
  blob of the first file before it compares any, so a token that may not
  write is refused at the second request, whatever the files.
- `lunarlight-store-js` is what every SQLite behind a JavaScript binding
  has in common: each statement held to being one, what the database said
  worded without a value it said it about, integers carried exactly or not
  at all, and `member`, which reads a member of what a binding answers. It
  is an adapter of `store`, so a change to it is no change to the ports.
- `lunarlight-store-sqlite-dialect` and `lunarlight-store-postgres-dialect`
  are what the backends over one database have in common. Of SQLite: the
  result codes that may work later and those that speak of the table
  alone, each a `Code` read by its number, its name and the words its
  message begins with; the messages that quote a statement's own text; a
  statement held to being one; a statement's own count of rows; and the
  refusal of a fraction. Of Postgres: the classes of SQLSTATE that may
  work later, a server's error as `Reported` and how it is worded
  (`Quoting`, `QUOTED`), a statement's count of parameters, the refusal of
  a column no value holds, and the longest timeout. Each is an adapter of
  `store`, which keeps the ports, `scan` and the two dialects' names, and
  nothing of one database.
- `kv_conformance` and `sql_conformance` are in `testkit`, and every backend
  passes the one for its port. `sql_conformance` asks that a store name
  the column it would not read, and that an answer name its columns: in
  the statement's order, a `*` in the table's, by `AS` where it is given,
  and a name for each value of a row. Every `Kv` backend passes
  `lease_conformance` and `limit_conformance` too, and every `Sql` backend
  passes `sql_kv_conformance`, which lays out `SqlKv`'s table once, keeps
  its stores apart, and holds it to all three.
- `address` reads the database a host is told to keep its state in, its
  `DATABASE_URL` most often, alike for every host: `postgres://` or
  `postgresql://` a Postgres server, `sqlite::memory:` a SQLite database
  in memory, and `sqlite:` or `sqlite://` and a path or a label a SQLite
  database, refused where nothing follows or options follow a `?`. The
  address is read from a `Secret` and never quoted: why one names no
  database is told by its name alone.
- `remote`, behind the `remote` feature, is a `Sql` over HTTP to a
  database another host of the same application holds: a Worker asking
  the D1 or SQLite database a native host or a Durable Object keeps. A
  `remote::Client` is a `Sql` whose transactions a `remote::Server` runs
  against the host's own `Sql`. Both are handed the same `Terms`: a
  `Catalog`, a `Shared` key and `Bounds`.
- **No SQL crosses the wire.** A `Catalog` holds each statement the
  application allows under a name of 1 to 64 of `a`–`z`, `0`–`9`, `_`,
  `.` and `-`, in one dialect, each one statement that begins and ends no
  transaction, with the highest number among its parameters. The client
  finds a statement by its text and what it answers, and sends its name
  and its values; the server runs the text its own catalog holds under the
  name, with the values bound as parameters and never in the text. A
  statement the client's catalog lacks is refused before anything is
  sent; a name the server's lacks is refused there. A statement handed
  another number of values than it names parameters is refused by both,
  as SQLite binds one handed none as `NULL`. A statement whose meaning
  changes takes a new name.
- **Who may ask.** Each request is signed as Standard Webhooks signs a
  delivery, through `lunarlight-webhook`: an HMAC-SHA256 under a key
  both hold, `whsec_` and the base64 of at least 32 bytes, over an id of
  16 random bytes the client draws, the time and the body. The server
  takes one signed under a key `Shared` names, at a time at most
  `Bounds::signed_within` seconds from its clock, a minute unless told,
  for an id its `Seen` has not seen, which remembers it as long as that
  time is taken. Every other is answered `401`, the same whichever check
  failed. `Shared::also` takes a second key, so a key is replaced with no
  request refused. The key is a link's own and never a webhook's, so a
  delivery signed for that is no request here.
- **Where the ids are kept.** `KvSeen` is a `Seen` over a `Kv` every
  host that answers shares, since a replay goes to whichever host did
  not take the first. An id is taken through the store's conditional
  write alone, so of two copies that arrive together one is new, and a
  store that does not promise one writer wins is refused. An id is kept
  at the SHA-256 of it under a prefix of the seen's own, up to and
  including its end. `KvSeen::sweep` takes away those past their end, a
  page at a time, and leaves a value that is no id's.
- **Who answers.** Every answer to a request the server took is signed the
  same way, over the request's id, a refusal of the database's among
  them. The client takes one signed under a key it holds, for the id it
  drew, within the same seconds, so rows come from the host that holds the
  key, for that request. The address is `https`, or `http` on loopback,
  as the values and the rows are the application's.
- **How much.** `Bounds` hold a request to 1 MiB, 32 statements and 100
  values to a statement, an answer to 8 MiB, and each body to one JSON
  object read eight deep, none of whose members is named twice, with no
  member but its own. The server answers a body past its bound `413`, and
  any method but `POST` `405`, before it reads the signature; a client
  reads no answer past its bound.
- **What an answer means.** A request the server did not take (`401`,
  `405`, `413`) and a refusal the database gave are `refused`: nothing was
  kept. An answer that was not reached, not signed, too long, for another
  request or not one the server writes is `unavailable`, and the
  transaction may have been kept, as a database out of reach may have kept
  it. The database's error crosses as its kind, its reason, its SQLSTATE,
  its SQLite code and its constraint; what the database wrote, which may
  quote a value, stays on the host.
- **The wire.** A request is `{"statements":[{"name","values"}]}` and an
  answer `{"answers":[{"names","rows","changed"}]}`, or
  `{"error":{"kind","reason"}}` with `sqlstate`, `sqlite_code` and
  `constraint` where the database named them. A value is `null`,
  `{"integer":"…"}`, `{"text":…}` or `{"bytes":…}` in padded base64,
  and an integer, a count and a code are decimal text in one spelling,
  so a reader whose numbers are doubles reads each exactly.
  `remote::wire` writes and reads each body, and is public, so a half in
  another language keeps to the same bytes. `vectors/store/remote/`
  holds each writer and each reader to them: what a request, an answer
  and an error are written as, and what a reader refuses.
- What each refusal says is a message of the crate's catalog. The words of
  a driver or a record are private in it. `StoreError::said` is what the
  driver said, and `lunarlight_said::Says` what the error says.

## L3 `lunarlight-cache` (Rust only)

A value kept for a time over any `Kv`, worked out once however many ask.

- `Kind<A, V>` names one kind of value, its type and its `Lifetimes`, and
  whom it is for: `Everyone`, or a `Subject`, which is never empty. The
  key of a kind for one is made with the subject alone, and whether a key
  is for everyone is a part of the store's key, so neither is the other's.
  A kind, a subject and a name are 384 bytes at most, or `NoKey`.
- An entry is a line, `lunarlight-cache 1`, and the milliseconds until
  which it is fresh, stale while it is worked out again and stale where
  that fails, and then the value as its `Record` writes it. What is not
  one, or whose value cannot be read, is a miss and is written over.
- `get` serves a fresh value. Where there is none, a lock for each key
  gives one reader of the process the turn and `store`'s lease one
  process; the others look again at pauses from 50 ms to a second, for
  no longer than `Limits::turn`, 30 seconds, and then work it out
  themselves. A failure is not kept.
- `stale-while-revalidate` and `stale-if-error` are RFC 5861's, both
  counted from the end of the freshness. In the first, one reader works
  the value out and the rest are served at once; in the second, or where
  the first's work fails, `How::InPlaceOf` holds the failure. `look` and
  `refresh` are the two steps of a host that answers before it works.
- The freshness is cut short by a drawn share of up to `spread` percent,
  10 unless the kind says otherwise, and never lengthened.
- `forget` leaves a mark in the entry's place for a turn, so a value that
  was being worked out is not kept over it.
- No reader is refused for the store's sake: `Kept` says why a value that
  was served was not kept, among it one past `Limits::bytes`, 60 000.
- `Kv` has no expiry, and nothing sweeps by itself. `sweep` removes a
  page of the entries, marks and leases past their time, each on the
  condition that it is as it was read, and leaves alone what no cache
  wrote, counted as foreign in the store's `Swept`. The application
  schedules it.
- What a refusal says is a message of the crate's catalog.

## L3 `lunarlight-audit` (Rust only)

Who did what to what, and when, kept in a `Kv` every instance shares,
under one prefix, at the instant the host's clock reads.

- Each entry is written once, with `set_if` and no version, under the
  log's prefix, its instant as twenty decimal digits of nanoseconds since
  the Unix epoch and a suffix of eight random bytes in hexadecimal. Entries
  of one instant from two instances each keep theirs, and none writes over
  another.
- Its bytes are the JSON object of its actor, its action, its target and
  its instant, in that order, each a string quoted as `JSON.stringify`
  quotes it, which `vectors/audit/` holds every language to.
- The actor is at most 256 bytes, the action at most 64, and the target at
  most 512. An entry with a field past its bound, an empty actor or
  action, or a control or invisible character is refused whole.
- An actor and a target may be a credential, so an entry holds each as a
  `Secret`, which prints as redacted.
- `entries` reads the log whole with `list`, sorted by key, which is the
  order it was written in. `between` reads a stretch of time: it lists the
  keys, and reads the values of the stretch's instants alone. An entry the
  log did not write, under its prefix, fails a read rather than being
  passed over.
- `forget_before` deletes what need not be kept, passes over a key the log
  does not write and counts it in its `Forgotten`, so one stray key does not
  stop retention.
- It names no request and no application. Moth's core answers its
  `AuditError` as a problem document, behind the core's `audit` feature.

## L3 `lunarlight-files` (+ `lunarlight-files-std`, `lunarlight-files-s3`, `lunarlight-files-r2`, `lunarlight-files-forge`) (Rust only)

- A `Below` is held to `stays_below` both as it was written and as it is
  kept, by `glob`'s `kept_below`. `./C:x` is `C:x` once its `.` is passed
  over, so it is refused as `absolute`, before any segment is looked at.
  A `Below` read again from what it is written as is itself.
- `Below` is a path checked to name a file below its directory: relative,
  parted by `/`, climbing through no `..` as `glob`'s `stays_below` says,
  with empty and `.` segments passed over, at least one segment, and no
  NUL. `Names::Portable` also holds each segment to a name every file
  system takes, Windows' device names refused among them.
- `Names::Everywhere` stands between the two: a name Windows takes, held
  so on every platform, in any script. It refuses `<>:"|?*`, a control
  character, a name ending in `.` or a space, a device's name and one
  over 255 bytes.
- It also refuses what a name is not seen by: U+007F to U+009F, the line
  ends U+2028 and U+2029, and the nine characters that turn direction,
  U+202A to U+202E and U+2066 to U+2069.
- Nothing is folded. A look-alike such as U+FF1A is a letter to Windows
  too. Names that differ by case or by how an accent is written are two
  names, and the disk says whether they are one file.
  `Separators::Both` reads a `\` as a separator too, as Windows does,
  where the caller asks (`Separators::PLATFORM` asks it on Windows alone),
  and holds each segment to a name Windows takes, so a drive, a UNC or
  device path, a device name, a stream (`:`) and a segment Windows trims
  to `..` are refused; by default a `\` is refused on every platform.
  `Below::or_root` reads `.` as the directory itself, which is no `Below`
  and so is never handed to `Files`.
- `Files` is the port: a read with a bound on its size, a write that
  lands whole, and a removal, each of a `Below`, never following a link.
  `Kept` says what a write makes: the mode of the file and of the
  directories it makes on the way, exactly, and whether each of them must
  be the writer's own. `Kept::OWNER` is a file only its owner reads, `0600`
  in directories of the writer's own.
- The port also makes a file only where nothing stands (`create`), moves
  a file or a directory only to a name nothing stands at (`rename`),
  makes a directory and takes away one that holds nothing
  (`remove_directory`, refused as unsupported where an implementation
  has no way to), tells whether something stands at a path and when
  it was last changed, and lists a directory: sorted, within the
  caller's bound, each name an `Entry` with its `EntryKind`, nothing in
  it followed. `Place` is the root or a `Below`, for the listing of the
  root.
- `walk` names the files below a directory, of that directory alone or
  of every one below it, each a `Found` with its path from the root, in
  the order of the bytes of the paths, so `a.txt` is before `a/b`. Only
  files are named: a link, a pipe or a submodule as `EntryKind::Other`,
  never followed, and a name no `Below` writes not at all.
- A walk comes by pages. A `Walked` holds a page and the `Cursor` the
  next is asked after, and a walk is done where a page holds none. A
  `Walk` bounds it: `Walk::DEPTH` directories deep and `Walk::MOST` files
  over all its pages, refused past them as `TooDeep` and `TooLarge` and
  never cut short, and `Walk::PAGE` files a page.
- `Walk::passing_over` names directories a walk does not go into, as
  `node_modules`, `vendor` and `.git`: one of those names below the
  directory walked is passed over with all it holds, and no bound is
  held to it. The walk borrows the names, so it stays `Copy`.
- `Walk::passing_over_by` takes a `PassingRule` beside the names, for what no
  list of them says, as `PassingRule::DOTTED`, every directory that starts
  with a dot. A rule is known by its name: a cursor is bound to it, as to the
  names.
- A cursor is text an implementation made: its kind, how deep the walk
  goes, how many files the pages before named, the path of the last,
  what the implementation pinned the walk to, and a sum.
- The sum is of that text, of the directory walked, of what the
  implementation names its root by: a bucket's URL, a directory's path,
  a repository and a branch, and of the names the walk passes over.
  None is written in the cursor. So one made by another kind of
  implementation, for another root or another directory, the one above
  among them, by a walk that passes over other names, or changed, is
  `BadCursor`.
- A cursor holds no secret, and the sum is no seal: whoever knows the
  root writes one, and gains a place in a listing they could ask for
  from its start, or a listing at another pin. A walk whose pin is gone is refused as `Expired`.
- `Listing` fills a page from names in any order, and `Descent` walks for
  an implementation that reads one directory at a time, which reads at
  most twice as many names in a call as the walk names files.
- A file made new and a move are one step each: of two callers at once
  one wins, and neither loses a file. What an implementation has no one
  step for it refuses as `FilesErrorKind::Unsupported` and never does in
  several.
- `Objects` is the port of a store of whole objects by key, a bucket,
  which has no directories: a read within a bound, a look, a write whole,
  a removal, a put only where the key holds nothing (`put_absent`), which
  the store decides in one step, and when an object was last put.
  `ObjectFiles` keeps `Files` in one: a file is the object
  of its path, and a directory a marker, an empty object of its path and
  a `/`, made on the way where `Kept` says so and left by a removal, so a
  directory outlives its files and a file and a directory of one name
  are kept apart, as on a disk. A store has no links, modes or owners,
  so a `Kept`'s modes and ownership mean nothing there. A file made new
  and a directory made are each that one put. A move is refused as
  unsupported, since a store copies and then deletes.
- `Objects::list` names the keys that begin with a prefix and sort after
  a key, in the order of their bytes, and where it is not deep, what the
  keys below a `/` begin with, once. `ObjectFiles` lists and walks by it,
  in at most `ObjectFiles::MOST_ASKS` answers a call. `Objects::identity`
  is what a store is told from another by, which a cursor is bound to.
- What a store names is held to its order: an answer out of it, or one
  that does not go on, is refused. A store that names no keys refuses a
  listing and a walk as unsupported.
- `files-std` is the port over a directory of the host. On Unix every
  step below its root is opened through the handle of the one above it,
  with `O_NOFOLLOW`, so a link put on the way, even between two steps, is
  refused. A write goes to a hidden file beside the target, flushed and
  renamed over it, and the directory flushed. A read takes a plain file
  alone and refuses one larger than its bound, and refuses a file with
  more than one name unless the caller lets it be read
  (`refusing_hard_links(false)`). Windows and WASI have no
  flag that refuses a link on the way, so there each step is looked at
  first, a mode is not set and `Kept::OWNER`'s ownership is not asked;
  the crate says so. Each segment is held there to a name Windows takes
  as a file's, so none names a stream or a device, and on Windows a file
  is made new as the link standing at its name, which is a name taken.
- `files-std`'s tests run on Linux and on Windows. The walk of a
  platform that is not Unix is held on Unix through calls a test
  answers, and on Windows to what the platform answers of a link, a
  junction, a link that points at nothing and a name it does not take.
- In `files-std` a file made new is written whole under a hidden name
  and given its name by a step that refuses to replace: a rename that
  does so on Linux, Android and Apple's systems, and a hard link on
  another Unix, on Windows and on WASI. A move is that rename, and is
  refused as unsupported where the platform or the file system has
  none. What is moved is looked at before and after, and put back where
  something else was swapped in between. `Directory::create_open` hands
  back the open file of a name made new, for a caller that writes it as
  it goes; that file stands at its name before it is whole.
- `Directory::unpack` unpacks a tar archive below a `Place`. The archive
  is read whole by `tar`, within the `Limits` an `Unpack` names, before
  anything is made. Then each entry is made in order: a directory as
  `make_directory` makes one, a file as `create` makes one, or as
  `write` does where the caller replaces. Files and directories are made
  as `Kept::SHARED` says unless the caller keeps them otherwise; of an
  archive's mode only whether a file is run is taken, for whoever may
  read it. An `Unpack` also names how many leading segments are left
  out.
- An archive's names are held to `Names::Everywhere` unless the caller
  says otherwise, on every platform: any script, and no drive, no `:`,
  no device, none that ends in `.` or a space, no control character and
  none that turns the direction it is shown in.
- `Names::Portable` asks for printable ASCII as well. `Names::Any` takes
  every name on Unix; on any other platform it still leaves out what
  Windows does not take as a file's name. Under that, the stepping of
  every platform but Unix refuses a segment the platform does not read
  as one name.
- No name is folded. Two names the disk holds to be one file, by case
  or by how an accent is written, are one path named twice: the disk
  refuses the second where the file is made, as `taken`, unless the
  caller has files replaced.
- `Unpack::gzipped` has the bytes read as gzip first, by `gzip` within
  the limits it is handed. No more is read out than an archive within
  the tar limits takes: `total_bytes`, 2048 for each of `entries`, and
  10 240. The tar limits hold again as the archive is read.
- A link, a device and a pipe are never made. An archive that holds one
  is refused before anything is made, or, where the caller says so, the
  entry is passed over and told in `Unpacked`. An `UnpackError` is
  `gzip`, `archive`, `other` or `name`, with nothing made, or `taken` or
  `files`, where what was made before it stays: a caller that wants all
  of an archive or none unpacks into a directory of its own and moves
  it into place.
- `files-s3` is `Objects` over a bucket of S3's, or of any service that
  speaks its API, R2's among them, through any `Http`, each request one of
  `aws`'s `s3` signed under S3's rules, so `S3Files` keeps the port in a
  bucket on any host that sends requests. A bucket is reached in its
  region's partition or at an endpoint the caller or the variables the AWS
  SDKs read name; one over plain HTTP in a private network is reached by
  `S3Objects::in_private_network` alone. Each request is signed with what
  `aws`'s `Provide` answers as it is sent, so a bucket is kept as its
  keys rotate. Its `put_absent` is a `PUT` with `If-None-Match: *`,
  never sent again where it went unanswered, and
  `S3Objects::without_conditional_put` refuses it, with nothing sent, for
  a service that does not know the header. Its `list` is `ListObjectsV2`,
  asked on by `start-after`, and its identity the bucket's URL.
- `files-r2` is `Objects` over the binding a Worker has to an R2 bucket,
  on `wasm32-unknown-unknown` alone, so `R2Files` keeps the port in it. A
  read takes the object's size before its body, and refuses one larger
  than its bound unread. Its `put_absent` is a `put` whose `onlyIf`
  states `If-None-Match: *` as headers. Its `list` is the binding's, asked
  on by `startAfter`. A binding names no bucket, so `R2Objects::new`
  is told its name, which is the identity.
- A file too large to be held whole is written a piece at a time through
  `StagedFiles`, a port of its own: `stage` answers a `Staged` for a path,
  `add` writes each piece, and `land` makes it durable and moves it to its
  place whole. Nobody sees it before, and `abandon`, or letting go of it,
  leaves the file that was there.
- `sweep` takes away what a process that died left, by when it was last
  written: a file still being written is told from one left by its age alone.
- It is told which of them are the program's, or refused as `Unsupported`.
  On a disk that is the writer's name in each hidden name, `writing_as`; in a
  bucket the directory below which only the program writes, `sweeping_below`.
  `sweeping_every_writer` and `sweeping_the_whole_store` ask for everybody's
  by their names.
- `files-std` stages under the hidden name every write has, held open beside
  its place; let go of, it is taken away at once. No file is put at a name of
  that form. `ObjectFiles` stages over
  any store that is `PartedObjects` too, as an upload in parts of 8 MiB, one
  of which is held: S3 and R2. A file no longer than a part is put whole.
- R2's binding names no unfinished upload, so a sweep there is `Unsupported`:
  R2 lets go of each itself, in seven days.
- One is read a piece at a time through `OpenedFiles`, a port of its own:
  `open` answers an `Opened` for a path, whose `version` says its length, its
  strong entity tag and when it was changed, and whose `read` answers bytes
  from wherever it is asked.
- Every piece is of the version that was opened, or the read is refused as
  `Changed`. `files-std` holds the file open, so one moved in its place is not
  seen, and looks at its time and its length after each piece for one written
  over where it stands.
- `ObjectFiles` opens over any store that is `RangedObjects` too, which answers
  a range of the object with a tag: S3 by an `If-Match`, held to the answer's
  own `ETag` as well, and R2 by `onlyIf`. Both are asked for 1 MiB at once.
- `files-forge` implements neither: a branch takes a file, and gives it, whole.
- `files-forge` is `Files` over one branch of a repository on GitHub,
  GitLab or Forgejo, through `forge`'s flows and any `Http`. Every call
  reads the branch's head and then everything else at that commit.
- A call that writes is one commit, which the forge takes only where the
  branch holds what the call read; it reads again up to `MOST_TRIES` times.
  A move of a directory or of an executable file is `Unsupported`.
- `CommitFiles` reads the files of one commit, by its whole id, with the
  branch's batched reading and no head asked for. It is no `Files` and has
  no call that writes. A commit that is not there is `Absent`, which a call
  that finds nothing asks the forge once. `ReadOnlyCommitFiles` is a
  `Files` over it that refuses each call that changes something as
  `Unsupported`, with no request sent.
- A directory holds a marker file, `MARKER`, made with it or in the commit
  that takes a file out of it, so it outlives its files. No listing names
  a marker, and no link or submodule is followed, replaced or removed.
- A directory is listed and walked by `forge`'s `confirmed_directory` and
  `confirmed_tree`, so one Forgejo did not read is refused and never taken
  for one with nothing in it.
- A walk is of one commit: its first page reads the branch's head and
  pins the commit's id in the cursor, and each page after is read there.
  A commit the forge holds no more is `Expired`. A cursor that pins what
  is no commit's id is `BadCursor`; one may name any commit of the
  repository whose id its writer knows, and the walk names its files.
- A deep walk asks the forge for the whole tree below the directory, and
  goes a directory at a time where the forge answers part of it, as
  GitHub does past its own limit. A handle keeps the last whole tree, of
  at most `MOST_KEPT_ENTRIES` entries, behind a lock of the standard
  library, so later pages ask nothing; a second handle shares nothing.
- A `Stage` writes and removes several files as one commit, each with an
  `Expect`: nothing there, or a file at a revision. Where the branch
  differs, `Error::Conflict` names every such path, and nothing is written.
- A handle reads its own writes where GitHub answers a branch late. It
  keeps its last commit and `MOST_HEADS` heads answered before it,
  overrules `MOST_OVERRULED` answers in a row, and believes any other head.
  A commit is made from the head the call read at, by `forge`'s
  `commit_files_from`, never from a second read of the branch.
- GitLab compares a revision apart from its commit. So the branch holds
  one guard file in `GUARD`, which every commit removes and makes anew: of
  two commits from one head, GitLab takes one.
- Three ports sign the right to one file for a time, so that a client
  reads or writes it without the program passing the bytes on. Each is one
  promise, and an adapter has only the ones its store keeps: asking a store
  for one it does not keep does not compile.
- `SignedReads` signs a link that reads a file. `SignedUploads` signs an
  upload held to a size, a media type and a checksum. `UnboundedUploads`
  signs a link that writes a file of any size, held to its media type.
- A link names a file by its `Below`, holds for a `Lifetime` of a second to
  seven days, and is a secret: a `SignedLink` shows no URL and a
  `SignedForm` no field, and each is handed on through `expose`. None can
  be taken back.
- `files-s3`'s `S3Links` implements all three. An upload held to a size is
  S3's POST form, as a presigned `PUT` signs none. `R2Links` implements the
  first and the last: R2 presigns `GET` and `PUT` and takes no form, and
  does not say that it checks a SHA-256 on a `PUT`.
- `files-r2` implements none, as a Worker's binding presigns nothing;
  a Worker signs with `R2Links` and an API token. `files-forge` has none.
- Every key a link is signed for is below the prefix the links are made
  with (`within`), as a `Below` climbs out of nothing and each byte that
  is not unreserved is escaped.
- `Grants`, behind the `grants` feature, serves a directory of the host by
  a signed route. A grant is a JWT under HS256 for one method on one path
  of one route until it expires, held to RFC 8725: one algorithm, a key of
  32 bytes or more, an audience, and a `typ` of its own.
- `Grants::check` compares the signature in constant time before it reads
  a claim. `GrantedLinks` implements `SignedReads` and `SignedUploads` over
  it, and the route holds a body to its upload with `Upload::takes`.
- Vectors under `vectors/files/`. `testkit`'s `FakeFiles` and
  `files_conformance` hold the port's contract, and `files-std`,
  `ObjectFiles` over a store in memory, `files-s3` over a stand-in for
  S3 and `files-r2` over R2 inside workerd and over a bucket in memory in
  Node pass the suite; `files-s3`'s requests and answers are `aws`'s
  vectors. `files-forge` passes it over a stand-in for each forge, and its
  requests and answers are `forge`'s vectors. `read_only_files_conformance`
  holds a `Files` that only reads to the contract, over files its caller
  put there, as `ReadOnlyCommitFiles` is.
- What each refusal says is a message of the crate's catalog. The path and
  the platform's words are private in it.

## L3 `lunarlight-claim` (+ `lunarlight-claim-std`) (Rust only)

- A lock between processes, kept in files through `files`' port. `lock` is
  the one inside a process, and `store`'s `Lease` the one between processes
  that share a store.
- **One file for each holder.** A claim has a directory of its own, and each
  time it is taken a file named by a number one higher is made, only where
  nothing stands. Of the holders that try at once one has it, and no file is
  written by two of them, so nothing asks a file system for a write that
  compares first. A name that is no number is not looked at.
- **What the file says.** `Record` is text of six lines: `lunarlight-claim
  1`, `state`, `beat`, `lifetime-ms`, `presence` and `holder`. It is read
  within 1024 bytes, to the byte as it is written. Any other file at a
  number is refused `foreign`, and neither written nor removed.
- **Who is gone.** The host is asked first, through `Presence`: a holder
  that lives keeps its claim however silent it is, and one that is gone
  loses it at once. Where the host cannot say, `Watch` judges by silence: a
  claim a waiter saw unchanged for the whole lifetime written in it is over.
- **No clock.** A waiter counts the time it slept and nothing else, so a
  clock set back or forward changes nothing. A waiter whose machine slept
  reads the claim again before it judges, and finds it renewed.
- **Two that overlap.** A holder writes and then looks; whoever takes over
  makes its file and then looks. At least one sees the other. A new holder
  that finds the old one renewed takes its file away and answers `Lost`. A
  holder that finds itself overtaken as it renews leaves its file as `free`,
  so the numbers go on where both give way.
- **Waiting.** `take` looks once and waits for nothing, so it never judges
  by silence. `wait` looks every quarter of the lifetime, a second at most
  unless the caller says otherwise, within its bound. Who waited longest
  does not go first.
- **Keeping it.** `renew` counts the beat up and answers whether the claim
  is held still. `during` does so before a piece of work and three times in a
  lifetime beside it, drops the work where the claim is lost, and stops
  after two renewals in a row that fail. The timer counts a lifetime from
  each renewal, and the work ends with it as `late` where none is heard, a
  write that never answers and one that holds the thread among them.
- **Letting go.** `release` takes the `Held` only the holder has, and leaves
  its file as `free`, which keeps the number. A `Held` that is dropped is
  gone without a word.
- **The fence.** `Held::fence` is the file's number. A holder whose machine
  slept past its lifetime writes before it looks, and only what it writes to
  can refuse it: `Fence::follows` is that rule.
- `claim-std`'s `Marks` ties a presence to a lock on a file of its own, which
  the system lets go of as the process ends. A process id is never asked
  after, since the system hands it out again. A mark holds the machine's
  name, and one of another machine, one that is not there and one on a file
  system whose locks hold nobody off are unknown.
- On a network disk the claim is as good as the step that makes a file only
  where none is. `files-std` refuses where the file system has none, as NFS
  under Linux, so the claim is refused there and never held twice.
- What each refusal says is a message of the crate's catalog. A file's path
  and a host's words are private in it.
- Vectors under `vectors/claim/`, fuzz target `claim_read`. `testkit`'s
  `FakePresence` stands in for a host. `claim-std` runs processes against
  each other on Linux and on Windows, and kills one that holds the claim.
