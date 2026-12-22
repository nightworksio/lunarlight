import {
  ENGINES,
  ModuleRequired,
  requireExports,
  signing_exports,
  src_exports,
  src_exports2,
  src_exports3,
  src_exports4,
  src_exports5,
  src_exports6,
  src_exports7,
  src_exports8,
  src_exports9,
  whyNot
} from "./shared.js";

// target/lunarlight-web/.stage/web/workers.ts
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
  src_exports9 as clock,
  src_exports3 as crypto,
  src_exports5 as http,
  src_exports4 as ip,
  requireExports,
  requireModule,
  src_exports2 as secret,
  signing_exports as signing,
  src_exports7 as url,
  src_exports6 as webhook,
  src_exports8 as webpush,
  whyNot
};
