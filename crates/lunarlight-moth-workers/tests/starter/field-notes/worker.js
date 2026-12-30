// The main module of a Worker served by lunarlight-moth-workers: the
// application's glue, as `wasm-bindgen --target web --out-name app` writes
// it, instantiated once for the isolate, and each event the runtime hands
// the Worker handed on to it, with the event's context, whose `waitUntil`
// keeps the isolate running for the work after an answer.
import { DurableObject, WorkflowEntrypoint } from "cloudflare:workers";
import * as app from "./app.js";
import module from "./app_bg.wasm";

app.initSync({ module });

// The Durable Object that holds the application's connections. It extends
// the runtime's own class, so that a Worker can call `transaction` and
// `called` on it, and the runtime its `alarm`,
// and it hands each call to the application's object.
export class Held extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    this.held = new app.Held(ctx, env);
  }

  fetch(request) {
    return this.held.fetch(request);
  }

  webSocketMessage(socket, message) {
    return this.held.message(socket, message);
  }

  webSocketClose(socket, code, reason) {
    return this.held.close(socket, code, reason);
  }

  webSocketError(socket, error) {
    return this.held.error(socket, error);
  }

  called(asked) {
    return this.held.called(asked);
  }

  alarm(info) {
    return this.held.alarm(info);
  }

  transaction(asked) {
    return this.held.transaction(asked);
  }
}

// The Workflow that runs the application's workflows: each run of an
// instance, and each run again once the platform let go of one, handed to the
// application, which records its steps through `step`.
export class Flow extends WorkflowEntrypoint {
  run(event, step) {
    return app.workerWorkflow(event, step, this.env);
  }
}

export default {
  fetch(request, env, ctx) {
    return app.workerFetch(request, env, ctx);
  },

  scheduled(event, env, ctx) {
    return app.workerScheduled(event, env, ctx);
  },

  queue(batch, env, ctx) {
    return app.workerQueue(batch, env, ctx);
  },
};
