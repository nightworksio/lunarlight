# The `aws` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

`input` has one key that says what is asked.

The cases of `sign/`, `presign/`, `preview/`, `endpoint/`, `configured/` and
`policy/` ask what the directory is named.

`secrets/request/` asks `secret_request`, `secrets/answer/` `secret_answer`,
`secrets/values/` `secret_values`, `lambda/request/` `lambda_request`,
`lambda/response/` `lambda_response`, `s3/request/` `s3_request`,
`s3/answer/` `s3_answer`, `s3/form/` `s3_form` and `error-name/`
`error_name`.

`region/` asks `region`. Below `credentials/`, `container/endpoint/` asks
`container_endpoint`, `container/request/` `container_request`,
`container/answer/` `container_answer`, `web_identity/request/`
`web_identity_request` and `web_identity/answer/` `web_identity_answer`.

## `sign`: a request, signed

| Key | What it holds |
|-----|---------------|
| `method` | The method, in capitals. |
| `url` | The request's URL. Its path and query are signed as they are written, and its host as a client reads it. |
| `headers` | The request's headers, in order, as `[name, value]` pairs. |
| `body` | The body, as text. |
| `credentials` | `access_key_id`, `secret_access_key`, and `session_token` where the credentials are temporary. `only_to`, where it is given, lists the hosts they are bound to together. |
| `region`, `service` | What the signature is scoped to. |
| `now` | The instant it is signed at, in RFC 3339. |
| `rules` | `path`: `normalized` or `as_written`. `escaping`: `once` or `twice`. `payload`: `signed`, or `sent` in `X-Amz-Content-Sha256` as well. `session`: where a session token goes, `signed`, or `added` after the signature is made. |

`expect.ok` holds `canonical_request` and `string_to_sign`, the two steps the
signature is made from, and `headers`, every header of the signed request in
order: the request's own, less those the signer writes, then `X-Amz-Date`,
`X-Amz-Content-Sha256` where the payload is sent, `X-Amz-Security-Token` where
there is a token, and `Authorization`.

The kinds are two:

- `bad_url`, for a URL that is not one of a host over HTTP or HTTPS, or that
  a client would not send as it is written: with a tab or a newline, a space
  or a control at an end, or its host after anything but `//`.
- `bad_name`, for a service that is not written with ASCII letters, digits
  and `-` alone, or a region that is not written as AWS writes one: a label
  of a host name in lower case, from a letter, of letters, digits and `-`,
  ending in a letter or a digit, and at most 63 bytes.

`misdirected` is for credentials bound to hosts and a URL that leads to
another, or to one of them over plain HTTP. A URL that is `bad_url` is
refused as that first.

## `presign`: a URL, presigned

Every key of `sign`, and two more:

| Key | What it holds |
|-----|---------------|
| `expires` | How many seconds the URL holds, from 1 to 604800. |
| `hash` | `hashed`, where the hash of the body is signed, or `unsigned`, where the payload is signed as `UNSIGNED-PAYLOAD`, as S3 presigns. |

The rules' `payload` is not read: a presigned request carries no header of
its own. Its `session` says whether a session token is signed in the query
or added to it after.

`expect.ok` holds `canonical_request`, `string_to_sign` and `url`: the URL
with the parameters after any it had, `X-Amz-Algorithm`, `X-Amz-Credential`,
`X-Amz-Date`, `X-Amz-Expires`, `X-Amz-Security-Token` where the token is
signed, `X-Amz-SignedHeaders`, then `X-Amz-Signature`, then
`X-Amz-Security-Token` where the token is added. They follow a `?`, or a `&`
where the URL has a query that does not end in either.

The kinds are those of `sign`, `bad_expires` for a time outside those
bounds, and `bad_url` for a URL with a fragment too.

## `preview`: a request as a signer with no keys writes it

Every key of `sign` but `credentials`, and three more:

| Key | What it holds |
|-----|---------------|
| `temporary` | `true` where the credentials are temporary, so a session token is written, empty; `false` where absent. |
| `expires`, `hash` | As in `presign`, where the URL is presigned; both or neither. |

The request's headers are its own, each plain. `expect.ok` holds `method`,
`url` and `headers`: the request as `sign` or `presign` writes it, with the
key's id, the session token and the signature each empty. In `sign`'s
`Authorization` that is `Credential=/<scope>` and `Signature=` with nothing
after it; in a presigned URL, `X-Amz-Credential=%2F<scope>`,
`X-Amz-Security-Token=` and `X-Amz-Signature=`.

Everything else is as `sign` and `presign` write it, so each case is one of
theirs with its credentials taken out.

The kinds are those of `sign`, and of `presign` where the URL is
presigned.

## `endpoint`: where a service is reached

`prefix`, the first label of the service's host; `region`; `given`, a
base URL, where one is; and `private`, `true` where the given URL is in a
private network, and otherwise left out. `expect.ok` is the base URL:
`given` without a `/` at its end, or `https://<prefix>.<region>.<suffix>`
with the DNS suffix of the region's partition. The kinds are `bad_name`
and `bad_url`.

A given URL is read as the `http` vectors read a base, byte by byte and kept as
written: it is `bad_url` where it is not `https://` or `http://` in lower case
followed by a host, holds a byte that is not printable ASCII, or has a login,
even an empty one, a port that is not digits or is past 65535, a query or a
fragment.

Plain HTTP reaches `localhost`, `127.0.0.1` or `[::1]` alone, in any case, and
any host where the URL is `private`. The host is not read further.

## `configured`: the endpoint the variables name

`service_id`, the service's identifier, and `variables`, the environment.
`expect.ok` is the URL `AWS_ENDPOINT_URL_<ID>` or else `AWS_ENDPOINT_URL`
names, `<ID>` being the identifier in capitals with `_` for each space and
`-`, or `null`: where neither is set or both are empty, or where
`AWS_IGNORE_CONFIGURED_ENDPOINT_URLS` is `true` in any case.

## `region`: the region the variables name

`variables`, the environment. `expect.ok` is the value of `AWS_REGION`, or
else of `AWS_DEFAULT_REGION`, a variable set and empty naming none. It is not
read further. The kind is `no_region`, where neither names one.

## `container_endpoint`: where a container's credentials are asked for

`variables`, the environment. The URL is `http://169.254.170.2` followed by
`AWS_CONTAINER_CREDENTIALS_RELATIVE_URI`, or else
`AWS_CONTAINER_CREDENTIALS_FULL_URI`, a variable set and empty naming none.
`expect.ok` holds `url`, as it is written, and `address`, the address its host
is where it is an IP address, as RFC 5952 writes one, or `null`.

The URL is read as `endpoint` reads a given one, but that a query is kept,
and its host as the URL Standard reads one. It is `https://` to any host, or
`http://` to `169.254.170.2`, `169.254.170.23`, `[fd00:ec2::23]`, a loopback
address or `localhost`.

The kinds are `unset`, where neither variable is set, and `not_allowed`, for
any other URL.

## `container_request`: a container's credentials asked for

`url`, read as `container_endpoint` reads one, and `token`, where the
endpoint is asked with one. `expect.ok` holds `method`, `GET`; `url`;
`headers`, `Authorization` with the token where there is one; `addresses`,
the address the request is held to, as `container_endpoint` names it, in a
list, or `null`; and `most`, 65536, the most bytes of the answer read.

The kinds are `not_allowed`, as in `container_endpoint`, and `unreadable`, for
a token that is empty, holds a byte that is not printable ASCII or a space,
or a space at an end.

## `container_answer` and `web_identity_answer`: credentials read

`status`, and `body`, the body as text, or `null` where it was longer than
was read. `expect.ok` holds `access_key_id`, `secret_access_key`,
`session_token`, `null` where there is none, and `until`, the instant they
expire at in RFC 3339, with the fraction of a second it has and no more, or
`null` where they do not.

A container's endpoint answers a JSON object of `AccessKeyId`,
`SecretAccessKey`, `Token` and `Expiration`, the last two where it has them;
a member that is `null` is one it does not have, and every other member is
passed over.

STS answers an `AssumeRoleWithWebIdentityResponse` whose
`AssumeRoleWithWebIdentityResult` holds `Credentials`, of `AccessKeyId`,
`SecretAccessKey`, `SessionToken` and `Expiration`, each the text between the
first `<name>` and the `</name>` after it, with no attribute.

The kinds are `unavailable`, for a status of 429 or of 500 and more, and, of
STS, an error document whose `Code` is `IDPCommunicationError`; `refused`, for
any other status that is no success; and `malformed`.

`malformed` is, of a container's endpoint, for a body that is no JSON object,
names a member twice at any depth, has no `AccessKeyId` or `SecretAccessKey`
or an empty one, holds one of the four as anything but a string, or an
`Expiration` that is no instant in RFC 3339; and, of STS, for a body that
holds no such result, or one of the four missing, empty, holding a `&` or a
`<`, or an `Expiration` that is no instant.

## `web_identity_request`: a role's credentials asked for with a token

`role_arn`, `session_name` and `token`; and `region` and `given`, where STS
is reached at a given URL, read as `endpoint` reads them, its prefix `sts`.

`expect.ok` holds:

- `method`, `POST`, and `url`, the endpoint's root;
- `headers`, `Content-Type: application/x-www-form-urlencoded; charset=utf-8`;
- `body`, `Action=AssumeRoleWithWebIdentity`, `RoleArn`, `RoleSessionName`,
  `Version=2011-06-15` and `WebIdentityToken`, joined by `&`, each value with
  every byte that is not unreserved written as `%` and two capital hexadecimal
  digits;
- `sealed` and `repeatable`, `true`, and `most`, 65536.

The request is not signed. The kinds are those of `endpoint`.

## `secret_request`: a secret asked for from Secrets Manager

| Key | What it holds |
|-----|---------------|
| `secret_id` | The secret's ARN or name. |
| `version_id`, `version_stage` | The version, or the stage, asked for, where one is. |
| `region`, `given` | The region, and the base URL Secrets Manager is reached at where one is given, read as `endpoint` reads them. |
| `credentials`, `now` | As in `sign`. |

The request is signed under the standard rules. `expect.ok` holds `method`,
`url` (the endpoint's root), `headers` (`Content-Type:
application/x-amz-json-1.1`, `X-Amz-Target: secretsmanager.GetSecretValue`,
then those the signer writes, as in `sign`), `body` (`SecretId`, then
`VersionId` and `VersionStage` where asked, as compact JSON), and the
`canonical_request` and `string_to_sign`.

The kinds are `bad_request`, for a secret's id that is empty or longer than
2048 characters, a version's id shorter than 32 or longer than 64, or a
stage empty or longer than 256, which is checked first, and those of
`endpoint`.

## `secret_answer`: Secrets Manager's answer read

`status` and `body`, the body as text, or `null` where it was longer than
was read, beside `most_bytes`, the most bytes of it that were read.
`expect.ok` holds `arn`, `name`, `version_id`, `version_stages` (a list,
empty where there is none), `text`, the `SecretString`, and `binary_base64`,
the `SecretBinary` written again in base64 with padding, each `null` where
the answer has none.

A member that is `null` is one the answer does not have.

The kinds are `refused`, `malformed` and `too_long`. `refused` is for a
status that is no success, whatever the body.

`malformed` is for a body that is no JSON object, names a member twice at
any depth, holds `ARN`, `Name`, `VersionId`, `SecretString` or
`SecretBinary` as anything but a string or `VersionStages` as anything but a
list of strings, a `SecretBinary` that is not base64, or neither value.
Every other member, such as `CreatedDate`, is passed over.

`too_long` is for a body longer than was read or than 512 KiB, with
`most_bytes` beside it: the least of the two, the limit that held.

No case holds a body longer than 512 KiB, as it would be a file of that
size.

## `secret_values`: the named values a secret holds

As `secret_answer`, and the `SecretString` then read as one JSON object of
names and values. `expect.ok` is that object with each value as text: a
string as it reads, and a number, `true` and `false` as their JSON text
is written, as `1.50` is `"1.50"`.

The kinds are those of `secret_answer`; `not_an_object`, where the answer
holds no `SecretString`, or one that is no JSON object or names a member
twice; and `not_text`, where a member's value is `null`, a list or an
object.

## `lambda_request`: an event read as a request of payload 2.0

`event`, the event's text, and `limits`, where it is read within others
than 6 MiB and 128 levels: `bytes` and `depth`, the outermost value being
the first level. `expect.ok` holds:

| Key | What it holds |
|-----|---------------|
| `method` | `requestContext.http.method`. |
| `path`, `query` | `rawPath`, `/` where it is missing, and `rawQueryString`, `null` where it is missing or empty. |
| `headers` | `[name, value]` pairs: the members of `headers` in order but `cookie` in any case, then one `cookie`, where there is one, of those members' values and then the `cookies`, joined by `; `. |
| `body_base64` | The body's bytes, read from base64 where `isBase64Encoded` is `true`. |
| `source_ip` | `requestContext.http.sourceIp`, written as an address is written (RFC 5952 for IPv6), or `null`. |
| `request_id` | `requestContext.requestId`, or `null`. |
| `written` | The request written again as an event: `version`, `routeKey` (`$default`), `rawPath`, `rawQueryString`, `cookies` where there are any, each pair of a `cookie` header parted at `;` with space and tabs around it taken off, `headers`, each name once in lower case in the order it first comes with its values joined by `,`, `cookie` left out, `requestContext` with `http`'s `method`, `path` and `sourceIp` where there is one, `requestId` where there is one, `routeKey` and `stage`, then `body`, as text where it is UTF-8 and in base64 where it is not, and `isBase64Encoded`. Compact, each string written as `JSON.stringify` writes it. |
| `shown` | `written` as it is shown: `[REDACTED]` in place of each of `rawPath` and `path`, `rawQueryString`, each cookie, `body`, and each header's value where one of its values is not one of a header known to carry no secret: `allow`, `content-encoding`, `content-length`, `content-type`, `date`, `deprecation`, `last-modified`, `retry-after` and `sunset`. |

A member that is `null` is one the event does not have. Reading `written`
again gives the same answer.

The kinds are `too_large`, for an event longer than the limits' bytes;
`unreadable`, for one that is not UTF-8 or not JSON; `too_deep`; `repeated`,
for a member named twice at any depth; and `not_http`, for one that is no
object with `version` `2.0` and a `requestContext.http.method` that is a
string.

The last is `malformed`, for a member of another type than Lambda writes, a
method that is not capital ASCII letters, a source that is no IP address, or
a body said to be base64 that is not.

## `lambda_response`: a response written as payload 2.0

`status`, `headers` as `[name, value]` pairs, each held as a secret unless it
is one of the headers `shown` names in `lambda_request`, and `body_base64`.
`expect.ok` holds `written`: `statusCode`, `headers` written as a request's
are, but with `set-cookie` left out in place of `cookie`, then `cookies`,
each `Set-Cookie` value where there are any, then `body` and
`isBase64Encoded` as a request's; and `shown`, as a request's.

The kind is `bad_status`, for a status below 100 or past 599.

## `s3_request`: an object of S3's asked for, or the keys of a bucket

| Key | What it holds |
|-----|---------------|
| `operation` | `get`, `get_piece`, `head`, `put`, `put_absent`, `put_as`, `delete` or `list`; or, of an object in parts, `begin`, `put_part`, `join`, `let_go` or `uploads`. |
| `bucket`, `key` | The bucket's name, and the object's key, which `list` has none of, nor `uploads` unless it goes on after one. |
| `region`, `given` | The region, and the base URL S3 is reached at where one is given, read as `endpoint` reads them, its prefix `s3`. |
| `most` | For `get`, the most bytes of the object that are read. |
| `body` | For `put` and `put_absent`, what the object is to hold, as text. |
| `media_type` | For `put_as`, what the object is kept as, read and refused as in `s3_form`, with `${` taken. |
| `upload` | For `put_part`, `join` and `let_go`, what S3 calls the upload; for `uploads`, the one of `key` it goes on after. |
| `number`, `tags` | For `put_part`, the number of the part, and for `join`, the tag of each part in the order of their numbers. |
| `prefix`, `after` | For `list` and `uploads`, what the keys begin with, and for `list`, what they sort after, left out where that is nothing. |
| `tag`, `first`, `last` | For `get_piece`, the entity tag the object is to have, and the first and the last byte that are read of it. |
| `deep` | For `list`, whether a key with a `/` after the prefix is named itself, and not by what it begins with. |

The request is not signed: it is signed as any other, under S3's rules.

`expect.ok` holds `method`; `url`, the endpoint, `/`, the bucket, `/`, and
the key with each byte that is not unreserved written as `%` and two capital
hexadecimal digits, each `/` kept; `headers`; and `body`, the body as text,
empty but for `put` and `put_absent`.

The headers are `Content-Type: application/octet-stream` for `put`, that and
`If-None-Match: *` for `put_absent`, the `media_type` as the `Content-Type`
for `put_as`, a `Range` of the bytes and an `If-Match` of the `tag` for
`get_piece`, and none otherwise.

Beside them are `sealed`, whether the body is shown by its length alone, as
`put`'s is; and `most`, the most bytes of the answer read: 8192, or `get`'s
`most` or the bytes of a `get_piece` where that is more.

`repeatable` is whether it is said to be sent again where it went unanswered,
as `put` and `delete` are. `put_absent` is not: sent again, it is answered
that an object is there, which may be its own.

The kinds are those of `endpoint`, which is read first; then
`bad_bucket`, for a bucket's name that is not 3 to 63 bytes of lower-case
ASCII letters, digits, `.` and `-` beginning and ending with a letter or a
digit; then `bad_key`, for a key that is empty, longer than 1024 bytes, or
has a segment that is `.` or `..`.

For `list`, `url` is the endpoint, `/`, the bucket and a query: its names
in the order of their bytes, as they are signed, `delimiter=%2F` where
`deep` is `false`, `encoding-type=url`, `list-type=2`, `max-keys=1000`,
`prefix`, and `start-after` where `after` is not empty, each value
escaped as a key is. `most` is 4194304, and `bad_key` is for a `prefix`
longer than 1024 bytes or an `after` longer than 1028.

An upload in parts adds a query to the key's URL, its names in the order of
their bytes: `uploads=` for `begin`, `partNumber` and `uploadId` for
`put_part`, and `uploadId` alone for `join` and `let_go`. `uploads` asks the
bucket, with `encoding-type=url`, `key-marker`, `max-uploads=1000`,
`prefix`, `upload-id-marker` and `uploads=`, the two markers left out at the
start, and `bad_key` is for a `prefix` longer than 1024 bytes.

`begin` is said to be `application/octet-stream`. `join` sends the document
that names each part and its tag, `&`, `<` and `>` escaped, as
`application/xml`. `put_part` is sealed, and it and `let_go` are repeatable.
`bad_part` is for a number that is not 1 to 10000, and a `join` of no part or
of more than those.

## `s3_answer`: S3's answer read

The input holds:

- `operation`, as in `s3_request`, or, of an answer to `head`, `modified`, read
  for when the object was last put, or `stored`, for all it says of it;
- `status`;
- `body`, the body as text, or `null` where it was longer than the request
  read;
- `most`, for `get`;
- `last_modified`, `etag`, `content_length` and `content_range`, the answer's
  headers of those names where it has them;
- `tag`, `first` and `last`, for `get_piece`, what was asked for.

`expect.ok` holds, by operation:

- `get`: `object`, the object as text, or `null` where the key holds none;
- `get_piece`: `piece`, the bytes as text;
- `head`: `found`;
- `stored`: `stored`, the object's `length`, its `tag` and when it was
  `modified`, `null` where S3 does not say, or `null` where the key holds none;
- `put` and `delete`: `done`, `true`;
- `put_absent`: `put`, which is `false` where the status is `412`, an
  object being there;
- `modified`: `modified`, the instant in RFC 3339, or `null` where the key
  holds no object;
- `list`: `keys`, each `Key` of the `Contents` of a `ListBucketResult`;
  `prefixes`, each `Prefix` of its `CommonPrefixes`; and `more`, the last
  of them all in the order of their bytes where `IsTruncated` is `true`,
  and `null` where it is `false`;
- `begin`: `upload`, the `UploadId` of an `InitiateMultipartUploadResult`;
- `put_part`: `tag`, the `ETag`;
- `join`: `done`, `true`, where the body holds a
  `CompleteMultipartUploadResult`: S3 may answer `200` and fail in the body;
- `let_go`: `done`, `true`, also of an upload S3 does not know, a `404`
  whose code is `NoSuchUpload`;
- `uploads`: `uploads`, the `key`, the `upload` and when it was `begun` of each
  `Upload` of a `ListMultipartUploadsResult`.

An object `stored` with no `Content-Length` or no strong `ETag` is the error
`unversioned`. A `get_piece` answered `412`, `404` for its key, or with another
`ETag` is `changed`, and one answered with other bytes than those asked for is
`bad_piece`.

A `begin` or a `put_part` that names no upload or no tag is the error
`bad_part`, and an answer to `uploads` that is no such listing, whole, is
`bad_listing`.

A name of a listing is read as a URL escapes it, a `+` as a space and a
`%` with two hexadecimal digits as a byte, where the answer holds
`<EncodingType>url</EncodingType>`, and as it stands otherwise.

An answer to `modified` that is an object with no `Last-Modified`, or one
that is no HTTP date, is the error `undated`.

A body names a code and says something only where it is S3's error
document: what is between its first `<Error>` and the `</Error>` after
it. Its code is the text between the first `<Code>` in it and the
`</Code>` after it, where that is 1 to 64 ASCII letters and digits, and
what it says the text of its `<Message>`, where that is not empty. A
body that is no error document, such as a proxy's page, says nothing.

A `404` to `get` is a key that is not there unless its body names a code
other than `NoSuchKey`; a `404` to `head` is one whatever it says, as an
answer to `HEAD` has no body. Any status from 200 to 299 is a success.

The kinds are `refused`, for any other status, with `status` beside it,
`code` where the body names one, and `said` where it says something; and
`too_large`, for an object of `get` longer than `most`, or longer than
was read, with `most_bytes` beside it: the least of `most` and what was
read, the limit that held. A body that is `null` was read within no
limit of its own, so its case's `most` is the one that held.

An answer to `list` with a status of success is the error `bad_listing`
where it is no listing read whole:

- it has no body, or no `<ListBucketResult` with a `</ListBucketResult>`
  after it;
- its `IsTruncated` is not `true` or `false`;
- a `Contents` or a `CommonPrefixes` does not end, or has no `Key` or
  `Prefix` that does;
- a name holds a `&` or a `<`, an escape that is no `%` and two
  hexadecimal digits, or bytes that are no UTF-8;
- it holds more, and names nothing.

## `policy`: a POST policy, signed

`url`, where the form is posted; `policy`, the policy in base64; and
`credentials`, `region` and `now` as in `sign`, the service being `s3`.
`expect.ok` is the signature, in lower-case hexadecimal: the HMAC-SHA256 of
`policy` as it stands under the key of the day `now` is in.

The kinds are `bad_url` and `misdirected`, as in `sign`.

## `s3_form`: a form that uploads one object

| Key | What it holds |
|-----|---------------|
| `bucket`, `key` | The bucket's name, and the object's key. |
| `media_type` | What the object is kept as. |
| `most` | The most bytes it may hold. |
| `sha256` | The SHA-256 of its bytes in hexadecimal, where the form is held to one. |
| `region`, `given` | The region, and the base URL S3 is reached at where one is given, read as `endpoint` reads them, its prefix `s3`. |
| `credentials`, `now` | As in `sign`. |
| `expires` | How many seconds the form holds, from 1 to 604800. |

`expect.ok` holds `url`, the endpoint, `/` and the bucket; `fields`, the
form's fields as `[name, value]` pairs in order; and `policy`, the text the
field `policy` holds in base64.

The fields are `key`; `Content-Type`; `x-amz-checksum-algorithm`, `SHA256`,
and `x-amz-checksum-sha256`, the checksum in base64, where there is one;
`x-amz-algorithm`, `x-amz-credential` and `x-amz-date`;
`x-amz-security-token` where there is a token; `policy`; and
`x-amz-signature`, as `policy` signs it.

The policy is compact JSON: `expiration`, `now` in whole seconds and
`expires` after it, written `YYYY-MM-DDTHH:MM:SS.000Z`; and `conditions`, an
object of `bucket`, one of each field before `policy` in their order, and
`["content-length-range",0,<most>]`. Each text is written as
`JSON.stringify` writes it, and a `$` in one as `\u0024`.

A media type is read as RFC 9110 writes one, and written again as the `http`
vectors of `media/` write it.

The kinds are those of `endpoint`; `bad_bucket`; `bad_key`, as in
`s3_request` and for a key that holds `${`; `bad_media_type`, for one that is
none, holds a character that is not printable ASCII, or holds `${`;
`bad_expires`; and `misdirected`, told in that order.

## `error_name`: the error a refusal of AWS's names

What every client of a service of AWS's JSON protocols keeps of a
refusal: the name of its error, and nothing of its message, which may
quote the request's session token.

| Key | What it holds |
|-----|---------------|
| `header` | The `X-Amzn-ErrorType` the refusal answered with, where it did. |
| `body` | Its body, as text; absent where it was longer than was read. |

The name is the header where there is one, else the body's `__type`, else
its `code`, each where it is text in a JSON object of at most 65536 bytes
and 8 levels that names no member twice. It is cut before a `:` and after
a `#`. A header that names nothing is not passed over for the body.

`expect.ok` is the name, where it is ASCII letters and digits alone, from 1
to 64 bytes, and `null` where there is none.

## Where the cases come from

`sign/suite/` is the Signature Version 4 test suite AWS publishes, from
[awslabs/aws-c-auth](https://github.com/awslabs/aws-c-auth/tree/3281f8692e6fd10562c4585a4dded5c16b322698/tests/aws-signing-test-suite/v4),
under the Apache License 2.0, whose text and notice are beside it.

Each case is its `request.txt` and `context.json` as an input, with the URL
made of its `Host` header and request line, and its header-signed results as
the answer. The suite escapes a path once, so its cases do. Every case of
the suite is taken, the two that sign a session token,
`get-vanilla-with-session-token` and `post-sts-header-before`, among them.

Whole, each token reads as a credential to a scanner of secrets, and
gitleaks (`.gitleaks.toml`) leaves these cases out as it leaves out every
vector.

`presign/suite/` is the same suite's presigned, query-string results for the
same cases, under the same licence, written by `convert.py` beside them from
a checkout of the suite and `sign/suite/`. A URL's parameters have the values
the suite's `query-signed-request.txt` gives them, in the order above.

`presign/s3/documented-example` is the presigned URL AWS documents for S3, in
*Authenticating Requests: Using Query Parameters* of the S3 API reference.

`policy/documented-example` is the policy and the signature of *Example:
Browser-Based Upload using HTTP POST*, in the *Amazon S3 Developer Guide*.

`preview/` is written from cases of `sign/` and `presign/`, each with its
credentials taken out of its input and its answer. `preview/suite/` and
`preview/presigned/suite/` are so written from the suite's, under the same
licence, whose text and notice are beside them, and
`preview/presigned/s3-documented-example` from the example AWS documents.

`secrets/request/documented`, `secrets/answer/documented` and
`secrets/values/documented` are the request and the answer of the example in
the reference of `GetSecretValue`, in the *AWS Secrets Manager API
Reference*; `secrets/values/rds-postgres`, `documentdb` and
`active-directory-keytab` are the forms *JSON structure of AWS Secrets
Manager secrets*, in its user guide, gives a secret.

The error documents of `s3/answer/` are written as the *Error responses*
page of the *Amazon S3 API Reference* writes one, and its listings as the
page of *ListObjectsV2* does.

`lambda/request/function-url-documented` is the request payload of *Invoking
Lambda function URLs*, in the *AWS Lambda Developer Guide*, as it is written
there, and `lambda/request/http-api-documented` that of payload 2.0 in
*Create AWS Lambda proxy integrations for HTTP APIs*, in the *Amazon API
Gateway Developer Guide*; `lambda/response/documented-cookies` is the
response with cookies of the first.

Every other case is this repository's own, and its answer was computed by a
second implementation, of the signature and of the readers and writers,
written apart from the crate's.
