# syntax=docker/dockerfile:1@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183

FROM rust:1.88-alpine@sha256:9dfaae478ecd298b6b5a039e1f2cc4fc040fc818a2de9aa78fa714dea036574d AS builder
ARG TARGETARCH
# hadolint ignore=DL3018
RUN apk add --no-cache musl-dev
WORKDIR /work
COPY . .
RUN cargo build --manifest-path rust/Cargo.toml --release --locked -p ocomment \
    && install -D -m 0555 rust/target/release/ocomment "/out/${TARGETARCH}/ocomment"

FROM scratch
ARG TARGETARCH
COPY --from=builder /out/${TARGETARCH}/ocomment /ocomment
COPY LICENSE-MIT LICENSE-APACHE /licenses/
USER 65532:65532
WORKDIR /src
ENTRYPOINT ["/ocomment"]
CMD ["check"]
