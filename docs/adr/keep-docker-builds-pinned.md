---
date: 2026-12-17
---

# Keep Docker builds pinned during registry failures

## Status

Proposed.

## Context

[Docker Hub refused requests](https://github.com/P4suta/OComment/actions/runs/49895140312/job/153793623407) from GitHub runners before the compiler started.
The required job checks a source build, a scan, and an image made from the same executable.

## Decision

Pin the Dockerfile frontend and the Rust image by digest in the Dockerfile.
Probe each image on Docker Hub before building.
If a lookup fails, check the same digest in [Google's public cache](https://docs.cloud.google.com/artifact-registry/docs/pull-cached-dockerhub-images).
Use [BuildKit](https://docs.docker.com/reference/dockerfile/#buildkit-built-in-build-args) and a [named build context](https://docs.docker.com/reference/cli/docker/buildx/build/#build-context) to select the images for CI.

## Alternatives

Rerunning the job failed twice.
Using the cache alone would make builds depend on how long Google keeps each image.

## Consequences

The job makes extra metadata requests and fails if neither registry serves a required digest.
A lookup failure can change the registry.
A build or test failure still fails the job.
Revisit the probes if GitHub provides a reliable registry cache for hosted runners.

## Confirmation

Simulate each registry failure and check the image references that reach BuildKit.
Compare the executables in both images.
