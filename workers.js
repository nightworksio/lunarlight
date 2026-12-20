import {
  ENGINES,
  ModuleRequired,
  requireExports,
  src_exports,
  src_exports2,
  src_exports3,
  src_exports4,
  src_exports5,
  src_exports6,
  src_exports7,
  src_exports8,
  whyNot
} from "./shared.js";

// target/lunarlight-auth/.stage/auth/workers.ts
import * as glue from "./engines.js";
import wasm from "./engines_bg.wasm";
var started;
function requireModule() {
  started ??= (async () => {
    glue.initSync({ module: wasm });
    await requireExports(glue);
  })();
  return started;
}
export {
  ENGINES,
  ModuleRequired,
  src_exports as bytes,
  src_exports2 as clock,
  src_exports4 as crypto,
  requireExports,
  requireModule,
  src_exports3 as secret,
  src_exports5 as session,
  src_exports6 as token,
  src_exports7 as webauthn,
  src_exports8 as webhook,
  whyNot
};
