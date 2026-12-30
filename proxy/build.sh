#!/bin/sh
# Compile the proxy's decisions to WebAssembly, which serve.ts loads.
#
# A Rust from rustup may lack the WebAssembly target, so it is added.
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$here"

if command -v rustup >/dev/null 2>&1; then
    rustup target add wasm32-unknown-unknown
fi

# Cargo fetches the git dependencies of every member of a workspace before it
# builds one, which here is Danube's GPUI: two minutes and over a gigabyte for
# two crates that have no dependencies. So this builds the workspace with
# proxy/ and proxy/wasm/, which exports proxy/'s functions, as its only members.
# Its [profile.proxy] is the one in ../Cargo.toml.
part=target/workspace
rm -rf "$part"
mkdir -p "$part/proxy/wasm"
sed '/^members = \[$/,/^]$/c members = ["proxy", "proxy/wasm"]' ../Cargo.toml > "$part/Cargo.toml"
cp ../Cargo.lock "$part/"
cp -R Cargo.toml src "$part/proxy/"
cp -R wasm/Cargo.toml wasm/src "$part/proxy/wasm/"
CARGO_BUILD_JOBS=1 cargo build --manifest-path "$part/Cargo.toml" --target-dir target \
    -p losos-proxy-wasm --profile proxy --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/proxy/losos_proxy_wasm.wasm losos_proxy.wasm
