// Minimal browser glue for loading the Rust/WASM module and passing UTF-8 strings.
// All interpreter, lesson content, tokenization and indentation logic lives in Rust.

const encoder = new TextEncoder();
const decoder = new TextDecoder();

let wasmPromise = null;

export function loadWasm() {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const response = await fetch(new URL("../vilok.wasm", import.meta.url));
      if (!response.ok) {
        throw new Error(`Could not load vilok.wasm (HTTP ${response.status}).`);
      }
      const bytes = await response.arrayBuffer();
      const { instance } = await WebAssembly.instantiate(bytes, {});
      return instance.exports;
    })();
  }
  return wasmPromise;
}

export function writeUtf8(exports, text) {
  const encoded = encoder.encode(text);
  const ptr = exports.vilok_alloc(encoded.length);
  if (encoded.length > 0) {
    new Uint8Array(exports.memory.buffer, ptr, encoded.length).set(encoded);
  }
  return { ptr, len: encoded.length };
}

export function readUtf8(exports, ptr, len) {
  if (len === 0) return "";
  const view = new Uint8Array(exports.memory.buffer, ptr, len);
  return decoder.decode(view);
}
