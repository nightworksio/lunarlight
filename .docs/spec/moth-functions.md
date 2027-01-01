# Lunarlight — specification, Moth's hosts of functions

Part of [Moth's specification](moth.md), beside [its other
hosts](moth-hosts.md), whose table names each of these too: the hosts that
run an application as a function of a platform's own.

## AWS Lambda

`moth-lambda` runs an application as a function on an OS-only runtime,
through the kit's `aws-lambda`, which holds the conversation with
Lambda's runtime API as values over any client.

- **One invocation at a time.** `serve` reads where the runtime API is,
  the region and the role's credentials from the environment, builds the
  application from what the host gives, awaits its start, and asks the
  runtime API for each invocation in turn until it is gone. It runs on
  one thread of a runtime of `tokio`'s, which drives the requests of its
  two clients of `egress-reqwest`'s: one to the runtime API, which allows
  the internal address it is at, and one held to the application's
  policy. Where the host cannot be read, or the build or a start step
  fails, Lambda is told so as `Moth.Unstarted`, every credential in the
  words withheld.
- **Requests.** A function URL's or an HTTP API's request of payload 2.0
  becomes an `http` crate `Request`, its cookies joined into its `cookie`
  header and each value that is a secret marked sensitive, and the
  response goes back as payload 2.0, each `Set-Cookie` in `cookies`. A
  request the `http` crate cannot hold is answered `400`. Lambda answers
  an invocation whole, so `Lambda::new` takes an `App<C>`, and no
  connection is held.
- **Queues.** A Moth queue is the SQS queue of its name, after a prefix,
  and a message is sent as the event `queue` writes; on a FIFO queue its
  id is its deduplication id and its group. A batch's messages are handed
  to their queues' consumers, each try SQS's `ApproximateReceiveCount`,
  and settled as the verdict says: a message done is left for Lambda to
  delete; one tried again is hidden for its wait with
  `ChangeMessageVisibility`, held to twelve hours less the fifteen
  minutes a run takes at most, as SQS counts its twelve from the
  message's receipt and refuses a timeout past them, and named as a
  batch item failure; one set
  aside is sent to its queue's dead-letter queue, its name with
  `-dead-letters` after it, and then deleted. In a FIFO batch every
  later message of a failed message's group is named as failed too,
  unhandled, and those of other groups go on. The
  event source mapping lists `ReportBatchItemFailures`.
- **Scheduled jobs.** A job is fired by the EventBridge rule of its name,
  after a prefix, for the instant the rule's event says it fired at. A
  job that fails fails its invocation as `Moth.JobFailed`, which Lambda
  tries again; a rule that names no job fails as `Moth.UnknownJob`.
- **Scheduler's schedules.** A job is fired alike by the schedule of its name
  in EventBridge Scheduler, whichever group it is in, by the event Scheduler
  sends where its target names no input: one from `aws.scheduler`. One that
  names an input sends that instead, which is no scheduled event.
- **An event of the program's own.** One that is none of these goes to the
  function `Lambda::otherwise` names, and the work after the answers is done
  after it too. Where none is named it fails as `Runtime.UnhandledEvent`.
- **What it gives.** `store-dynamodb`'s store in a table, SQS as
  `queue`'s sender, the files port in an S3 bucket through
  `files-s3`, each directory a marker, `egress-reqwest`'s client, the
  system's clock and its random bytes, which each request's id is drawn
  from as well.
- **A panic.** One of a handler is answered `500` by the application, and
  the process goes on. One of a job or a consumer ends the process, and
  Lambda starts it again.

Its mapping is tested off the target, by stepping `aws-lambda`'s runtime
through answers a test scripted. CI builds it for the machine's own
target, and calls no AWS service.

## Azure Functions

`moth-azure` runs an application as the custom handler of a Function
app. A custom handler is a native process the Functions host starts and
forwards to, on the port `FUNCTIONS_CUSTOMHANDLER_PORT` names. It is
served over `moth-hyper`, as a native process is, and opens nothing.

- **Requests.** `host.json` sets `enableForwardingHttpRequest`, so a
  client's request reaches the handler as it was sent, under the route
  prefix, `/api` unless `host.json` says otherwise. The application
  answers it whole, as the Functions host sends an answer whole, so the
  handler starts no application that streams.
- **Invocations.** Every other trigger is a `POST` to the path of its
  function's name, `/<name>`, of a JSON object of `Data` and `Metadata`.
  It is answered with `Outputs`, `Logs` and `ReturnValue`, a status other
  than `200` failing it. The route prefix alone keeps a client off that
  path, so an application with a job or a queue is not served where the
  prefix is empty, a parameter, or the name of one of them, and the error
  says what to change. An application with neither is served under any.
- **The route prefix.** No trigger and no header names it to a handler. It is
  read where the Functions host reads it: the setting
  `AzureFunctionsJobHost__extensions__http__routePrefix`
  [over](https://learn.microsoft.com/en-us/azure/azure-functions/functions-host-json#override-hostjson-values)
  `host.json`, in `AzureWebJobsScriptRoot` or the directory the handler is
  started in, and `api`
  [where neither names one](https://learn.microsoft.com/en-us/azure/azure-functions/functions-bindings-http-webhook#hostjson-settings).
  A `configurationProfile` of a custom handler takes that default away. A
  setting's name is read whatever its case, with `__` or `:` between its parts.
- **A prefix that is not known.** Where `host.json` is there and cannot be
  read, is no JSON, comments aside, or is not found and nothing says where it is, the
  handler does not serve unless `Azure::route_prefix` names the prefix.
- **Scheduled jobs.** A timer's function fires the job of its name. The
  job is handed the last instant of its own schedule from an hour before
  `Metadata.sys.UtcNow` to a second after it, or that instant itself
  where it names none there. A job that fails is answered `500`, its
  words naming the job and not the fault. The timer of a job of a moment is
  a look: the job runs for its moment where that has come by `UtcNow`.
- **Queues.** A queue's function hands `Data.message` to the consumer of
  the queue of its name, its try `Metadata.DequeueCount`. A message done
  is answered `200`, and the Functions host deletes it. One tried again
  is answered `500`, and is handed over again once its visibility
  timeout is over: a handler cannot set the wait.
- **Set aside.** A message set aside is answered `200` with its dead
  letter in the output `aside`, a queue binding to `<queue>-poison`, where
  the Functions host also puts one it gave up on. One that is no event is
  set aside at once under `Metadata.Id`. `maxDequeueCount` is as many
  tries as the consumer gives.
- **What it gives.** The system's clock and its random bytes, which each
  request's id is drawn from. The application brings its own store.
- **A panic.** One of a handler is answered `500` by the application,
  and the process goes on, as a native process's does.

Its invocations are tested off Azure, in-process. CI builds it for the
machine's own target, and asks it the shared suite over HTTP, as the
Functions host forwards a request. `deploy/` holds a Function app's
`host.json` and a `function.json` of each kind of trigger.
