// Isolated Web Worker running the real ViLok Rust interpreter compiled to WebAssembly.
// No eval, no network calls other than loading the local vilok.wasm module.

import { loadWasm, writeUtf8, readUtf8, utf8ByteLengthBeyond } from "./wasm.js";

function formatBytes(bytes) {
  if (bytes >= 1024 * 1024 && bytes % (1024 * 1024) === 0) {
    return `${bytes / (1024 * 1024)} MiB`;
  }
  if (bytes >= 1024 && bytes % 1024 === 0) {
    return `${bytes / 1024} KiB`;
  }
  if (bytes === 1) return "1 byte";
  return `${bytes} bytes`;
}


function fail(id, action, message) {
  self.postMessage({ id, action, ok: false, output: "", message });
}

self.addEventListener("message", async (event) => {
  const { id, action, source = "", input = "" } = event.data || {};
  try {
    const exports = await loadWasm();

    if (action === "init") {
      self.postMessage({ id, ok: true, action: "init" });
      return;
    }

    const sourceText = typeof source === "string" ? source : String(source);
    const sourceLimit = exports.vilok_source_limit();
    // Check the byte length before encoding or allocating a buffer.
    if (utf8ByteLengthBeyond(sourceText, sourceLimit) > sourceLimit) {
      fail(
        id,
        action,
        `This program is larger than ${formatBytes(sourceLimit)}. Shorten it and try again. No steps ran.`
      );
      return;
    }

    if (action === "check") {
      // Check mode ignores answers and never prompts.
      const srcBuf = writeUtf8(exports, sourceText, sourceLimit);
      if (!srcBuf) {
        fail(
          id,
          action,
          `This program is larger than ${formatBytes(sourceLimit)}. Shorten it and try again. No steps ran.`
        );
        return;
      }
      let code;
      try {
        code = exports.vilok_check(srcBuf.ptr, srcBuf.len);
      } finally {
        exports.vilok_dealloc(srcBuf.ptr, srcBuf.len);
      }
      const output = readUtf8(exports, exports.vilok_output_ptr(), exports.vilok_output_len());
      const message = readUtf8(exports, exports.vilok_message_ptr(), exports.vilok_message_len());
      self.postMessage({ id, action, ok: code === 0, output, message });
      return;
    }

    if (action !== "run") {
      throw new Error(`Unknown worker action: ${String(action)}`);
    }

    const totalLimit = exports.vilok_total_input_limit();
    const inputText = typeof input === "string" ? input : String(input);
    // Reject a preloaded batch over the total before encoding it.
    if (utf8ByteLengthBeyond(inputText, totalLimit) > totalLimit) {
      fail(
        id,
        action,
        `Answers are larger than ${formatBytes(totalLimit)} in total. Use fewer or shorter answers.`
      );
      return;
    }

    const srcBuf = writeUtf8(exports, sourceText, sourceLimit);
    if (!srcBuf) {
      fail(
        id,
        action,
        `This program is larger than ${formatBytes(sourceLimit)}. Shorten it and try again. No steps ran.`
      );
      return;
    }
    let code = 1;
    try {
      const inBuf = writeUtf8(exports, inputText, totalLimit);
      if (!inBuf) {
        fail(
          id,
          action,
          `Answers are larger than ${formatBytes(totalLimit)} in total. Use fewer or shorter answers.`
        );
        return;
      }
      try {
        code = exports.vilok_run(srcBuf.ptr, srcBuf.len, inBuf.ptr, inBuf.len);
      } finally {
        exports.vilok_dealloc(inBuf.ptr, inBuf.len);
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
