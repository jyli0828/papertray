#!/bin/sh
# 把 src/lib.rs 編成 WebAssembly，再寫成 js/inpaint-wasm.js（base64 放在 <script> 裡，直接雙擊開啟 index.html 時也
# 載得到）。改了 src/lib.rs 就要重新執行，並跑 node tests/run.mjs 去浮水印（會比對和 JavaScript 版補出的像素）。
#
# 需要 Rust（https://rustup.rs）和 Node。第一次：
#   rustup target add wasm32-unknown-unknown
# 之後在專案資料夾執行（Windows 可以在 WSL 裡執行）：
#   sh tools/inpaint/build.sh
set -e
cd "$(dirname "$0")"
# SIMD：快了一倍。不支援的瀏覽器編譯不了這個模組，unmark.js 就改用 JavaScript 版。
RUSTFLAGS="-C target-feature=+simd128" cargo build --release --target wasm32-unknown-unknown
node -e '
const fs = require("fs"), [wasm, out] = process.argv.slice(1), b = fs.readFileSync(wasm);
fs.writeFileSync(out, "/* tools/inpaint/src/lib.rs built by tools/inpaint/build.sh: do not edit. WebAssembly as base64, so it loads with a\n   <script> tag even when the page is opened from disk (see umWasmModule() in js/unmark.js). */\nwindow.INPAINT_WASM = \"" + b.toString("base64") + "\";\n");
console.log("js/inpaint-wasm.js  " + Math.round(fs.statSync(out).size / 1024) + " KB");
' target/wasm32-unknown-unknown/release/inpaint.wasm ../../js/inpaint-wasm.js
