FROM debian:trixie-slim AS builder
RUN apt-get update && apt-get install -y --no-install-recommends libllvm19 lld-19 build-essential ca-certificates unzip && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY toolchain.zip toolchain.sha256 ./
RUN sha256sum -c toolchain.sha256 && unzip -q toolchain.zip -d /toolchain && cd /toolchain && sha256sum -c SHA256SUMS && chmod 0555 ternscript
COPY app /source
ENV TERN_WASM_LD=/usr/bin/wasm-ld-19
RUN /toolchain/ternscript --version && /toolchain/ternscript deploy /source --target @TERN_TARGET@ -o /out

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends nodejs ca-certificates libcurl4t64 && rm -rf /var/lib/apt/lists/* && useradd -u 10001 -m tern
WORKDIR /app
COPY --from=builder --chown=tern:tern /out/app-native /out/gateway.mjs /out/deployment.json ./
COPY --from=builder --chown=tern:tern /out/public ./public
RUN chmod 0555 app-native
USER tern
ENV PORT=@TERN_PORT@ TERN_DEPLOY_BIND=0.0.0.0
EXPOSE @TERN_PORT@
CMD ["node","gateway.mjs"]
