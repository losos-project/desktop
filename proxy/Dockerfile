# The proxy as Render runs it (../render.yaml, docs/binary-cache.md). Built
# from the repository's root, whose Cargo.toml and Cargo.lock build.sh reads.
FROM rust:1.95.0-slim-trixie@sha256:e14e87345b4d5964ddcc3491d27ee046a0f23820f340c3c1e24da6880141f7c0 AS wasm
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY proxy proxy
RUN sh proxy/build.sh

FROM node:24-trixie-slim@sha256:fc3d17e5f2086c620cceb5410af6a7b1e44e6e3079865fbd991101784c896fe6
WORKDIR /proxy
COPY --from=wasm /build/proxy/losos_proxy.wasm ./
COPY proxy/package.json proxy/serve.ts ./
COPY proxy/lib lib
USER node
# Render names the port in PORT.
CMD ["sh", "-c", "exec node --experimental-strip-types serve.ts 0.0.0.0:${PORT:-8484}"]
