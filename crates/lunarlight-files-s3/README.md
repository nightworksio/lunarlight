# lunarlight-files-s3

Layer 3, edges, backend: the files port over a bucket of S3's, or of
any service that speaks its API.

`S3Objects` is `lunarlight-files`' `Objects` over a bucket, reached
through any `Http` with each request signed by `lunarlight-aws`, so it
needs no SDK and runs wherever something can send a request: a native
process, a Lambda function, a Spin component, a Fastly service.

Its requests and its readings of S3's answers are `lunarlight_aws::s3`'s,
held to the shared vectors there. `S3Files` is the files port kept in
it, each directory a marker, as `ObjectFiles` keeps them.

A bucket is reached in its region's partition, or at the endpoint the
caller or the platform names: R2's, `https://<account>.r2.cloudflarestorage.com`
in the region `auto`, or a local stand-in. An endpoint over plain HTTP is
reached on this machine alone; `S3Objects::in_private_network` reaches
one of a private network, such as `http://minio:9000`, as the caller's
own choice.

Each request is signed with what a `lunarlight_aws::Provide` answers as it
is sent: long-lived `Credentials` as they are, or a role's temporary
credentials, which the endpoint of an ECS task or an EKS pod or STS for a
token of a web identity answers, held in a `lunarlight_aws::Kept` until they
near their expiry.

So a process that runs for days keeps one bucket as its keys rotate, on
Lambda and anywhere else.

```rust
use lunarlight_files::{Below, Files, Kept};
use lunarlight_files_s3::{Bucket, Credentials, S3Files, S3Objects};

let bucket = Bucket {
    name: "notes".to_owned(),
    region: "eu-west-1".to_owned(),
    endpoint: None,
};
let keys = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
let files = S3Files::new(S3Objects::new(&bucket, keys, http, clock)?);
let path = Below::new("state/kept.json")?;
let written = files.write(&path, b"{}".to_vec(), Kept::OWNER);
```

## What S3 is asked

- A read is a `GET` of the object, held to its bound; where there is
  none, a `HEAD` of its name's marker and of each directory on the way.
- A write is a `HEAD` of its directory's marker and of its name's, the
  markers on the way put where they are missing, and a `PUT`.
- A removal is a `HEAD` and a `DELETE`.
- A file made only where none is is a write's `HEAD`s and a `PUT` with
  `If-None-Match: *`, which S3 answers `412` where an object is there:
  S3 decides in the one request. A directory made is its marker, put
  the same way.
- Whether something stands at a path, and when it was last changed, is
  a `HEAD` of the object and of its marker, the time its
  `Last-Modified`.
- A directory listed, or the files below one walked, is a `GET` of the
  bucket's keys below its prefix, S3's `ListObjectsV2`, a thousand an
  answer and asked on where the bucket holds more; where it names
  none, a `HEAD` of the directory's name and of each directory on the
  way. The cursor of a walk is bound to the URL of the bucket at its
  endpoint, so a bucket of the same name elsewhere refuses it.
- A move is refused as unsupported, as `ObjectFiles` says why.

A `PUT` and a `DELETE` may be sent again where they went unanswered, as a
client that retries does: each changes nothing the second time. The
`PUT` with `If-None-Match` is not: sent again, it is answered that an
object is there, which may be the one it put the first time. A caller
whose request went unanswered reads the file to learn which.

S3 and R2 hold to `If-None-Match`. A service that speaks S3's API and
does not know the header puts over the object there:
`S3Objects::without_conditional_put` refuses the call as unsupported
for such a service, before anything is sent.

## A file in pieces

A file staged is S3's multipart upload, in parts of 8 MiB, one of which is
held at a time: nobody reads it until it lands, whole. One shorter than a
part is a `PUT`.

What a crash leaves is an upload that S3 keeps and bills until it is let
go of. `StagedFiles::sweep` lets go of them by their age, below the
directory `ObjectFiles::sweeping_below` names: S3 does not say which program
began one. `ObjectFiles::sweeping_the_whole_store` lets go of every
program's, and a sweep told neither is refused.

A lifecycle rule of the bucket with `AbortIncompleteMultipartUpload` does
the same with no program, and R2 has one of seven days unless it is changed.

A file opened is a `HEAD`, which says how long it is, and each piece a `GET`
of at most 1 MiB with a `Range` and an `If-Match` of the tag the `HEAD` said.
S3 answers `412` once another object is at the key, and the read is refused
as changed. A service that passes the condition over is held to the tag of
its answer.

## Links

`S3Links` signs the right to one object for a time, so that a client
reads or writes it without the program passing its bytes on. It asks S3
nothing, and a link does what the role may do and no more.

- A read is a presigned `GET`.
- An upload is S3's POST form, whose policy holds it to a key, a media
  type, a size and a SHA-256: the one way S3 bounds how much is sent.
- An upload of any size is a presigned `PUT`, held to its key and to the
  `Content-Type` it signs.

`R2Links` is the same for R2, which presigns a `GET` and a `PUT` and
takes no form: it implements no `SignedUploads`, so an upload held to a
size is not asked of R2 by mistake. R2 takes a presigned URL at its S3
API's domain alone and not at a custom one. `S3Links` refuses R2's.

What a browser sends to either is a request of another origin, which the
bucket's own CORS rules let in.

These are as *Authenticating Requests: Using Query Parameters* and *POST
Policy*, in the *Amazon S3 Developer Guide*, and *Presigned URLs*, in
Cloudflare's R2 documentation, say.

## What the role may do

The role needs `s3:GetObject`, `s3:PutObject` and `s3:DeleteObject` on
the bucket's objects, and `s3:ListBucket` on the bucket: without it, S3
answers a key that is not there `403`, which is a refusal and not an
absent file.

A file in pieces needs `s3:AbortMultipartUpload` on the objects as well, and
a sweep `s3:ListBucketMultipartUploads` on the bucket.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
