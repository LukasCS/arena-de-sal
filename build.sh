#!/bin/sh
# Builds the WebAssembly file and puts it next to the page. Then serve the folder web/ with any static server.
set -e
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/arena_de_sal.wasm web/arena.wasm
ls -l web/arena.wasm
