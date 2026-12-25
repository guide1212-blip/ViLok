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

// Measures UTF-8 bytes without allocating an encoded copy. Stops at max + 1.
export function utf8ByteLengthBeyond(text, max) {
  let bytes = 0;
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    if (code < 0x80) {
      bytes += 1;
    } else if (code < 0x800) {
      bytes += 2;
    } else if (code >= 0xd800 && code <= 0xdbff && i + 1 < text.length) {
      const next = text.charCodeAt(i + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        bytes += 4;
        i++;
      } else {
        bytes += 3;
      }
    } else {
      bytes += 3;
    }
    if (bytes > max) return max + 1;
  }
  return bytes;
}

export function writeUtf8(exports, text, maxBytes = exports.vilok_source_limit()) {
  if (utf8ByteLengthBeyond(text, maxBytes) > maxBytes) return null;
  const encoded = encoder.encode(text);
  if (encoded.length > maxBytes) return null;
  const ptr = exports.vilok_alloc(encoded.length);
  if (encoded.length > 0 && !ptr) throw new Error("Could not allocate WebAssembly memory for the input.");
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
