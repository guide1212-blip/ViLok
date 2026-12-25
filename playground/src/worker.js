// Isolated Web Worker running the real ViLok Rust interpreter compiled to WebAssembly.
// No eval, no network calls other than loading the local vilok.wasm module.

import { loadWasm, writeUtf8, readUtf8 } from "./wasm.js";

self.addEventListener("message", async (event) => {
  const { id, action, source = "", input = "" } = event.data || {};
  try {
    const exports = await loadWasm();

    if (action === "init") {
      self.postMessage({ id, ok: true, action: "init" });
      return;
    }

    const srcBuf = writeUtf8(exports, source);
    let code = 1;
    try {
      if (action === "check") {
        code = exports.vilok_check(srcBuf.ptr, srcBuf.len);
      } else if (action === "run") {
        const inBuf = writeUtf8(exports, input);
        try {
          code = exports.vilok_run(srcBuf.ptr, srcBuf.len, inBuf.ptr, inBuf.len);
        } finally {
          exports.vilok_dealloc(inBuf.ptr, inBuf.len);
        }
      } else {
        throw new Error(`Unknown worker action: ${String(action)}`);
      }
    } finally {
      exports.vilok_dealloc(srcBuf.ptr, srcBuf.len);
    }

    const output = readUtf8(exports, exports.vilok_output_ptr(), exports.vilok_output_len());
    const message = readUtf8(exports, exports.vilok_message_ptr(), exports.vilok_message_len());

    self.postMessage({
      id,
      action,
      ok: code === 0,
      output,
      message
    });
  } catch (err) {
    self.postMessage({
      id,
      action,
      ok: false,
      output: "",
      message: err instanceof Error ? err.message : String(err)
    });
  }
});
