/*
 * The engines of Lunarlight as a C ABI, written by cbindgen from
 * bindings/c (lunarlight-c), whose README says how every function is
 * called. In short: input is lent as a pointer and a length; answers are
 * written through out-parameters, over what they hold without reading it;
 * a LunarlightBuffer is freed with lunarlight_buffer_free, a handle with
 * its own _free, and a LunarlightFailure with lunarlight_failure_free; a
 * LunarlightStr is the library's, and never freed. Every pointer is null
 * or valid for what it is. .github/scripts/c.sh header writes this file
 * again.
 */

#ifndef LUNARLIGHT_H
#define LUNARLIGHT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// The most random bytes a span draws: a trace's id and its own. Written
// out, as cbindgen writes a number and no path, and held to the bridge's.
#define LUNARLIGHT_TRACE_MOST_DRAWN 24

// What a call comes to.
typedef enum LunarlightStatus {
  // It answered, through its out-parameters.
  LUNARLIGHT_STATUS_DONE = 0,
  // It failed, and wrote why into the failure it was handed, where it
  // was handed one. Its out-parameters are as they were.
  LUNARLIGHT_STATUS_FAILED = 1,
  // It asks the host a question, through the task it wrote, and goes on
  // when the task is answered.
  LUNARLIGHT_STATUS_ASKS = 2,
} LunarlightStatus;

// What an `Accept-Language` header asks for.
typedef struct LunarlightAcceptLanguage LunarlightAcceptLanguage;

// Which values are held to their shape alone.
typedef struct LunarlightAlike LunarlightAlike;

// Recorded HTTP exchanges.
typedef struct LunarlightCassette LunarlightCassette;

// A sum that only ever grows, told by its attributes.
typedef struct LunarlightCounter LunarlightCounter;

// A policy of where a connection may be made.
typedef struct LunarlightEgress LunarlightEgress;

// What looks for known secrets, however a text writes them.
typedef struct LunarlightGate LunarlightGate;

// What is measured of each piece of work, in buckets.
typedef struct LunarlightHistogram LunarlightHistogram;

// An ID token that was checked. What it says is asked for, and never
// shown.
typedef struct LunarlightIdToken LunarlightIdToken;

// Values learned while the process runs, removed by the redactor it hands
// out.
typedef struct LunarlightLearned LunarlightLearned;

// What writes a service's log records and keeps them until the host
// sends them.
typedef struct LunarlightLogger LunarlightLogger;

// A message that was read, and has nothing wrong with it.
typedef struct LunarlightMessage LunarlightMessage;

// What counts and measures a service's work.
typedef struct LunarlightMeter LunarlightMeter;

// What a `Plural-Forms` field says.
typedef struct LunarlightPluralForms LunarlightPluralForms;

// The plural rules of a locale, cardinal (`1 file`) or ordinal (`1st`).
typedef struct LunarlightPluralRules LunarlightPluralRules;

// What someone asks for: a language tag, or a pattern of one.
typedef struct LunarlightRange LunarlightRange;

// A recorder, which sends each request through the host's own client and
// records it with what came of it.
typedef struct LunarlightRecorder LunarlightRecorder;

// A redactor, made once from its rules and used for every text.
typedef struct LunarlightRedactor LunarlightRedactor;

// A cassette played back, which answers each request with what was
// recorded for the request it matches.
typedef struct LunarlightReplay LunarlightReplay;

// What a doctor found, made once and rendered as often as it is asked.
typedef struct LunarlightReport LunarlightReport;

// A secret's value, with the name its configuration gives it where it has
// one.
typedef struct LunarlightSecret LunarlightSecret;

// Secrets the library answered, in their order: what a redactor takes
// out of a text, or a value's spellings. The host takes each as a handle
// of its own with [`lunarlight_secret_list_secret`], and frees the list.
typedef struct LunarlightSecretList LunarlightSecretList;

// One piece of work a tracer began. What it is told is kept once it ends.
typedef struct LunarlightSpan LunarlightSpan;

// A chunked scrubber, which answers as the text does wherever its input
// is cut.
typedef struct LunarlightStream LunarlightStream;

// A well-formed language tag (RFC 5646), such as `nl-BE`.
typedef struct LunarlightTag LunarlightTag;

// An operation that asks the host, waiting for its answer: writing a
// message with the application's own functions, accepting a delivery
// once, looking a name up for the address check, or sending a request a
// recorder records.
typedef struct LunarlightTask LunarlightTask;

// A clock the host tells the time, since it cannot be called back: it sets
// the time before it calls in, and every handle of the values learned that
// was handed it tells the same.
typedef struct LunarlightTold LunarlightTold;

// A collector's address for one signal, how what is sent to it is
// written, and the headers each request to it carries, held as secrets.
typedef struct LunarlightTraceEndpoint LunarlightTraceEndpoint;

// Records taken from a tracer, a meter or a logger, written as the
// request that sends them.
typedef struct LunarlightTraceExport LunarlightTraceExport;

// What begins spans and keeps them until the host sends them.
typedef struct LunarlightTracer LunarlightTracer;

// A delivery that is its vendor's.
typedef struct LunarlightVerified LunarlightVerified;

// A time zone.
typedef struct LunarlightZone LunarlightZone;

// Bytes the library hands over, which the host gives back with
// [`lunarlight_buffer_free`]. A buffer whose `ptr` is null holds nothing:
// an answer that may be absent is absent, and an empty answer is a buffer
// of length 0 whose `ptr` is not null.
typedef struct LunarlightBuffer {
  // The first byte.
  uint8_t *ptr;
  // How many bytes there are.
  size_t len;
} LunarlightBuffer;

// Text the library keeps, which the host reads and never frees: a name of
// every language's, such as a failure's kind, which lasts as long as the
// library, or a task's question, which lasts as long as its task.
typedef struct LunarlightStr {
  // The first byte of the UTF-8.
  const uint8_t *ptr;
  // How many bytes there are.
  size_t len;
} LunarlightStr;

// Why a call failed: its kind, the name every language shares; its
// message, which names no secret it was given; its detail, a JSON object
// of what else it says by name, empty for most; and what the engine's
// error said in no language, where it is said by a message of its
// catalog. The host frees the message, the detail and what was said with
// [`lunarlight_failure_free`].
//
// A failure is written over without being read, as every out-parameter
// is, so a host frees what one held before it hands it to another call.
typedef struct LunarlightFailure {
  // The kind, which the library keeps.
  struct LunarlightStr kind;
  // What went wrong, in words.
  struct LunarlightBuffer message;
  // What else it says, as a JSON object.
  struct LunarlightBuffer detail;
  // What the engine's error said in no language, as a JSON object,
  // `{"id", "arguments"}`, with each private argument `null`: a host
  // says it in a language of its own. It holds nothing, its `ptr` null,
  // where the error is said in words alone.
  struct LunarlightBuffer said;
} LunarlightFailure;



#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

// The components this build carries, each with its version, as JSON.
enum LunarlightStatus lunarlight_versions(struct LunarlightBuffer *out,
                                          struct LunarlightFailure *failure);

// A buffer of `len` bytes, each 0, for a host that cannot reach the
// library's memory otherwise, as a host of the WebAssembly build cannot:
// it writes its input there, lends it to a call, and frees it. A length
// no buffer can be made of is the host's mistake, and refused.
enum LunarlightStatus lunarlight_buffer_new(size_t len,
                                            struct LunarlightBuffer *out,
                                            struct LunarlightFailure *failure);

// Frees the buffer of `len` bytes at `ptr` the library handed over,
// writing 0 over each byte first: an answer may hold a secret, as what
// `lunarlight_secret_expose` answers does. A null `ptr` is nothing to
// free.
//
// # Safety
//
// `ptr` and `len` are a buffer the library handed over, which is not used
// again, or `ptr` is null.
void lunarlight_buffer_free(uint8_t *ptr, size_t len);

// Frees the message, the detail and what was said of `failure`, and
// leaves it holding nothing. A null `failure` is nothing to free.
//
// # Safety
//
// `failure` is one the library wrote, whose buffers are not used again.
void lunarlight_failure_free(struct LunarlightFailure *failure);

// The cassette the text of a file at `text` holds, read within the limits
// the JSON at `limits` writes.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_cassette_read(const uint8_t *text,
                                               size_t text_len,
                                               const uint8_t *limits,
                                               size_t limits_len,
                                               struct LunarlightCassette **out,
                                               struct LunarlightFailure *failure);

// What the cassette holds, as JSON.
enum LunarlightStatus lunarlight_cassette_exchanges(const struct LunarlightCassette *cassette,
                                                    struct LunarlightBuffer *out,
                                                    struct LunarlightFailure *failure);

// The text of the cassette's file, as every implementation writes it.
enum LunarlightStatus lunarlight_cassette_written(const struct LunarlightCassette *cassette,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The cassette, scrubbed by the scrub the JSON at `scrub` writes, each
// secret it names the one at its place among the handles of `secrets`,
// which are lent for the call. The cassette is lent and not given: it is
// still the host's after.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_cassette_scrubbed(const struct LunarlightCassette *cassette,
                                                   const uint8_t *scrub,
                                                   size_t scrub_len,
                                                   const struct LunarlightSecret *const *secrets,
                                                   size_t secrets_len,
                                                   struct LunarlightCassette **out,
                                                   struct LunarlightFailure *failure);

// Frees `_cassette`. A null `_cassette` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_cassette_free(struct LunarlightCassette *_cassette);

// A replay of `cassette` by the rules the JSON at `rules` writes. The
// cassette is lent and not given: it is still the host's after.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_replay_new(const struct LunarlightCassette *cassette,
                                            const uint8_t *rules,
                                            size_t rules_len,
                                            struct LunarlightReplay **out,
                                            struct LunarlightFailure *failure);

// The answer to the request the JSON at `request` writes, each secret it
// names the one at its place among the handles of `secrets`, which are
// lent for the call: `{ "status", "headers", "body" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_replay_send(const struct LunarlightReplay *replay,
                                             const uint8_t *request,
                                             size_t request_len,
                                             const struct LunarlightSecret *const *secrets,
                                             size_t secrets_len,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// Whether each request was one the cassette holds, and each exchange that
// had to be asked for was: `DONE` where they were.
enum LunarlightStatus lunarlight_replay_finish(const struct LunarlightReplay *replay,
                                               struct LunarlightFailure *failure);

// Frees `_replay`. A null `_replay` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_replay_free(struct LunarlightReplay *_replay);

// A recorder of what the JSON at `recording` writes, each secret its
// scrub names the one at its place among the handles of `secrets`, which
// are lent for the call, reading the time from `told`, which the host
// tells before it calls in. The clock is lent: the host frees its handle
// as it would otherwise.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_recorder_new(const uint8_t *recording,
                                              size_t recording_len,
                                              const struct LunarlightSecret *const *secrets,
                                              size_t secrets_len,
                                              const struct LunarlightTold *told,
                                              struct LunarlightRecorder **out,
                                              struct LunarlightFailure *failure);

// Sends the request the JSON at `request` writes, each secret it names
// the one at its place among the handles of `secrets`, which are lent
// for the call, through the host's client, and records it: `ASKS` with
// the task that waits for the host's client written to `task`, and once
// it is answered `DONE` with the response written to `out`. The host
// sends the request it lent here, its secrets as it holds them. A request
// whose task is freed has no answer, and is left out of what is recorded.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_recorder_send(const struct LunarlightRecorder *recorder,
                                               const uint8_t *request,
                                               size_t request_len,
                                               const struct LunarlightSecret *const *secrets,
                                               size_t secrets_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightTask **task,
                                               struct LunarlightFailure *failure);

// What was recorded, scrubbed, as a cassette the host frees.
enum LunarlightStatus lunarlight_recorder_cassette(const struct LunarlightRecorder *recorder,
                                                   struct LunarlightCassette **out,
                                                   struct LunarlightFailure *failure);

// Frees `_recorder`, and what it recorded. A null `_recorder` is nothing to
// free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_recorder_free(struct LunarlightRecorder *_recorder);

// The events of the message whose headers are the JSON list of
// `[name, value]` at `headers` and whose body is at `body`, read within
// the limits the JSON at `limits` sets: `{ "mode", "events" }`. A document
// is the body of a message whose one header is its media type.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_cloudevents_received(const uint8_t *headers,
                                                      size_t headers_len,
                                                      const uint8_t *body,
                                                      size_t body_len,
                                                      const uint8_t *limits,
                                                      size_t limits_len,
                                                      struct LunarlightBuffer *out,
                                                      struct LunarlightFailure *failure);

// What is answered for each event of the batch the bytes at `document`
// write in JSON, read within the limits the JSON at `limits` sets, so that
// one that is none costs no other: `{ "events" }`, each `{ "event" }`, its
// parts, or `{ "refused" }`, the `kind`, the `message` and the `detail` of
// why it is none.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_cloudevents_each(const uint8_t *document,
                                                  size_t document_len,
                                                  const uint8_t *limits,
                                                  size_t limits_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The parts of the event the JSON at `event` writes as its parts, each
// held to its rule.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_cloudevents_checked(const uint8_t *event,
                                                     size_t event_len,
                                                     struct LunarlightBuffer *out,
                                                     struct LunarlightFailure *failure);

// The message that carries the events the JSON list at `events` writes as
// their parts, in the mode named at `mode`, `binary`, `structured` or
// `batched`: `{ "headers", "body" }`, the body in base64.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_cloudevents_message(const uint8_t *mode,
                                                     size_t mode_len,
                                                     const uint8_t *events,
                                                     size_t events_len,
                                                     struct LunarlightBuffer *out,
                                                     struct LunarlightFailure *failure);

// The report the JSON at `report` writes, each secret of its evidence the
// one at its place among the handles of `secrets`, which are lent for the
// call.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_report_new(const uint8_t *report,
                                            size_t report_len,
                                            const struct LunarlightSecret *const *secrets,
                                            size_t secrets_len,
                                            struct LunarlightReport **out,
                                            struct LunarlightFailure *failure);

// The report's status, the worst of its checks': `ok`, `warn`, `fail`, or
// `skip` where it has none or each was skipped. The library keeps it.
enum LunarlightStatus lunarlight_report_status(const struct LunarlightReport *report,
                                               struct LunarlightStr *out,
                                               struct LunarlightFailure *failure);

// The exit code the report calls for, where a warning exits with `warn`
// and a failure with `fail`: 0 where it holds or was skipped.
enum LunarlightStatus lunarlight_report_exit_code(const struct LunarlightReport *report,
                                                  uint8_t warn,
                                                  uint8_t fail,
                                                  uint8_t *out,
                                                  struct LunarlightFailure *failure);

// The report as lines for a person to read.
enum LunarlightStatus lunarlight_report_text(const struct LunarlightReport *report,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// The report as JSON, in the format `schemas/doctor-report.schema.json`
// describes.
enum LunarlightStatus lunarlight_report_json(const struct LunarlightReport *report,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// The report as annotations on a GitHub Actions run.
enum LunarlightStatus lunarlight_report_github(const struct LunarlightReport *report,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The report as the Markdown of a step's summary, within `within` bytes:
// 1048576, a MiB, for a summary as a runner takes one.
enum LunarlightStatus lunarlight_report_markdown(const struct LunarlightReport *report,
                                                 size_t within,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// The report as a SARIF 2.1.0 log, with a finding that points at no file
// put at the file the text at `unplaced` names, and every file written
// from the directory the text at `root` names: neither where its pointer
// is null.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_report_sarif(const struct LunarlightReport *report,
                                              const uint8_t *unplaced,
                                              size_t unplaced_len,
                                              const uint8_t *root,
                                              size_t root_len,
                                              struct LunarlightBuffer *out,
                                              struct LunarlightFailure *failure);

// The report as GitLab's Code Quality report, with a finding that points
// at no file put at the file the text at `unplaced` names, or nowhere
// where its pointer is null.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_report_code_quality(const struct LunarlightReport *report,
                                                     const uint8_t *unplaced,
                                                     size_t unplaced_len,
                                                     struct LunarlightBuffer *out,
                                                     struct LunarlightFailure *failure);

// The report as the annotations of a check run, JSON of each check that
// is one and the id of each that is none, with a finding that points at
// no file put at the file the text at `unplaced` names, or listed as
// unplaced where its pointer is null.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_report_annotations(const struct LunarlightReport *report,
                                                    const uint8_t *unplaced,
                                                    size_t unplaced_len,
                                                    struct LunarlightBuffer *out,
                                                    struct LunarlightFailure *failure);

// Frees `_report`. A null `_report` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_report_free(struct LunarlightReport *_report);

// The policy the JSON at `policy` writes.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_egress_new(const uint8_t *policy,
                                            size_t policy_len,
                                            struct LunarlightEgress **out,
                                            struct LunarlightFailure *failure);

// The dial the JSON at `dial` writes, as the policy lets it be made:
// `DONE` with `{ "host", "addresses" }` written to `out`, or `ASKS` with
// the task that waits for the host's resolver written to `task`. `secrets`
// are those the host writes once the connection is open, lent for the call:
// a dial that would take one where it is not bound to is refused with kind
// `misdirected`, before a name is looked up. A plain dial writes them once it
// is secured, unless its `cleartext` says that it writes them before. A host
// that writes one before TLS starts without saying so is not caught: refusing
// every plain dial would refuse `STARTTLS` with it.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_egress_dialing(const struct LunarlightEgress *egress,
                                                const uint8_t *dial,
                                                size_t dial_len,
                                                const struct LunarlightSecret *const *secrets,
                                                size_t secrets_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightTask **task,
                                                struct LunarlightFailure *failure);

// The WebSocket's handshake the JSON at `handshake` writes, as the policy
// lets it be sent, each secret of its URL and its headers the one at its
// place among the handles of `secrets`, which are lent for the call:
// `DONE` with `{ "url", "addresses" }` written to `out`, the URL plain or
// in pieces with each secret by its place, or `ASKS` with the task that
// waits for the host's resolver written to `task`. One that carries a secret
// bound to other hosts is refused with kind `misdirected`, before a name is
// looked up.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_egress_opening(const struct LunarlightEgress *egress,
                                                const uint8_t *handshake,
                                                size_t handshake_len,
                                                const struct LunarlightSecret *const *secrets,
                                                size_t secrets_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightTask **task,
                                                struct LunarlightFailure *failure);

// The ranges a policy refuses as internal, a JSON list of texts in CIDR
// notation, in the order of their addresses. An address is judged by
// `lunarlight_egress_dialing` and not by this list, as an IPv6 address
// that carries an IPv4 one is judged by the IPv4 one.
enum LunarlightStatus lunarlight_egress_ranges(struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// Frees `_egress`. A null `_egress` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_egress_free(struct LunarlightEgress *_egress);

// The playlist the bytes at `bytes` are, read with what the JSON at
// `options` writes: `{ "kind", "version", "tags", "addresses", "skipped",
// "variables" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_hls_read(const uint8_t *bytes,
                                          size_t bytes_len,
                                          const uint8_t *options,
                                          size_t options_len,
                                          const struct LunarlightSecret *const *secrets,
                                          size_t secrets_len,
                                          struct LunarlightBuffer *out,
                                          struct LunarlightFailure *failure);

// The same playlist written again, with every byte but its addresses as it
// was: the JSON list at `replace` has an entry for each address reading
// answers, in their order, null for one that is kept.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_hls_rewrite(const uint8_t *bytes,
                                             size_t bytes_len,
                                             const uint8_t *options,
                                             size_t options_len,
                                             const uint8_t *replace,
                                             size_t replace_len,
                                             const struct LunarlightSecret *const *secrets,
                                             size_t secrets_len,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// Every address a player might find in the bytes at `bytes`, whether or not
// they are a playlist, read with what the JSON at `options` writes: a JSON
// list of them, each as reading a playlist answers one.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_hls_every(const uint8_t *bytes,
                                           size_t bytes_len,
                                           const uint8_t *options,
                                           size_t options_len,
                                           const struct LunarlightSecret *const *secrets,
                                           size_t secrets_len,
                                           struct LunarlightBuffer *out,
                                           struct LunarlightFailure *failure);

// The same text written again, with every byte but those addresses as it
// was: the JSON list at `replace` has an entry for each, in their order,
// null for one that is kept.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_hls_rewrite_every(const uint8_t *bytes,
                                                   size_t bytes_len,
                                                   const uint8_t *options,
                                                   size_t options_len,
                                                   const uint8_t *replace,
                                                   size_t replace_len,
                                                   const struct LunarlightSecret *const *secrets,
                                                   size_t secrets_len,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// The attribute's value the text at `value` writes, by each type it reads
// as, or JSON's null where it is none.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_hls_value(const uint8_t *value,
                                           size_t value_len,
                                           struct LunarlightBuffer *out,
                                           struct LunarlightFailure *failure);

// The value of a `Range` that asks for the ranges the JSON list at `ranges`
// writes, each `{ "first", "last" }`, `{ "first" }` or `{ "suffix" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_http_write_range(const uint8_t *ranges,
                                                  size_t ranges_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The value of a `Range` at `field`, read: `{ "ranges", "written" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_http_read_range(const uint8_t *field,
                                                 size_t field_len,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// The value of a `Content-Range` at `field`, read: `{ "first", "last",
// "complete", "written" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_http_read_content_range(const uint8_t *field,
                                                         size_t field_len,
                                                         struct LunarlightBuffer *out,
                                                         struct LunarlightFailure *failure);

// How a server answers the request the JSON at `request` writes, `{ "method",
// "headers", "length" }`: `{ "status", "content_range", "part" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_http_answer_range(const uint8_t *request,
                                                   size_t request_len,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// Holds what came back, which the JSON at `came` writes, `{ "asked",
// "status", "headers" }`, to what was asked: `"whole"`, or the
// `Content-Range` of the part, and otherwise a failure of the answer's kind.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_http_received_range(const uint8_t *came,
                                                     size_t came_len,
                                                     struct LunarlightBuffer *out,
                                                     struct LunarlightFailure *failure);

// The tag the bytes at `text` write.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_tag_parse(const uint8_t *text,
                                           size_t text_len,
                                           struct LunarlightTag **out,
                                           struct LunarlightFailure *failure);

// The tag, as it is written.
enum LunarlightStatus lunarlight_tag_text(const struct LunarlightTag *tag,
                                          struct LunarlightBuffer *out,
                                          struct LunarlightFailure *failure);

// Its parts, as JSON.
enum LunarlightStatus lunarlight_tag_parts(const struct LunarlightTag *tag,
                                           struct LunarlightBuffer *out,
                                           struct LunarlightFailure *failure);

// The one form of the tags that mean the same (RFC 5646, 4.5).
enum LunarlightStatus lunarlight_tag_canonical(const struct LunarlightTag *tag,
                                               struct LunarlightTag **out,
                                               struct LunarlightFailure *failure);

// Asks the IANA registry whether each subtag exists: `DONE` where each
// does.
enum LunarlightStatus lunarlight_tag_validate(const struct LunarlightTag *tag,
                                              struct LunarlightFailure *failure);

// The tag with the script and region it leaves out, as CLDR finds them
// likely.
enum LunarlightStatus lunarlight_tag_maximize(const struct LunarlightTag *tag,
                                              struct LunarlightTag **out,
                                              struct LunarlightFailure *failure);

// The shortest tag that `lunarlight_tag_maximize` gives the same tag for.
enum LunarlightStatus lunarlight_tag_minimize(const struct LunarlightTag *tag,
                                              struct LunarlightTag **out,
                                              struct LunarlightFailure *failure);

// What CLDR calls the language in English, or nothing.
enum LunarlightStatus lunarlight_tag_english_name(const struct LunarlightTag *tag,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// What CLDR calls the language in that language, or nothing.
enum LunarlightStatus lunarlight_tag_own_name(const struct LunarlightTag *tag,
                                              struct LunarlightBuffer *out,
                                              struct LunarlightFailure *failure);

// The language the bytes at `name` are the English or the own name of,
// matched without case or accents, or a null handle where they name none.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_tag_named(const uint8_t *name,
                                           size_t name_len,
                                           struct LunarlightTag **out,
                                           struct LunarlightFailure *failure);

// Which way the language is written: `ltr` or `rtl`.
enum LunarlightStatus lunarlight_tag_direction(const struct LunarlightTag *tag,
                                               struct LunarlightStr *out,
                                               struct LunarlightFailure *failure);

// What is known of how the language addresses its reader, as JSON, with
// the words it does so with where it has them.
enum LunarlightStatus lunarlight_tag_addressing(const struct LunarlightTag *tag,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// The words of the text at `text` that address its reader, as JSON, each
// with where it is in bytes of the text.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_tag_address_marks(const struct LunarlightTag *tag,
                                                   const uint8_t *text,
                                                   size_t text_len,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// Frees `_tag`. A null `_tag` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_tag_free(struct LunarlightTag *_tag);

// Whether the bytes at `code` are a code of ISO 639-1, in any case.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_is_iso_639_1(const uint8_t *code,
                                                     size_t code_len,
                                                     bool *out,
                                                     struct LunarlightFailure *failure);

// The range the bytes at `text` write.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_range_parse(const uint8_t *text,
                                             size_t text_len,
                                             struct LunarlightRange **out,
                                             struct LunarlightFailure *failure);

// The range that asks for `tag` and what is more specific than it.
enum LunarlightStatus lunarlight_range_of(const struct LunarlightTag *tag,
                                          struct LunarlightRange **out,
                                          struct LunarlightFailure *failure);

// The range, as it is written.
enum LunarlightStatus lunarlight_range_text(const struct LunarlightRange *range,
                                            struct LunarlightBuffer *out,
                                            struct LunarlightFailure *failure);

// Whether `range` matches `tag`, by extended filtering (RFC 4647, 3.3.2).
enum LunarlightStatus lunarlight_range_matches(const struct LunarlightRange *range,
                                               const struct LunarlightTag *tag,
                                               bool *out,
                                               struct LunarlightFailure *failure);

// Frees `_range`. A null `_range` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_range_free(struct LunarlightRange *_range);

// The text at `text`, and what is left of it each time a subtag is dropped
// from its end, longest first, as a JSON list.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_shortened(const uint8_t *text,
                                                  size_t text_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The positions of the available tags of the JSON list at `available`
// that any range of the JSON list at `ranges` matches, as a JSON list.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_filter(const uint8_t *ranges,
                                               size_t ranges_len,
                                               const uint8_t *available,
                                               size_t available_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The position of the one available tag that is best for someone who asks
// for the ranges, their first choice first (RFC 4647, 3.4), or `null`, as
// JSON.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_lookup(const uint8_t *ranges,
                                               size_t ranges_len,
                                               const uint8_t *available,
                                               size_t available_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The tags to look for, most specific first, for someone who asks for the
// tags of the JSON list at `tags`, as a JSON list of texts.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_fallbacks(const uint8_t *tags,
                                                  size_t tags_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// What the `Accept-Language` header whose value is at `header` asks for.
// It is never refused: an entry that cannot be read is passed over.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_accept_language_read(const uint8_t *header,
                                                      size_t header_len,
                                                      struct LunarlightAcceptLanguage **out,
                                                      struct LunarlightFailure *failure);

// The ranges that are asked for, the most wanted first, as a JSON list.
enum LunarlightStatus lunarlight_accept_language_ranges(const struct LunarlightAcceptLanguage *accept,
                                                        struct LunarlightBuffer *out,
                                                        struct LunarlightFailure *failure);

// The ranges that are not acceptable, as a JSON list.
enum LunarlightStatus lunarlight_accept_language_refused(const struct LunarlightAcceptLanguage *accept,
                                                         struct LunarlightBuffer *out,
                                                         struct LunarlightFailure *failure);

// The position of the one tag of the JSON list at `available` that is
// best, among those that are not refused, or `null`, as JSON.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_accept_language_lookup(const struct LunarlightAcceptLanguage *accept,
                                                        const uint8_t *available,
                                                        size_t available_len,
                                                        struct LunarlightBuffer *out,
                                                        struct LunarlightFailure *failure);

// Frees `_accept`. A null `_accept` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_accept_language_free(struct LunarlightAcceptLanguage *_accept);

// The language the bytes at `text` spell in the system named at
// `spelling`: `posix`, `android`, `underscored` or `bcp47`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_read_spelled(const uint8_t *spelling,
                                                     size_t spelling_len,
                                                     const uint8_t *text,
                                                     size_t text_len,
                                                     struct LunarlightTag **out,
                                                     struct LunarlightFailure *failure);

// The language the bytes at `text` spell in whichever system wrote them,
// written to `out`, and the name of that system, written to `spelling`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_read_any_spelled(const uint8_t *text,
                                                         size_t text_len,
                                                         struct LunarlightTag **out,
                                                         struct LunarlightStr *spelling,
                                                         struct LunarlightFailure *failure);

// `tag` as the system named at `spelling` spells it.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_write_spelled(const uint8_t *spelling,
                                                      size_t spelling_len,
                                                      const struct LunarlightTag *tag,
                                                      struct LunarlightBuffer *out,
                                                      struct LunarlightFailure *failure);

// The refusal of a tag of the kind named at `kind` about what the JSON at
// `about` describes, `{ "subtag" }`, as the engine tells it, written into
// `refusal`, for a host that makes one itself.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_locale_refused(const uint8_t *kind,
                                                size_t kind_len,
                                                const uint8_t *about,
                                                size_t about_len,
                                                struct LunarlightFailure *refusal,
                                                struct LunarlightFailure *failure);

// The number the text at `number` writes, as MF2 writes one, written as
// the engine writes it.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_messageformat_number(const uint8_t *number,
                                                      size_t number_len,
                                                      struct LunarlightBuffer *out,
                                                      struct LunarlightFailure *failure);

// Whether the text at `kind` names an error an application's function may
// answer with.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_messageformat_is_function_error(const uint8_t *kind,
                                                                 size_t kind_len,
                                                                 bool *out,
                                                                 struct LunarlightFailure *failure);

// The message the text at `text` writes, in the syntax named at `syntax`:
// `mf1` or `mf2`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_message_parse(const uint8_t *text,
                                               size_t text_len,
                                               const uint8_t *syntax,
                                               size_t syntax_len,
                                               struct LunarlightMessage **out,
                                               struct LunarlightFailure *failure);

// Its arguments, by name, as JSON.
enum LunarlightStatus lunarlight_message_arguments(const struct LunarlightMessage *message,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// What someone should look at in it, written for the locale at `locale`,
// as a JSON list of findings.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_message_check(const struct LunarlightMessage *message,
                                               const uint8_t *locale,
                                               size_t locale_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// What someone should look at in it, as a translation of `source`, as a
// JSON list of findings.
enum LunarlightStatus lunarlight_message_compare(const struct LunarlightMessage *message,
                                                 const struct LunarlightMessage *source,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// The message written as the JSON at `request` asks: `DONE` with
// `{ "text", "parts", "errors" }` written to `out`, or `ASKS` with the
// task that waits for the host written to `task`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_message_format(const struct LunarlightMessage *message,
                                                const uint8_t *request,
                                                size_t request_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightTask **task,
                                                struct LunarlightFailure *failure);

// Frees `_message`. A null `_message` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_message_free(struct LunarlightMessage *_message);

// The rules by which the locale at `locale` counts.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_rules_cardinal(const uint8_t *locale,
                                                       size_t locale_len,
                                                       struct LunarlightPluralRules **out,
                                                       struct LunarlightFailure *failure);

// The rules by which the locale at `locale` orders.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_rules_ordinal(const uint8_t *locale,
                                                      size_t locale_len,
                                                      struct LunarlightPluralRules **out,
                                                      struct LunarlightFailure *failure);

// The category of the number the text at `number` writes as MF2 writes
// one, such as `one` or `other`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_rules_category(const struct LunarlightPluralRules *rules,
                                                       const uint8_t *number,
                                                       size_t number_len,
                                                       struct LunarlightStr *out,
                                                       struct LunarlightFailure *failure);

// Its categories, each with the rule that chooses it, by name, as JSON.
enum LunarlightStatus lunarlight_plural_rules_categories(const struct LunarlightPluralRules *rules,
                                                         struct LunarlightBuffer *out,
                                                         struct LunarlightFailure *failure);

// CLDR's samples of the numbers each category is for, by name, as JSON.
enum LunarlightStatus lunarlight_plural_rules_samples(const struct LunarlightPluralRules *rules,
                                                      struct LunarlightBuffer *out,
                                                      struct LunarlightFailure *failure);

// Frees `_rules`. A null `_rules` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_plural_rules_free(struct LunarlightPluralRules *_rules);

// The value of a `Plural-Forms` field at `value`, `nplurals=N;
// plural=EXPR;`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_forms_parse(const uint8_t *value,
                                                    size_t value_len,
                                                    struct LunarlightPluralForms **out,
                                                    struct LunarlightFailure *failure);

// The `Plural-Forms` of the PO header at `header`, or a null handle where
// it has none.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_forms_from_header(const uint8_t *header,
                                                          size_t header_len,
                                                          struct LunarlightPluralForms **out,
                                                          struct LunarlightFailure *failure);

// How many forms the language has.
enum LunarlightStatus lunarlight_plural_forms_nplurals(const struct LunarlightPluralForms *forms,
                                                       size_t *out,
                                                       struct LunarlightFailure *failure);

// The value of the expression for the count at `count`, both in decimal.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_forms_evaluate(const struct LunarlightPluralForms *forms,
                                                       const uint8_t *count,
                                                       size_t count_len,
                                                       struct LunarlightBuffer *out,
                                                       struct LunarlightFailure *failure);

// The form gettext takes for the count at `count`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_forms_form(const struct LunarlightPluralForms *forms,
                                                   const uint8_t *count,
                                                   size_t count_len,
                                                   size_t *out,
                                                   struct LunarlightFailure *failure);

// How the forms go with the cardinal categories CLDR gives the locale at
// `locale`, as JSON.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_plural_forms_categories(const struct LunarlightPluralForms *forms,
                                                         const uint8_t *locale,
                                                         size_t locale_len,
                                                         struct LunarlightBuffer *out,
                                                         struct LunarlightFailure *failure);

// The field as it is written back: `nplurals=N; plural=EXPR;`.
enum LunarlightStatus lunarlight_plural_forms_written(const struct LunarlightPluralForms *forms,
                                                      struct LunarlightBuffer *out,
                                                      struct LunarlightFailure *failure);

// Frees `_forms`. A null `_forms` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_plural_forms_free(struct LunarlightPluralForms *_forms);

// The message the text at `text` writes, in the syntax named at `syntax`,
// written as a pseudo-localised message in the same syntax, as the JSON at
// `options` asks: a preset by its name, or accents, share, open and close.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_messageformat_pseudo(const uint8_t *text,
                                                      size_t text_len,
                                                      const uint8_t *syntax,
                                                      size_t syntax_len,
                                                      const uint8_t *options,
                                                      size_t options_len,
                                                      struct LunarlightBuffer *out,
                                                      struct LunarlightFailure *failure);

// The plain message of Laravel the text at `text` writes, written as a
// pseudo-localised one, as the JSON at `options` asks: a preset by its
// name, or accents, share, open and close.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_messageformat_pseudo_laravel(const uint8_t *text,
                                                              size_t text_len,
                                                              const uint8_t *options,
                                                              size_t options_len,
                                                              struct LunarlightBuffer *out,
                                                              struct LunarlightFailure *failure);

// The text at `text`, in a syntax of the caller's own, written as a
// pseudo-localised one around the ranges of its bytes the JSON at `keep`
// writes, as `[[6, 14]]`, as the JSON at `options` asks: a preset by its
// name, or accents, share, open and close.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_messageformat_pseudo_keeping(const uint8_t *text,
                                                              size_t text_len,
                                                              const uint8_t *keep,
                                                              size_t keep_len,
                                                              const uint8_t *options,
                                                              size_t options_len,
                                                              struct LunarlightBuffer *out,
                                                              struct LunarlightFailure *failure);

// The message the text at `text` writes, in the syntax named at `syntax`,
// written as `lunarlight_messageformat_pseudo` writes it, but for what of
// its texts is in the ranges of its bytes the JSON at `keep` writes, as
// `[[3, 8]]`: that is written as it is, with the escapes of the syntax.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_messageformat_pseudo_write_keeping(const uint8_t *text,
                                                                    size_t text_len,
                                                                    const uint8_t *syntax,
                                                                    size_t syntax_len,
                                                                    const uint8_t *keep,
                                                                    size_t keep_len,
                                                                    const uint8_t *options,
                                                                    size_t options_len,
                                                                    struct LunarlightBuffer *out,
                                                                    struct LunarlightFailure *failure);

// The plain message of Laravel the text at `text` writes, written as
// `lunarlight_messageformat_pseudo_laravel` writes it, but for what is in
// the ranges of its bytes the JSON at `keep` writes, as `[[3, 5]]`: that
// is written as it is.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_messageformat_pseudo_laravel_keeping(const uint8_t *text,
                                                                      size_t text_len,
                                                                      const uint8_t *keep,
                                                                      size_t keep_len,
                                                                      const uint8_t *options,
                                                                      size_t options_len,
                                                                      struct LunarlightBuffer *out,
                                                                      struct LunarlightFailure *failure);

// Whether the text at `name` names an algorithm an ID token is checked
// with, as JWS names it.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_openid_is_algorithm(const uint8_t *name,
                                                     size_t name_len,
                                                     bool *out,
                                                     struct LunarlightFailure *failure);

// Checks the ID token the JSON at `request` presents against the rules it
// states, the token and the values it names among `secrets`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_openid_check(const uint8_t *request,
                                              size_t request_len,
                                              const struct LunarlightSecret *const *secrets,
                                              size_t secrets_len,
                                              struct LunarlightIdToken **out,
                                              struct LunarlightFailure *failure);

// The ID token the JSON at `request` presents held to the rules it states
// with no key, the token and the values it names among `secrets`:
// `{ "issuer", "key_id" }`, as JSON. Nothing is proven.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_openid_screen(const uint8_t *request,
                                               size_t request_len,
                                               const struct LunarlightSecret *const *secrets,
                                               size_t secrets_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The refusal of the kind named at `kind` about what the JSON at `about`
// describes, `{ "what", "timing" }`, as the engine tells it, written into
// `refusal`, for a host that makes one itself.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_openid_refused(const uint8_t *kind,
                                                size_t kind_len,
                                                const uint8_t *about,
                                                size_t about_len,
                                                struct LunarlightFailure *refusal,
                                                struct LunarlightFailure *failure);

// What a refusal says of the time the text at `name` names, where it is
// not accepted: `is not valid yet` of `not_yet`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_openid_timing(const uint8_t *name,
                                               size_t name_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// What it says, as JSON: `{ "issuer", "subject" }`.
enum LunarlightStatus lunarlight_id_token_said(const struct LunarlightIdToken *token,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// Its claim named at `name` as text, where it carries one a pattern reads,
// or the buffer that holds nothing.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_id_token_claim(const struct LunarlightIdToken *token,
                                                const uint8_t *name,
                                                size_t name_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// Which token it is, `openid:` and the SHA-256 of what it signs in hex,
// which a host that takes a token once keeps.
enum LunarlightStatus lunarlight_id_token_id(const struct LunarlightIdToken *token,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// The instant it stops being accepted, in milliseconds after the Unix epoch:
// a host that takes it once keeps its id until then.
enum LunarlightStatus lunarlight_id_token_until(const struct LunarlightIdToken *token,
                                                int64_t *out,
                                                struct LunarlightFailure *failure);

// The token as a delivery, which `lunarlight_verified_once` accepts once.
enum LunarlightStatus lunarlight_id_token_verified(const struct LunarlightIdToken *token,
                                                   struct LunarlightVerified **out,
                                                   struct LunarlightFailure *failure);

// Frees `_token`. A null `_token` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_id_token_free(struct LunarlightIdToken *_token);

// The document of the problem the JSON at `problem` writes, and the exit
// code a process that ends on it exits with: `{ "document", "exit" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_problem_document(const uint8_t *problem,
                                                  size_t problem_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The problems the JSON list at `problems` writes, each said once, in the
// order they first came, with how often it came.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_problem_folded(const uint8_t *problems,
                                                size_t problems_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// Whether what the JSON at `declared` declares about a code explains it,
// and its exit is a failure's.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_problem_explained(const uint8_t *declared,
                                                   size_t declared_len,
                                                   bool *out,
                                                   struct LunarlightFailure *failure);

// What the retry the JSON at `retry` writes comes to after its attempt:
// `{ "wait_ms", "said" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_problem_retry(const uint8_t *retry,
                                               size_t retry_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The names of the shapes that ship, in their order, as JSON.
enum LunarlightStatus lunarlight_redact_standard(struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// Checks the shape written at `shape`, as a redactor made with it checks
// it: `DONE` where it can be made.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redact_check_shape(const uint8_t *shape,
                                                    size_t shape_len,
                                                    struct LunarlightFailure *failure);

// The redactor the rules written at `rules` describe, each value they
// know or hand the one at its place among the handles of `secrets`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redactor_new(const uint8_t *rules,
                                              size_t rules_len,
                                              const struct LunarlightSecret *const *secrets,
                                              size_t secrets_len,
                                              struct LunarlightRedactor **out,
                                              struct LunarlightFailure *failure);

// The text at `text` without what the rules match, and the report:
// `{ "text", "report" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redactor_text(const struct LunarlightRedactor *redactor,
                                               const uint8_t *text,
                                               size_t text_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// Each text of the JSON list at `texts`, as `lunarlight_redactor_text`
// answers it, as a JSON list in the same order: a batch of log lines
// redacted with one call.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redactor_texts(const struct LunarlightRedactor *redactor,
                                                const uint8_t *texts,
                                                size_t texts_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// What `lunarlight_redactor_text` takes out of the text at `text`, as a
// list of secrets, in their order, which the host frees.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redactor_taken(const struct LunarlightRedactor *redactor,
                                                const uint8_t *text,
                                                size_t text_len,
                                                struct LunarlightSecretList **out,
                                                struct LunarlightFailure *failure);

// The names of the known values the redactor does not look for, as each is
// shorter than the `shortest_known` of its rules, as a JSON list: null for one
// without a name, and never a value. A host warns of them, as each is shown
// wherever it is written.
enum LunarlightStatus lunarlight_redactor_left_out(const struct LunarlightRedactor *redactor,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// Each secret the rules find in the text at `text`, as a JSON list of
// `{ "rule", "offset", "line" }`, in the order they stand: the rule that
// found it, the byte it starts at and the line that is on, from 1, and
// nothing of the secret.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redactor_scan(const struct LunarlightRedactor *redactor,
                                               const uint8_t *text,
                                               size_t text_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The JSON value at `value` without what the rules match, and the report:
// `{ "value", "report" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redactor_value(const struct LunarlightRedactor *redactor,
                                                const uint8_t *value,
                                                size_t value_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// A stream of the redactor, which reads lines of up to the number at
// `longest_line` bytes whole, where that is not null.
enum LunarlightStatus lunarlight_redactor_stream(const struct LunarlightRedactor *redactor,
                                                 const size_t *longest_line,
                                                 struct LunarlightStream **out,
                                                 struct LunarlightFailure *failure);

// Frees `_redactor`. A null `_redactor` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_redactor_free(struct LunarlightRedactor *_redactor);

// The redacted bytes of the piece at `piece` and those before it that no
// later piece can change.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_stream_push(struct LunarlightStream *stream,
                                             const uint8_t *piece,
                                             size_t piece_len,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// The rest of the redacted bytes.
enum LunarlightStatus lunarlight_stream_finish(struct LunarlightStream *stream,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// What was removed so far, by rule, as JSON.
enum LunarlightStatus lunarlight_stream_report(const struct LunarlightStream *stream,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// Frees `_stream`. A null `_stream` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_stream_free(struct LunarlightStream *_stream);

// Every value held to itself, but a UUID where `uuids`, a text of each
// number of hexadecimal digits of the `hex_len` at `hex`, and an RFC 3339
// moment where `moments`, each to its shape.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function,
// and `hex` is where a number of four bytes may start.
enum LunarlightStatus lunarlight_alike_new(bool uuids,
                                           const uint32_t *hex,
                                           size_t hex_len,
                                           bool moments,
                                           struct LunarlightAlike **out,
                                           struct LunarlightFailure *failure);

// The pointers of the first difference of the JSON at `taken` from the
// JSON at `held`, as a JSON list, or `null` where they are alike.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_alike_difference(const struct LunarlightAlike *alike,
                                                  const uint8_t *held,
                                                  size_t held_len,
                                                  const uint8_t *taken,
                                                  size_t taken_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// Frees `_alike`. A null `_alike` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_alike_free(struct LunarlightAlike *_alike);

// The secret `value` in the spelling named at `spelling`, as a secret
// under its name, which the host frees.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redact_spelled(const uint8_t *spelling,
                                                size_t spelling_len,
                                                const struct LunarlightSecret *value,
                                                struct LunarlightSecret **out,
                                                struct LunarlightFailure *failure);

// The secret `value` in every spelling, each text once, and each also in
// lower case and in upper case where `either_case`, as a list of secrets
// under its name, which the host frees.
enum LunarlightStatus lunarlight_redact_spellings(const struct LunarlightSecret *value,
                                                  bool either_case,
                                                  struct LunarlightSecretList **out,
                                                  struct LunarlightFailure *failure);

// Whether one of the keys written at `keys`, as the keys of rules are, is
// the text at `name`: whether that name alone says that what is under it is
// to be removed.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redact_holds(const uint8_t *keys,
                                              size_t keys_len,
                                              const uint8_t *name,
                                              size_t name_len,
                                              bool *out,
                                              struct LunarlightFailure *failure);

// Whether the bytes at `name` are plainly the name of a secret and no
// secret, one a redactor leaves as a reference: words of capitals, each with
// digits after it or none, or of digits alone, joined by `_`, beginning with
// a capital. Bytes that are not UTF-8 are none.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redact_is_reference(const uint8_t *name,
                                                     size_t name_len,
                                                     bool *out,
                                                     struct LunarlightFailure *failure);

// The refusal of the kind named at `kind` about what the JSON at `about`
// describes, as the engine tells it, written into `refusal`, for a host
// that makes one itself.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_redact_refused(const uint8_t *kind,
                                                size_t kind_len,
                                                const uint8_t *about,
                                                size_t about_len,
                                                struct LunarlightFailure *refusal,
                                                struct LunarlightFailure *failure);

// A gate for the secrets whose handles `secrets` lends, each a text.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_gate_new(const struct LunarlightSecret *const *secrets,
                                          size_t secrets_len,
                                          struct LunarlightGate **out,
                                          struct LunarlightFailure *failure);

// Whether the bytes at `text` hold a secret, however it is written in them.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_gate_finds(const struct LunarlightGate *gate,
                                            const uint8_t *text,
                                            size_t text_len,
                                            bool *out,
                                            struct LunarlightFailure *failure);

// The text at `text`, where it holds no secret; a failure of kind `leak`,
// which names none, where it holds one.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_gate_check(const struct LunarlightGate *gate,
                                            const uint8_t *text,
                                            size_t text_len,
                                            struct LunarlightBuffer *out,
                                            struct LunarlightFailure *failure);

// The text at `text` redacted by `redactor`, where what is left holds no
// secret; a failure of kind `leak` where it holds one all the same.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_gate_redacted(const struct LunarlightGate *gate,
                                               const struct LunarlightRedactor *redactor,
                                               const uint8_t *text,
                                               size_t text_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// Frees `_gate`. A null `_gate` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_gate_free(struct LunarlightGate *_gate);

// Values learned for a redactor of the rules at `rules`, each value they
// know the one at its place among the handles of `secrets`, none of them
// learned yet, each left alone where it is shorter than `shortest`
// characters.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_learned_new(const uint8_t *rules,
                                             size_t rules_len,
                                             uint32_t shortest,
                                             const struct LunarlightSecret *const *secrets,
                                             size_t secrets_len,
                                             struct LunarlightLearned **out,
                                             struct LunarlightFailure *failure);

// The same values, letting go of a value by the time `told` is told.
enum LunarlightStatus lunarlight_learned_told(const struct LunarlightLearned *learned,
                                              const struct LunarlightTold *told,
                                              struct LunarlightLearned **out,
                                              struct LunarlightFailure *failure);

// The same values, holding a value `seconds`, a whole number of them, past
// its expiry.
enum LunarlightStatus lunarlight_learned_margin_seconds(const struct LunarlightLearned *learned,
                                                        uint64_t seconds,
                                                        struct LunarlightLearned **out,
                                                        struct LunarlightFailure *failure);

// The same values, holding a value that was only sent for `seconds`, a
// whole number of them.
enum LunarlightStatus lunarlight_learned_retained_seconds(const struct LunarlightLearned *learned,
                                                          uint64_t seconds,
                                                          struct LunarlightLearned **out,
                                                          struct LunarlightFailure *failure);

// The same values, taking `many` values for many.
enum LunarlightStatus lunarlight_learned_crowded_past(const struct LunarlightLearned *learned,
                                                      uint32_t many,
                                                      struct LunarlightLearned **out,
                                                      struct LunarlightFailure *failure);

// The same values, removing each value in every spelling as well.
enum LunarlightStatus lunarlight_learned_spelled(const struct LunarlightLearned *learned,
                                                 struct LunarlightLearned **out,
                                                 struct LunarlightFailure *failure);

// Holds the secret `secret`, by its name, for as long as the process
// runs, or until it can no longer be valid where it carries when it
// expires. The handle is lent and not given: it is still the host's after.
enum LunarlightStatus lunarlight_learned_keep(const struct LunarlightLearned *learned,
                                              const struct LunarlightSecret *secret,
                                              struct LunarlightFailure *failure);

// Holds the secret `secret`, by its name, until it can no longer be
// valid: it expires `milliseconds` after the Unix epoch. The handle is lent
// and not given: it is still the host's after.
enum LunarlightStatus lunarlight_learned_keep_until_ms(const struct LunarlightLearned *learned,
                                                       const struct LunarlightSecret *secret,
                                                       int64_t milliseconds,
                                                       struct LunarlightFailure *failure);

// Holds every secret of the text the JSON at `text` writes until it can no
// longer be valid: plain, or a list of `{ "plain": text }` and
// `{ "secret": place }`, each secret the one at its place among the
// handles of `secrets`, by its name: one that carries when it expires
// until it can no longer be valid, any other for the time retained.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_learned_sent(const struct LunarlightLearned *learned,
                                              const uint8_t *text,
                                              size_t text_len,
                                              const struct LunarlightSecret *const *secrets,
                                              size_t secrets_len,
                                              struct LunarlightFailure *failure);

// How many values are many, written to `many`, for a host to warn as it
// nears it.
enum LunarlightStatus lunarlight_learned_many(const struct LunarlightLearned *learned,
                                              size_t *many,
                                              struct LunarlightFailure *failure);

// Whether more values are held than are many, told once each time it
// becomes so, written to `crowded`, and how many are held then, written to
// `count`, which is 0 where it is not so.
enum LunarlightStatus lunarlight_learned_crowded(const struct LunarlightLearned *learned,
                                                 bool *crowded,
                                                 size_t *count,
                                                 struct LunarlightFailure *failure);

// A redactor of the rules and every value held now.
enum LunarlightStatus lunarlight_learned_redactor(const struct LunarlightLearned *learned,
                                                  struct LunarlightRedactor **out,
                                                  struct LunarlightFailure *failure);

// A gate for every value held now of at least the shortest length.
enum LunarlightStatus lunarlight_learned_gate(const struct LunarlightLearned *learned,
                                              struct LunarlightGate **out,
                                              struct LunarlightFailure *failure);

// Frees `_learned`, this handle of the values. A null `_learned` is nothing
// to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_learned_free(struct LunarlightLearned *_learned);

// A clock that has not been told the time, which tells the first instant
// there is, at which no value is let go.
enum LunarlightStatus lunarlight_told_new(struct LunarlightTold **out,
                                          struct LunarlightFailure *failure);

// Tells `told` the time, `milliseconds` after the Unix epoch. A time before
// the year -9999 or past the year 9999 is refused, and `told` then tells
// none, at which no value is let go.
enum LunarlightStatus lunarlight_told_set_ms(const struct LunarlightTold *told,
                                             int64_t milliseconds,
                                             struct LunarlightFailure *failure);

// Tells `told` that there is no time to tell, as a host does whose clock
// cannot be read: no value is let go until it is told one.
enum LunarlightStatus lunarlight_told_set_none(const struct LunarlightTold *told,
                                               struct LunarlightFailure *failure);

// Whether `told` was told a time last, written to `is_told`, and that time
// in milliseconds after the Unix epoch, written to `milliseconds`, which is
// 0 where it was told none.
enum LunarlightStatus lunarlight_told_now_ms(const struct LunarlightTold *told,
                                             bool *is_told,
                                             int64_t *milliseconds,
                                             struct LunarlightFailure *failure);

// Frees `_told`, this handle of the clock. A null `_told` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_told_free(struct LunarlightTold *_told);

// The zone the time zone database the library carries names by the text at
// `name`, such as `Europe/Amsterdam`, in a build with the feature `zones`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_zone_named(const uint8_t *name,
                                            size_t name_len,
                                            struct LunarlightZone **out,
                                            struct LunarlightFailure *failure);

// The zone whose file in the time zone database is the bytes at `bytes`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_zone_tzif(const uint8_t *bytes,
                                           size_t bytes_len,
                                           struct LunarlightZone **out,
                                           struct LunarlightFailure *failure);

// Frees `_zone`. A null `_zone` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_zone_free(struct LunarlightZone *_zone);

// The expression the text at `expression` is, read: the values of each field
// by its name, and `either_day`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_schedule_cron(const uint8_t *expression,
                                               size_t expression_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The first instants an interval fires at after another, as a JSON list,
// which no zone has a say in: the JSON at `asked` writes `{ "minutes",
// "after", "count" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_schedule_interval(const uint8_t *asked,
                                                   size_t asked_len,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// The first instants an expression fires at after another, on the zone's wall
// clock, as a JSON list: the JSON at `firing` writes `{ "cron", "after",
// "count" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_schedule_fires(const struct LunarlightZone *zone,
                                                const uint8_t *firing,
                                                size_t firing_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// The stretch of a window of every day that each instant is in or comes
// before, as a JSON list: the JSON at `asked` writes `{ "window", "at" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_schedule_quiet(const struct LunarlightZone *zone,
                                                const uint8_t *asked,
                                                size_t asked_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// The same of a window of chosen days of the week: `{ "written",
// "stretches" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_schedule_weekly(const struct LunarlightZone *zone,
                                                 const uint8_t *asked,
                                                 size_t asked_len,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// The instant a time on the zone's wall clock stands for, as JSON, which the
// JSON at `placed` writes, `{ "wall", "gap" }`, or the buffer that holds
// nothing past the last instant there is.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_schedule_instant(const struct LunarlightZone *zone,
                                                  const uint8_t *placed,
                                                  size_t placed_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The secret whose value is the `value_len` bytes at `value`, named by the
// text at `name` where `name` is not null: the name is shown wherever the
// value would be, so it is never a part of the secret itself.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_secret_new(const uint8_t *value,
                                            size_t value_len,
                                            const uint8_t *name,
                                            size_t name_len,
                                            struct LunarlightSecret **out,
                                            struct LunarlightFailure *failure);

// The same secret, which expires `milliseconds` after the Unix epoch, handed
// as a handle of its own: `secret` is still the host's after. When it
// expires is no secret: values learned hold such a secret until it can no
// longer be valid.
enum LunarlightStatus lunarlight_secret_with_expires_ms(const struct LunarlightSecret *secret,
                                                        int64_t milliseconds,
                                                        struct LunarlightSecret **out,
                                                        struct LunarlightFailure *failure);

// The same secret, sent only to the hosts the JSON list of texts at `hosts`
// writes, over plain `http` too where `plain`, handed as a handle of its
// own: `secret` is still the host's after. A secret bound before goes only
// where both let it, and one bound to no hosts goes nowhere. An entry that is
// no host on its own is refused as `lunarlight_secret_hosts` refuses it.
//
// A host binds each handle it lends as its own secret is bound: a call that
// says a connection may be made or a request sent refuses, with kind
// `misdirected`, one that would take the secret anywhere else.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_secret_bound_to(const struct LunarlightSecret *secret,
                                                 const uint8_t *hosts,
                                                 size_t hosts_len,
                                                 bool plain,
                                                 struct LunarlightSecret **out,
                                                 struct LunarlightFailure *failure);

// What the configuration calls the secret, or the buffer that holds
// nothing where it has no name.
enum LunarlightStatus lunarlight_secret_name(const struct LunarlightSecret *secret,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// The hosts the secret is bound to, `{ "hosts", "plain" }`, `plain` whether
// it goes to them over plain `http` too, or the buffer that holds nothing
// where it is bound to none. A host that is handed a secret holds its own to
// the same hosts.
enum LunarlightStatus lunarlight_secret_bound(const struct LunarlightSecret *secret,
                                              struct LunarlightBuffer *out,
                                              struct LunarlightFailure *failure);

// The value, for the code that sends it and nothing else: whatever is done
// with what it answers, writing it to a log included, is done by a caller
// that wrote `expose`. Freeing the buffer writes 0 over it.
enum LunarlightStatus lunarlight_secret_expose(const struct LunarlightSecret *secret,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// How the secret is shown wherever its value would be:
// `[REDACTED:NAME]`, or `[REDACTED]` where it has no name.
enum LunarlightStatus lunarlight_secret_redacted(const struct LunarlightSecret *secret,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// Whether `secret` and `other` have the same name, the same value, the same
// expiry and the same hosts. The values are compared in time that does not
// depend on where they differ, so the time taken says nothing of either.
enum LunarlightStatus lunarlight_secret_same(const struct LunarlightSecret *secret,
                                             const struct LunarlightSecret *other,
                                             bool *out,
                                             struct LunarlightFailure *failure);

// The hosts a secret is bound to, which the JSON list of texts at `hosts`
// writes, each once in the form it is matched in, as a JSON list: the
// names, then the addresses. An entry that is no host on its own is a
// failure of kind `not_a_host`, whose detail says where the entry stands
// as `place`, the first being 1, the name of its fault as `reason`, and
// the byte of the entry the fault is at as `at`. Its message says the
// same and nothing of the entry, which may be a URL that carries a
// credential.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_secret_hosts(const uint8_t *hosts,
                                              size_t hosts_len,
                                              struct LunarlightBuffer *out,
                                              struct LunarlightFailure *failure);

// The host the text at `host` names, in the form it is matched in, as the
// host of a request's URL is read before a bound secret is sent to it, or
// the buffer that holds nothing where the text is written neither as a
// host name nor as an address is: a host on no list, which a bound secret
// does not go to.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_secret_host(const uint8_t *host,
                                             size_t host_len,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// Frees `_secret`, writing 0 over its value. A null `_secret` is nothing to
// free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_secret_free(struct LunarlightSecret *_secret);

// How many secrets the list holds.
enum LunarlightStatus lunarlight_secret_list_len(const struct LunarlightSecretList *list,
                                                 size_t *out,
                                                 struct LunarlightFailure *failure);

// The secret the list holds at `place`, the first being 0, as a handle of
// the host's own, which it frees.
enum LunarlightStatus lunarlight_secret_list_secret(const struct LunarlightSecretList *list,
                                                    size_t place,
                                                    struct LunarlightSecret **out,
                                                    struct LunarlightFailure *failure);

// Frees `_list` and each secret it holds, writing 0 over each value. A
// null `_list` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_secret_list_free(struct LunarlightSecretList *_list);

// A new session's id drawn from the `random_len` bytes at `random`, of
// which it takes 32: `{ "id": { "secret": 0 }, "key" }` at `out`, and the
// id, the one secret it names, in the list at `secrets`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_session_draw(const uint8_t *random,
                                              size_t random_len,
                                              struct LunarlightBuffer *out,
                                              struct LunarlightSecretList **secrets,
                                              struct LunarlightFailure *failure);

// The key the store keeps a session under, of the id the JSON at
// `request` names among `secrets` or of the key it writes: `{ "key" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_session_key(const uint8_t *request,
                                             size_t request_len,
                                             const struct LunarlightSecret *const *secrets,
                                             size_t secrets_len,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightFailure *failure);

// Where the session the JSON at `request` describes stands, and how long
// its cookie is kept: `{ "standing", "left" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_session_standing(const uint8_t *request,
                                                  size_t request_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// Whether the request the JSON at `request` describes may change
// something, its form tokens among `secrets`: `{ "sent" }`, or a failure
// of kind `cross_origin` or `form_token` where it is refused.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_session_check(const uint8_t *request,
                                               size_t request_len,
                                               const struct LunarlightSecret *const *secrets,
                                               size_t secrets_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The format the bytes at `bytes` are in, by its name, without reading the
// whole file, or the buffer that holds nothing where none reads them.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_statement_detect(const uint8_t *bytes,
                                                  size_t bytes_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The name of every format, in the order detecting tries them, as JSON.
enum LunarlightStatus lunarlight_statement_formats(struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// The format the text at `name` names, by the name it has in every
// language.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_statement_format(const uint8_t *name,
                                                  size_t name_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// Checks the options the JSON at `options` writes, as reading checks them,
// without reading a file: `DONE` where they are taken.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_statement_check_options(const uint8_t *options,
                                                         size_t options_len,
                                                         struct LunarlightFailure *failure);

// Every statement of the file at `bytes`, read with the options the JSON
// at `options` writes, and the self-check of each:
// `{ "format", "statements", "checks" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_statement_read(const uint8_t *bytes,
                                                size_t bytes_len,
                                                const uint8_t *options,
                                                size_t options_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// What `task` asks, as JSON, which lasts as long as the task.
enum LunarlightStatus lunarlight_task_question(const struct LunarlightTask *task,
                                               struct LunarlightStr *out,
                                               struct LunarlightFailure *failure);

// Takes `task` on with the answer the JSON at `answer` writes, and answers
// as the operation that handed it over does: `DONE` with its answer
// written to `out`, `FAILED`, or `ASKS` with the next task written to
// `next`. The task is taken whatever the call comes to, and is not freed
// by the host after.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function,
// and `task` is not used again.
enum LunarlightStatus lunarlight_task_answer(struct LunarlightTask *task,
                                             const uint8_t *answer,
                                             size_t answer_len,
                                             struct LunarlightBuffer *out,
                                             struct LunarlightTask **next,
                                             struct LunarlightFailure *failure);

// Frees `_task`, which then asks nothing more. A null `_task` is nothing to
// free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_task_free(struct LunarlightTask *_task);

// The token the JSON at `request` asks for, signed with the key it names
// among `secrets`, its `jti` drawn from the `random_len` bytes at
// `random`: `{ "token": { "secret": 0 }, "hash", "issued", "expires" }` at
// `out`, and the token in the list at `minted`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_mint(const uint8_t *request,
                                            size_t request_len,
                                            const uint8_t *random,
                                            size_t random_len,
                                            const struct LunarlightSecret *const *secrets,
                                            size_t secrets_len,
                                            struct LunarlightBuffer *out,
                                            struct LunarlightSecretList **minted,
                                            struct LunarlightFailure *failure);

// The claims of the token the JSON at `request` presents among `secrets`,
// read under the keys it names: `{ "key_id", "purpose", "issued",
// "expires", "subject", "issuer", "hash", "until" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_read(const uint8_t *request,
                                            size_t request_len,
                                            const struct LunarlightSecret *const *secrets,
                                            size_t secrets_len,
                                            struct LunarlightBuffer *out,
                                            struct LunarlightFailure *failure);

// A token of the `random_len` bytes at `random` alone, of which it takes
// 32: `{ "token": { "secret": 0 }, "hash" }` at `out`, and the token in
// the list at `minted`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_random(const uint8_t *random,
                                              size_t random_len,
                                              struct LunarlightBuffer *out,
                                              struct LunarlightSecretList **minted,
                                              struct LunarlightFailure *failure);

// The hash of the token the JSON at `request` names among `secrets`, as a
// JSON text, or, where it names a kept hash as `written`, or its digits
// alone as `hex`, whether the token is the one it is of, as JSON's `true`
// or `false`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_hash(const uint8_t *request,
                                            size_t request_len,
                                            const struct LunarlightSecret *const *secrets,
                                            size_t secrets_len,
                                            struct LunarlightBuffer *out,
                                            struct LunarlightFailure *failure);

// A one-time code minted as the JSON at `request` asks, under the key it
// names among `secrets`, drawn from the `random_len` bytes at `random`:
// `{ "code": { "secret": 0 }, "kept" }` at `out`, and the code in the list
// at `minted`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_code_mint(const uint8_t *request,
                                                 size_t request_len,
                                                 const uint8_t *random,
                                                 size_t random_len,
                                                 const struct LunarlightSecret *const *secrets,
                                                 size_t secrets_len,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightSecretList **minted,
                                                 struct LunarlightFailure *failure);

// The kept form of the code the JSON at `request` names among `secrets`,
// as a JSON text.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_code_kept(const uint8_t *request,
                                                 size_t request_len,
                                                 const struct LunarlightSecret *const *secrets,
                                                 size_t secrets_len,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// Whether the code the JSON at `request` presents among `secrets` is the
// one kept, as JSON's `true` or `false`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_code_holds(const uint8_t *request,
                                                  size_t request_len,
                                                  const struct LunarlightSecret *const *secrets,
                                                  size_t secrets_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The TOTP code of the step the JSON at `request` names, of the secret it
// names among `secrets`, as a handle the host frees: the code is a
// credential, and the whole answer.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_totp_code(const uint8_t *request,
                                                 size_t request_len,
                                                 const struct LunarlightSecret *const *secrets,
                                                 size_t secrets_len,
                                                 struct LunarlightSecret **out,
                                                 struct LunarlightFailure *failure);

// The step the TOTP code the JSON at `request` presents among `secrets`
// holds at, or JSON's `null` where it holds at none.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_token_totp_check(const uint8_t *request,
                                                  size_t request_len,
                                                  const struct LunarlightSecret *const *secrets,
                                                  size_t secrets_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The `traceparent` at `text`, read, as JSON: `{ "trace_id",
// "parent_id", "sampled", "written" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_traceparent(const uint8_t *text,
                                                   size_t text_len,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// The `tracestate` the JSON list of texts at `values` says together, as
// JSON: `{ "members", "written" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_tracestate(const uint8_t *values,
                                                  size_t values_len,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightFailure *failure);

// The context a request was sent with, its headers `[[name, value], …]`
// at `headers`, as JSON, or `null` where it carries no trace on.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_received(const uint8_t *headers,
                                                size_t headers_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// The headers a request carries the context at `context` on in, as JSON:
// `[["traceparent", …], ["tracestate", …]]`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_carried(const uint8_t *context,
                                               size_t context_len,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightFailure *failure);

// The endpoint the JSON at `given` writes, its address and each header's
// value the secret at its place among `secrets`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_endpoint_new(const uint8_t *given,
                                                    size_t given_len,
                                                    const struct LunarlightSecret *const *secrets,
                                                    size_t secrets_len,
                                                    struct LunarlightTraceEndpoint **out,
                                                    struct LunarlightFailure *failure);

// The host its address names, without its port: the one part of it that
// is shown.
enum LunarlightStatus lunarlight_trace_endpoint_host(const struct LunarlightTraceEndpoint *endpoint,
                                                     struct LunarlightBuffer *out,
                                                     struct LunarlightFailure *failure);

// Frees `_endpoint`. A null `_endpoint` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_endpoint_free(struct LunarlightTraceEndpoint *_endpoint);

// What it sends, `traces`, `metrics` or `logs`, which the library keeps.
enum LunarlightStatus lunarlight_trace_export_signal(const struct LunarlightTraceExport *export_,
                                                     struct LunarlightStr *out,
                                                     struct LunarlightFailure *failure);

// How many records it sends: spans, data points or log records.
enum LunarlightStatus lunarlight_trace_export_records(const struct LunarlightTraceExport *export_,
                                                      size_t *out,
                                                      struct LunarlightFailure *failure);

// The host it is sent to.
enum LunarlightStatus lunarlight_trace_export_host(const struct LunarlightTraceExport *export_,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// The request that sends it, as JSON: `{ "method", "url", "headers",
// "most" }`, each secret named by its place, `{ "secret": n }`.
enum LunarlightStatus lunarlight_trace_export_request(const struct LunarlightTraceExport *export_,
                                                      struct LunarlightBuffer *out,
                                                      struct LunarlightFailure *failure);

// How many secrets its request names.
enum LunarlightStatus lunarlight_trace_export_secrets(const struct LunarlightTraceExport *export_,
                                                      size_t *out,
                                                      struct LunarlightFailure *failure);

// The secret its request names at `place`, as a handle of the host's own,
// which it exposes as it sends the request and frees.
enum LunarlightStatus lunarlight_trace_export_secret(const struct LunarlightTraceExport *export_,
                                                     size_t place,
                                                     struct LunarlightSecret **out,
                                                     struct LunarlightFailure *failure);

// The body its request sends.
enum LunarlightStatus lunarlight_trace_export_body(const struct LunarlightTraceExport *export_,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// Frees `_export`. A null `_export` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_export_free(struct LunarlightTraceExport *_export);

// The tracer the JSON at `described` configures, sending its spans to
// `endpoint`, each text through `redactor`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_tracer_new(const uint8_t *described,
                                                  size_t described_len,
                                                  const struct LunarlightTraceEndpoint *endpoint,
                                                  const struct LunarlightRedactor *redactor,
                                                  struct LunarlightTracer **out,
                                                  struct LunarlightFailure *failure);

// A span, begun at `now`, in milliseconds after the Unix epoch, as the JSON
// at `begun` says, its ids drawn from the bytes at `random`, written to
// `out`; or null written there where `random` holds too few bytes, which the
// tracer counts as `undrawn`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_tracer_begin(const struct LunarlightTracer *tracer,
                                                    const uint8_t *begun,
                                                    size_t begun_len,
                                                    const uint8_t *random,
                                                    size_t random_len,
                                                    int64_t now,
                                                    struct LunarlightSpan **out,
                                                    struct LunarlightFailure *failure);

// The context of the trace a request carries on, its headers
// `[[name, value], …]` at `headers`, as JSON, or `null` where it carries
// none or the tracer restarts every trace.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_tracer_carried_on(const struct LunarlightTracer *tracer,
                                                         const uint8_t *headers,
                                                         size_t headers_len,
                                                         struct LunarlightBuffer *out,
                                                         struct LunarlightFailure *failure);

// What came of every span so far, as JSON: `{ "ended", "dropped",
// "undrawn", "sent", "rejected", "failed" }`.
enum LunarlightStatus lunarlight_trace_tracer_counts(const struct LunarlightTracer *tracer,
                                                     struct LunarlightBuffer *out,
                                                     struct LunarlightFailure *failure);

// How many spans have ended and are held, not sent yet.
enum LunarlightStatus lunarlight_trace_tracer_pending(const struct LunarlightTracer *tracer,
                                                      size_t *out,
                                                      struct LunarlightFailure *failure);

// Whether what it holds is due to be sent at `now`, in milliseconds after
// the Unix epoch.
enum LunarlightStatus lunarlight_trace_tracer_due(const struct LunarlightTracer *tracer,
                                                  int64_t now,
                                                  bool *out,
                                                  struct LunarlightFailure *failure);

// The oldest spans it holds, a batch of them, as an export written to
// `out`; or null written there where it holds none.
enum LunarlightStatus lunarlight_trace_tracer_take(const struct LunarlightTracer *tracer,
                                                   struct LunarlightTraceExport **out,
                                                   struct LunarlightFailure *failure);

// Counts what the collector answered, the JSON at `answer` with the
// body's bytes at `body`, of the `records` spans an export sent: `DONE`
// with how many it took written to `out`, or a failure of the export's
// kind, `unanswered`, `refused` or `failed`, whose detail says how many
// `records` were lost, whether the next request `may_pass`, and the
// `status` the collector answered with.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_tracer_settle(const struct LunarlightTracer *tracer,
                                                     size_t records,
                                                     const uint8_t *answer,
                                                     size_t answer_len,
                                                     const uint8_t *body,
                                                     size_t body_len,
                                                     size_t *out,
                                                     struct LunarlightFailure *failure);

// Frees `_tracer`, and every span it holds that was not taken. A null
// `_tracer` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_tracer_free(struct LunarlightTracer *_tracer);

// Its context, as JSON.
enum LunarlightStatus lunarlight_trace_span_context(const struct LunarlightSpan *span,
                                                    struct LunarlightBuffer *out,
                                                    struct LunarlightFailure *failure);

// Whether what it is told is kept: it has not ended, and its trace is
// sampled.
enum LunarlightStatus lunarlight_trace_span_recording(const struct LunarlightSpan *span,
                                                      bool *out,
                                                      struct LunarlightFailure *failure);

// Names it the text at `name`, in place of the name it was begun with.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_span_name(const struct LunarlightSpan *span,
                                                 const uint8_t *name,
                                                 size_t name_len,
                                                 struct LunarlightFailure *failure);

// Says each of the attributes, the JSON list at `attributes`, of it.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_span_set(const struct LunarlightSpan *span,
                                                const uint8_t *attributes,
                                                size_t attributes_len,
                                                struct LunarlightFailure *failure);

// Says how it went, the JSON at `status`: `"unset"`, `"ok"` or
// `{ "error": "words" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_span_status(const struct LunarlightSpan *span,
                                                   const uint8_t *status,
                                                   size_t status_len,
                                                   struct LunarlightFailure *failure);

// Ends it `nanoseconds` after it was begun, by the clock it was begun by,
// keeping it to be sent where its trace is sampled. It is ended once: what
// is told it after is not kept.
enum LunarlightStatus lunarlight_trace_span_end_ns(const struct LunarlightSpan *span,
                                                   uint64_t nanoseconds,
                                                   struct LunarlightFailure *failure);

// Frees `_span`. One that has not ended is not kept. A null `_span` is
// nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_span_free(struct LunarlightSpan *_span);

// The logger the JSON at `described` configures, sending its records to
// `endpoint`, each text through `redactor`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_logger_new(const uint8_t *described,
                                                  size_t described_len,
                                                  const struct LunarlightTraceEndpoint *endpoint,
                                                  const struct LunarlightRedactor *redactor,
                                                  struct LunarlightLogger **out,
                                                  struct LunarlightFailure *failure);

// Writes the record the JSON at `emitted` says at `now`, in milliseconds
// after the Unix epoch.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_logger_emit(const struct LunarlightLogger *logger,
                                                   const uint8_t *emitted,
                                                   size_t emitted_len,
                                                   int64_t now,
                                                   struct LunarlightFailure *failure);

// What came of every record so far, as `lunarlight_trace_tracer_counts`
// writes it.
enum LunarlightStatus lunarlight_trace_logger_counts(const struct LunarlightLogger *logger,
                                                     struct LunarlightBuffer *out,
                                                     struct LunarlightFailure *failure);

// How many records it holds, not sent yet.
enum LunarlightStatus lunarlight_trace_logger_pending(const struct LunarlightLogger *logger,
                                                      size_t *out,
                                                      struct LunarlightFailure *failure);

// Whether what it holds is due to be sent at `now`, in milliseconds after
// the Unix epoch.
enum LunarlightStatus lunarlight_trace_logger_due(const struct LunarlightLogger *logger,
                                                  int64_t now,
                                                  bool *out,
                                                  struct LunarlightFailure *failure);

// The oldest records it holds, a batch of them, as an export written to
// `out`; or null written there where it holds none.
enum LunarlightStatus lunarlight_trace_logger_take(const struct LunarlightLogger *logger,
                                                   struct LunarlightTraceExport **out,
                                                   struct LunarlightFailure *failure);

// Counts what the collector answered of the `records` records an export
// sent, as `lunarlight_trace_tracer_settle` does.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_logger_settle(const struct LunarlightLogger *logger,
                                                     size_t records,
                                                     const uint8_t *answer,
                                                     size_t answer_len,
                                                     const uint8_t *body,
                                                     size_t body_len,
                                                     size_t *out,
                                                     struct LunarlightFailure *failure);

// Frees `_logger`, and every record it holds that was not taken. A null
// `_logger` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_logger_free(struct LunarlightLogger *_logger);

// The meter the JSON at `described` configures, started at `now`, in
// milliseconds after the Unix epoch, each text through `redactor`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_meter_new(const uint8_t *described,
                                                 size_t described_len,
                                                 const struct LunarlightRedactor *redactor,
                                                 int64_t now,
                                                 struct LunarlightMeter **out,
                                                 struct LunarlightFailure *failure);

// The counter named at `name`, which the text at `description` says and
// which counts in the unit at `unit`. Asked for again by the same name,
// the meter hands out the same one.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_meter_counter(const struct LunarlightMeter *meter,
                                                     const uint8_t *name,
                                                     size_t name_len,
                                                     const uint8_t *description,
                                                     size_t description_len,
                                                     const uint8_t *unit,
                                                     size_t unit_len,
                                                     struct LunarlightCounter **out,
                                                     struct LunarlightFailure *failure);

// The histogram named at `name`, which the text at `description` says,
// which measures in the unit at `unit`, and whose buckets are bounded by
// the JSON list of numbers at `bounds`, or `null` for the default bounds.
// Asked for again by the same name, the meter hands out the same one,
// with the bounds it was first given.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_meter_histogram(const struct LunarlightMeter *meter,
                                                       const uint8_t *name,
                                                       size_t name_len,
                                                       const uint8_t *description,
                                                       size_t description_len,
                                                       const uint8_t *unit,
                                                       size_t unit_len,
                                                       const uint8_t *bounds,
                                                       size_t bounds_len,
                                                       struct LunarlightHistogram **out,
                                                       struct LunarlightFailure *failure);

// Every metric read at `now`, in milliseconds after the Unix epoch, as an
// export written to `out` that sends it to `endpoint`; or null written there
// where there is no point to send. Of a meter whose temporality is delta,
// reading starts the next interval.
enum LunarlightStatus lunarlight_trace_meter_take(const struct LunarlightMeter *meter,
                                                  const struct LunarlightTraceEndpoint *endpoint,
                                                  int64_t now,
                                                  struct LunarlightTraceExport **out,
                                                  struct LunarlightFailure *failure);

// Counts what the collector answered of the `records` points an export
// sent, as `lunarlight_trace_tracer_settle` does.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_meter_settle(const struct LunarlightMeter *meter,
                                                    size_t records,
                                                    const uint8_t *answer,
                                                    size_t answer_len,
                                                    const uint8_t *body,
                                                    size_t body_len,
                                                    size_t *out,
                                                    struct LunarlightFailure *failure);

// What came of every point so far, as `lunarlight_trace_tracer_counts`
// writes it.
enum LunarlightStatus lunarlight_trace_meter_counts(const struct LunarlightMeter *meter,
                                                    struct LunarlightBuffer *out,
                                                    struct LunarlightFailure *failure);

// Every metric as Prometheus' text, read at `now`, in milliseconds after
// the Unix epoch, counted from when the meter started.
enum LunarlightStatus lunarlight_trace_meter_prometheus(const struct LunarlightMeter *meter,
                                                        int64_t now,
                                                        struct LunarlightBuffer *out,
                                                        struct LunarlightFailure *failure);

// Frees `_meter`. Its counters and histograms count on, for no one. A null
// `_meter` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_meter_free(struct LunarlightMeter *_meter);

// Adds `value` to the sum of the set of attributes, the JSON list at
// `attributes`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_counter_add(const struct LunarlightCounter *counter,
                                                   uint64_t value,
                                                   const uint8_t *attributes,
                                                   size_t attributes_len,
                                                   struct LunarlightFailure *failure);

// Frees `_counter`. The meter keeps its sums. A null `_counter` is nothing
// to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_counter_free(struct LunarlightCounter *_counter);

// Counts `value` in the buckets of the set of attributes, the JSON list
// at `attributes`. A value that is no number, or is infinite, is passed
// over.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_trace_histogram_record(const struct LunarlightHistogram *histogram,
                                                        double value,
                                                        const uint8_t *attributes,
                                                        size_t attributes_len,
                                                        struct LunarlightFailure *failure);

// Frees `_histogram`. The meter keeps its buckets. A null `_histogram` is
// nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_trace_histogram_free(struct LunarlightHistogram *_histogram);

// Whether the JSON text at `configuration` describes a relying party that
// can hold: `DONE`, or a failure of the kind of the first setting that
// cannot.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webauthn_configuration(const uint8_t *configuration,
                                                        size_t configuration_len,
                                                        struct LunarlightFailure *failure);

// The registration the JSON at `request` describes begun, its challenge
// drawn from the `random_len` bytes at `random`: `{ "options", "ceremony" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webauthn_begin_registration(const uint8_t *request,
                                                             size_t request_len,
                                                             const uint8_t *random,
                                                             size_t random_len,
                                                             struct LunarlightBuffer *out,
                                                             struct LunarlightFailure *failure);

// The authentication the JSON at `request` describes begun, its
// challenge drawn from the `random_len` bytes at `random`: `{ "options",
// "ceremony" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webauthn_begin_authentication(const uint8_t *request,
                                                               size_t request_len,
                                                               const uint8_t *random,
                                                               size_t random_len,
                                                               struct LunarlightBuffer *out,
                                                               struct LunarlightFailure *failure);

// The browser's response to the registration the JSON at `request` names,
// checked against its ceremony: `{ "record", "user_verified",
// "extensions" }`, or a failure of the kind of the first check that fails.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webauthn_finish_registration(const uint8_t *request,
                                                              size_t request_len,
                                                              struct LunarlightBuffer *out,
                                                              struct LunarlightFailure *failure);

// The browser's response to the authentication the JSON at `request`
// names, checked against its ceremony with the passkey of its record:
// `{ "record", "user_verified", "counter_regressed", "extensions" }`, the
// record brought up to date, or a failure of the kind of the first check
// that fails.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webauthn_finish_authentication(const uint8_t *request,
                                                                size_t request_len,
                                                                struct LunarlightBuffer *out,
                                                                struct LunarlightFailure *failure);

// The credential record the JSON text at `json` writes, read and written
// again as the engine writes it.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webauthn_record(const uint8_t *json,
                                                 size_t json_len,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// The ceremony the JSON text at `json` writes, read and written again as
// the engine writes it.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webauthn_ceremony(const uint8_t *json,
                                                   size_t json_len,
                                                   struct LunarlightBuffer *out,
                                                   struct LunarlightFailure *failure);

// The names of the vendors in the catalogue, as JSON.
enum LunarlightStatus lunarlight_webhook_vendors(struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// Verifies the delivery the JSON at `request` describes, whose body is the
// bytes at `body`, with the keys and the headers' secrets it names among
// `secrets`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_verify(const uint8_t *request,
                                                size_t request_len,
                                                const uint8_t *body,
                                                size_t body_len,
                                                const struct LunarlightSecret *const *secrets,
                                                size_t secrets_len,
                                                struct LunarlightVerified **out,
                                                struct LunarlightFailure *failure);

// Verifies the token pushed with the delivery the JSON at `request`
// describes, whose headers' secrets it names among `secrets`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_verify_token(const uint8_t *request,
                                                      size_t request_len,
                                                      const struct LunarlightSecret *const *secrets,
                                                      size_t secrets_len,
                                                      struct LunarlightVerified **out,
                                                      struct LunarlightFailure *failure);

// Checks the issuer's keys at `jwks`, as they are published: `DONE` where
// a token can be read with them.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_check_jwks(const uint8_t *jwks,
                                                    size_t jwks_len,
                                                    struct LunarlightFailure *failure);

// What was proven, as JSON: `{ "scheme", "proof", "id", "until", "key",
// "digest" }`, as the bridge's `Verified::proven` writes it.
enum LunarlightStatus lunarlight_verified_proven(const struct LunarlightVerified *verified,
                                                 struct LunarlightBuffer *out,
                                                 struct LunarlightFailure *failure);

// Accepts the delivery unless the host's store was told of it before,
// which the store is asked as a question: `DONE` with what was proven
// written to `out` as JSON, `{ "scheme", "proof", "id", "until", "key",
// "digest" }`, or `ASKS` with the task that waits for the store written to
// `task`. It is remembered until `until`, in milliseconds after the Unix
// epoch. The delivery is lent and not given: `verified` is still the host's
// after, and is the delivery accepted.
enum LunarlightStatus lunarlight_verified_once(const struct LunarlightVerified *verified,
                                               int64_t until,
                                               struct LunarlightBuffer *out,
                                               struct LunarlightTask **task,
                                               struct LunarlightFailure *failure);

// Forgets the delivery in the host's store, which `lunarlight_verified_once`
// remembered, so that its sender's next attempt is accepted, which the
// store is asked as a question: `DONE` with JSON `null` written to `out`
// once it is forgotten, or `ASKS` with the task that waits for the store
// written to `task`. A delivery that names no id was never remembered,
// and is `DONE` with nothing asked. The delivery is lent and not given.
enum LunarlightStatus lunarlight_verified_release(const struct LunarlightVerified *verified,
                                                  struct LunarlightBuffer *out,
                                                  struct LunarlightTask **task,
                                                  struct LunarlightFailure *failure);

// Frees `_verified`. A null `_verified` is nothing to free.
// The handle is dropped as the call ends, which frees it.
void lunarlight_verified_free(struct LunarlightVerified *_verified);

// The refusal of the kind named at `kind` about what the JSON at `about`
// describes, `{ "what", "timing" }`, as the engine tells it, written into
// `refusal`, for a host that makes one itself.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_refused(const uint8_t *kind,
                                                 size_t kind_len,
                                                 const uint8_t *about,
                                                 size_t about_len,
                                                 struct LunarlightFailure *refusal,
                                                 struct LunarlightFailure *failure);

// What a refusal says of the time the text at `name` names, where it is
// not accepted: `is not valid yet` of `not_yet`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_timing(const uint8_t *name,
                                                size_t name_len,
                                                struct LunarlightBuffer *out,
                                                struct LunarlightFailure *failure);

// Checks the token Microsoft's Bot Framework sent with the delivery the
// JSON at `request` describes, whose headers' secrets it names among
// `secrets`, under the rules of its cloud for its bot, with the keys of
// its set endorsed for its channel.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_check_bot_framework(const uint8_t *request,
                                                             size_t request_len,
                                                             const struct LunarlightSecret *const *secrets,
                                                             size_t secrets_len,
                                                             struct LunarlightIdToken **out,
                                                             struct LunarlightFailure *failure);

// The ids of the keys of the Bot Framework's key set at `jwks`, as it
// publishes them, endorsed for the channel named at `channel`, and of
// those passed over, as JSON: `{ "endorsed", "passed_over" }`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_bot_framework_endorsement(const uint8_t *jwks,
                                                                   size_t jwks_len,
                                                                   const uint8_t *channel,
                                                                   size_t channel_len,
                                                                   struct LunarlightBuffer *out,
                                                                   struct LunarlightFailure *failure);

// Checks that the Bot Framework has a cloud named at `name`, `public` or
// `us_government`: `DONE` where it has, for a host that refuses a bot of
// another as it is made, and a failure of kind `request` where it has
// not, in the words a delivery naming it is refused in.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_bot_framework_cloud(const uint8_t *name,
                                                             size_t name_len,
                                                             struct LunarlightFailure *failure);

// The headers that sign the delivery the JSON at `request` describes,
// whose body is the bytes at `body`, with the key it names among
// `secrets`, as a JSON list of `[name, value]`.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_sign(const uint8_t *request,
                                              size_t request_len,
                                              const uint8_t *body,
                                              size_t body_len,
                                              const struct LunarlightSecret *const *secrets,
                                              size_t secrets_len,
                                              struct LunarlightBuffer *out,
                                              struct LunarlightFailure *failure);

// The refusal to sign of the kind named at `kind`, as the engine tells it,
// written into `refusal`, for a host that makes one itself.
//
// # Safety
//
// Each pointer is null or valid for what it is, as of every function.
enum LunarlightStatus lunarlight_webhook_refused_to_sign(const uint8_t *kind,
                                                         size_t kind_len,
                                                         struct LunarlightFailure *refusal,
                                                         struct LunarlightFailure *failure);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* LUNARLIGHT_H */
