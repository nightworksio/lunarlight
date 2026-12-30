# Lunarlight — specification, L3 files

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. This is the edge a program keeps
its files through, and the objects they are kept as; the other edges that
keep data are in [L3 storage](l3-storage.md).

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
- `Kept::narrowed_by_umask` has the process's umask narrow those modes, and
  `Kept::inheriting_owner` gives what root makes to the owner of the directory
  it is made in.
- A refusal leaves what was there as it was, but for three kinds.
  `FilesErrorKind::Unflushed` is of a change that is done and in its place and
  may not survive a power cut. `FilesErrorKind::Partial` is of a file written
  over where it stands, in part. `FilesErrorKind::Unavailable` cannot say.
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
  one wins, and neither loses a file. What an implementation cannot do with
  that promise kept it refuses as `FilesErrorKind::Unsupported`. `files-std`
  takes a second step on a file system that has no one step for it, as below.
  `Kept::named_whole` refuses the step that would leave an empty file at the
  name.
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
  does so on Linux, Android and Apple's systems. A move is that rename.
  What is moved is looked at before and after, and put back where
  something else was swapped in between. `Directory::create_open` hands
  back the open file of a name made new, for a caller that writes it as
  it goes; that file stands at its name before it is whole.
- Where the platform or the file system has no such rename, a file takes a
  hard link and its old name is taken away. A crash between the two leaves
  both names, each of the whole file.
- A directory, and a file where there are no hard links, has its name taken
  first by an empty one and is renamed over that. A reader may find it empty
  in between, and a crash leaves it so. Nothing that stood there is replaced
  by any of them; the crate's README says what a race between the steps costs.
- An empty file has another number after each move on Apple's FAT and exFAT. So
  a moved one is known by its owner, mode and time, and any other by its number.
- `files-std` gives ownership away through the handle of what it just made,
  before a file has its name, and never by path. The owner is that of the
  directory it is made in, which is opened with no link followed.
- Each directory something is made in, renamed in or taken out of is flushed,
  so an answer of `Ok` is there after a power cut. That is one flush for each
  directory made and none for one that was there.
- Windows flushes no directory, so an answer there never says that a name is
  on the disk.
- `Directory::overwrite_blocking` writes a file over where it stands, for one
  that cannot be renamed over. It follows no link and makes no file, and a
  reader may see it half written.
- A name on a disk that is no text stops a listing, unless
  `Directory::with_no_text` passes it over or tells it as an `Entry` whose
  `is_text` says no, which no `Below` names.
- `Directory::unpack` unpacks a tar archive below a `Place`, and
  `Directory::unpacking` one that arrives in pieces, over the same code and by
  the same rules: all of it is put in its place, or nothing.
- Each entry is made under a hidden directory of mode `0700` on the same file
  system. Once the archive ended, every name is looked at where it is to go,
  and then each is moved: a directory that is not there whole, in one step,
  and one that is there gone into. A step refused after that moves back what
  was moved, but for a file the caller had written over.
- That directory and the one above it are held open from when it is made, and
  it stays its maker's alone. What is looked at, whose a directory is, what is
  given and what has its mode changed, is used by the same handle on Unix, as
  another may write the directory. The crate's README says what no call does
  by a handle, and what Windows leaves open.
- What is made goes to the owner of the deepest directory of the place that
  was there, where `Kept::inheriting_owner` asks.
- A sweep takes the hidden directory away once the newest in it is old. A
  name of its form is refused anywhere on a path that is written to.
- Files and directories are made as `Kept::SHARED` says unless the caller
  keeps them otherwise. Of an archive's mode only whether a file is run is
  taken, or its permission bits where `Unpack::permissions` asks; never its
  set-user, set-group or sticky bit.
- `Unpack::owners` and `Unpack::times` give each entry its owner, as root
  alone may, and its time, by its handle. `Unpack::no_text` refuses a name
  that is no text, passes it over or makes it as it is. An `Unpack` also names
  how many leading segments are left out.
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
- A link, a device, a pipe and an entry of another type are never made. An
  archive that holds one is refused, or, where the caller says so, the entry
  is passed over and told in `Unpacked` by its name and its kind. An
  `UnpackError` is `gzip`, `archive`, `other`, `name`, `no_text`, `taken` or
  `files`, each with nothing at its place but a `files` of `Unflushed`, which
  is all there.
- `files-s3`, a backend of `files`, is `Objects` over a bucket of S3's, or
  of any service that speaks its API, R2's among them, through any `Http`, each request one of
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
- `files-forge`, a backend of `files`, is `Files` over one branch of a
  repository on GitHub, GitLab or Forgejo, through `forge`'s flows and any
  `Http`. Every call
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
