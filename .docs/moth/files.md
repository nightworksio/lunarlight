# Uploads and downloads

A photo or a video that passes through your handler holds memory and a
request for as long as it takes. Hand the client a link instead: it is for one
file, one method and a short time.

## Which link

| Your files are in | Make links with | Checked by |
|---|---|---|
| S3 | `lunarlight-files-s3`'s `S3Links` | S3 |
| R2 | `lunarlight-files-s3`'s `R2Links` | R2, which holds an upload to no size |
| a directory, or R2 with a size | `lunarlight-files`' `GrantedLinks` | your application |

The rest of this page is the last row. The first two need no route of yours.

## Serve a directory

Add [`lunarlight-moth-files`](../../crates/lunarlight-moth-files/README.md). A
grant is signed with a key of at least 32 bytes that only your application
knows, and names the route it is for:

<!-- from: crates/lunarlight-moth-files/src/lib.rs -->

```rust
// The key signs the links and checks them: the application's secret.
let key = || SharedKey::new(Secret::new(vec![7; 32]));
let grants = || Grants::new(key().unwrap(), "files", SystemClock);
let base = Base::new("https://notes.example/files", Plain::Refused)?;
let links = GrantedLinks::new(&base, grants()?);

let app = App::new(()).serve_files("/files", Served::new(FakeFiles::new(), grants()?))?;
```

Read the key from your secrets; the one above is an example's. In place of
`FakeFiles` goes what your host gives you: `host.files(root)` on a native
process, `env.r2("FILES")` on Workers. The [table of the
hosts](../spec/moth-hosts.md#where-files-are-kept) has each.

Name each file yourself, by an id, and keep the name your user gave it beside
it. `A.txt` and `a.txt` are one file on the disks of macOS and Windows, so of
two users who choose their names the second may write over the first.
A file is served at most `MOST_DEPTH` segments, 16, below the route: one
deeper is not found, so keep a name's directories few.

Make a link where a handler decides who may, with `links.read_link` or
`links.upload`. It is a secret until it expires: keep it out of your logs.

## Write a file

The client sends a `PUT` to the link, with the `Content-Type` the link names.

- The grant and the headers are checked before the body is read.
- The body is written as it comes, beside its place. It is held to the grant's
  size and, where you gave one, its SHA-256.
- It is at its place once all of it came, and the answer is `204`. Until then
  the file that was there is there.

A link works until it expires, as often as it is used. Each upload is written
apart, and the last to end is the file.

8 uploads are under way at once, and 2 of them by one link. One more is answered
`503` with a `Retry-After`. So with the usual bounds your disk holds 512 MiB of
files half written at most, and a link that leaked fills no disk and keeps nobody
else out. Say `served.uploads_at_once(32)` and `served.uploads_by_one_grant(1)`
for other numbers. Each instance of your application counts its own.

An upload is held to [your own bounds](large-bodies.md#the-bounds) as well, 64
MiB in five minutes: raise `Limits::reading` for a larger one.

## Sweep what a crash left

A crash may leave half a file that nobody sees. Call `files.sweep(before,
most)` from a [scheduled job](../spec/moth-wiring.md#what-a-host-runs), with a `before` longer ago than an
upload may take.

Say which files are yours, or the sweep is refused:

| Your files are in | Say it with |
|---|---|
| a directory | `host.files(root).writing_as("notes")`, a name no other program there has |
| S3 | `.sweeping_below(&directory)`, a directory only your application writes to |
| R2 through its binding | nothing: R2 clears them itself after seven days |

`sweeping_every_writer` and `sweeping_the_whole_store` take away every
program's. Use them where the directory or the bucket is yours alone.

## Read a file

A `GET` of the link answers the file as an attachment of unknown type, with a
policy under which no browser runs it. Say what a file is only by a name you
gave it, and only a type that runs nothing:

<!-- from: crates/lunarlight-moth-files/src/served/tests.rs -->

```rust
let png = |path: &Below| {
    let (_, kind) = path.name().rsplit_once('.')?;
    (kind == "png").then_some("image/png")
};
served.kept(Kept::SHARED).media(png)
```

It is read from its storage as the client takes it, so none is held whole. One
longer than [`Limits::writing`](large-bodies.md#the-bounds), 64 MiB unless you
raise it, is refused; a client reads it a part at a time with a `Range`.

- The answer has an `ETag`, and answers `Range`, `If-Range`, `If-None-Match`
  and `If-Match`. A client whose download broke off asks for the rest with the
  tag it has.
- A file that changes while it is sent breaks the answer off. Bytes of two
  versions are never joined. On a disk a file replaced by a write is read to
  its end as it was.

## Where it runs

On every host that [streams bodies](large-bodies.md#what-does-not-go-with-it).
On AWS Lambda the application does not start: use `S3Links` there.

The specification is
[moth.md](../spec/moth.md#a-directory-served-by-its-grants).
