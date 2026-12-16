---
date: 2026-12-17
---

# Keep Docker builds pinned during registry failures

## Status

Proposed.

## Context

[Docker Hub refused requests](https://github.com/P4suta/OComment/actions/runs/49895140312/job/153793623407) from GitHub runners before the compiler started.
CI checks source and prebuilt images.
A tagged build must also work when only the cache serves the pinned frontend.

## Decision

Pin the frontend and Rust image by digest.
Probe each required image on Docker Hub before building.
On failure, check the same digest in [Google's public cache](https://docs.cloud.google.com/artifact-registry/docs/pull-cached-dockerhub-images).
Use [BuildKit](https://docs.docker.com/reference/dockerfile/#buildkit-built-in-build-args) and a [named build context](https://docs.docker.com/reference/cli/docker/buildx/build/#build-context) to select the images for CI.
The [tagged build](https://github.com/docker/build-push-action#inputs) selects only the frontend.
It reads both executables from the local `builder` context.

## Alternatives

Rerunning the job failed twice.
Using the cache alone would make builds depend on how long Google keeps each image.
The bundled frontend would vary with the BuildKit version.

## Consequences

The extra requests fail the job if neither registry serves a digest.
Build and test failures remain fatal.
Revisit the probes if GitHub provides a reliable registry cache for hosted runners.

## Confirmation

Simulate each registry failure and check the image references that reach BuildKit.
Compare both architectures' executables with the originals.
