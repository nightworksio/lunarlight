# The `aws` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

`input` has one key that says what is asked. The cases of `sign/`,
`presign/`, `endpoint/` and `configured/` ask what the directory is named;
`secrets/request/` asks `secret_request`, `secrets/answer/`
`secret_answer` and `secrets/values/` `secret_values`.

## `sign`: a request, signed

| Key | What it holds |
|-----|---------------|
| `method` | The method, in capitals. |
| `url` | The request's URL. Its path and query are signed as they are written, and its host as a client reads it. |
| `headers` | The request's headers, in order, as `[name, value]` pairs. |
| `body` | The body, as text. |
| `credentials` | `access_key_id`, `secret_access_key`, and `session_token` where the credentials are temporary. |
| `region`, `service` | What the signature is scoped to. |
| `now` | The instant it is signed at, in RFC 3339. |
| `rules` | `path`: `normalized` or `as_written`. `escaping`: `once` or `twice`. `payload`: `signed`, or `sent` in `X-Amz-Content-Sha256` as well. `session`: where a session token goes, `signed`, or `added` after the signature is made. |

`expect.ok` holds `canonical_request` and `string_to_sign`, the two steps the
signature is made from, and `headers`, every header of the signed request in
order: the request's own, less those the signer writes, then `X-Amz-Date`,
`X-Amz-Content-Sha256` where the payload is sent, `X-Amz-Security-Token` where
there is a token, and `Authorization`.

The kinds are `bad_url`, for a URL that is not one of a host over HTTP or
HTTPS, and `bad_name`, for a region or a service that is not written with
ASCII letters, digits and `-` alone.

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

## `endpoint`: where a service is reached

`prefix`, the first label of the service's host; `region`; and `given`, a
base URL, where one is. `expect.ok` is the base URL: `given` without a `/` at
its end, or `https://<prefix>.<region>.<suffix>` with the DNS suffix of the
region's partition. The kinds are `bad_name` and `bad_url`. A given URL is
read as the `http` vectors read a base with plain HTTP allowed, byte by
byte and kept as written: it is `bad_url` where it is not `https://` or
`http://` in lower case followed by a host, holds a byte that is not
printable ASCII, or has a login, even an empty one, a port that is not
digits or is past 65535, a query or a fragment. The host is not read
further.

## `configured`: the endpoint the variables name

`service_id`, the service's identifier, and `variables`, the environment.
`expect.ok` is the URL `AWS_ENDPOINT_URL_<ID>` or else `AWS_ENDPOINT_URL`
names, `<ID>` being the identifier in capitals with `_` for each space and
`-`, or `null`: where neither is set or both are empty, or where
`AWS_IGNORE_CONFIGURED_ENDPOINT_URLS` is `true` in any case.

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

`status` and `body`, the body as text. `expect.ok` holds `arn`, `name`,
`version_id`, `version_stages` (a list, empty where there is none), `text`,
the `SecretString`, and `binary_base64`, the `SecretBinary` written again in
base64 with padding, each `null` where the answer has none. A member that is
`null` is one the answer does not have.

The kinds are `refused`, for a status that is no success, whatever the
body; `malformed`, for a body that is no JSON object, names a member twice at
any depth, holds `ARN`, `Name`, `VersionId`, `SecretString` or
`SecretBinary` as anything but a string or `VersionStages` as anything but
a list of strings, a `SecretBinary` that is not base64, or neither value;
every other member, such as `CreatedDate`, is passed over;
and `too_long`, for a body longer than 512 KiB, which no case holds, as it
would be a file of that size.

## `secret_values`: the named values a secret holds

As `secret_answer`, and the `SecretString` then read as one JSON object of
names and values. `expect.ok` is that object with each value as text: a
string as it reads, and a number, `true` and `false` as their JSON text
is written, as `1.50` is `"1.50"`.

The kinds are those of `secret_answer`; `not_an_object`, where the answer
holds no `SecretString`, or one that is no JSON object or names a member
twice; and `not_text`, where a member's value is `null`, a list or an
object.

## Where the cases come from

`sign/suite/` is the Signature Version 4 test suite AWS publishes, from
[awslabs/aws-c-auth](https://github.com/awslabs/aws-c-auth/tree/3281f8692e6fd10562c4585a4dded5c16b322698/tests/aws-signing-test-suite/v4),
under the Apache License 2.0, whose text and notice are beside it. Each case
is its `request.txt` and `context.json` as an input, with the URL made of its
`Host` header and request line, and its header-signed results as the answer.
The suite escapes a path once, so its cases do. Its two cases that sign a
session token, `get-vanilla-with-session-token` and `post-sts-header-before`,
are not taken: whole, each token reads as a credential to a scanner of
secrets, so the crate's unit tests hold them in parts.

`presign/suite/` is the same suite's presigned, query-string results for the
same cases, under the same licence, written by `convert.py` beside them from
a checkout of the suite and `sign/suite/`. A URL's parameters have the values
the suite's `query-signed-request.txt` gives them, in the order above.

`presign/s3/documented-example` is the presigned URL AWS documents for S3, in
*Authenticating Requests: Using Query Parameters* of the S3 API reference.

`secrets/request/documented`, `secrets/answer/documented` and
`secrets/values/documented` are the request and the answer of the example in
the reference of `GetSecretValue`, in the *AWS Secrets Manager API
Reference*; `secrets/values/rds-postgres`, `documentdb` and
`active-directory-keytab` are the forms *JSON structure of AWS Secrets
Manager secrets*, in its user guide, gives a secret.

Every other case is this repository's own, and its answer was computed by a
second implementation, of the signature and of the reader, written apart
from the crate's.
