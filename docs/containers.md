# Containers and releases

[Architecture](../ARCHITECTURE.md) · [Run the demo](running.md) · [Logging](logging.md)

## Build and run

Use Docker with Buildx/BuildKit. From the repository root:

```bash
docker build -t app:local .
docker run --rm --name app \
  --publish 13000:13000 \
  --env APP_ADDR=0.0.0.0:13000 \
  --env LOGGING_PROVIDER=console \
  --mount type=volume,source=app-data,target=/data \
  --stop-timeout 60 \
  app:local
```

Check liveness with `curl http://127.0.0.1:13000/api/health`.
Use [logging configuration](logging.md) to send logs to a reachable backend.
The [Dockerfile](../Dockerfile) separates these stages:

| Stage | Purpose |
| --- | --- |
| `toolchain` | Pinned Rust toolchain, native tools, cargo-chef |
| `planner` | Dependency recipe from manifests and lockfile |
| `builder` | Compiled release dependencies in reusable image layers |
| `build` | Real source compiled into `/out/app`; accepts `BUILDER_IMAGE` |
| `base` | Distroless Debian 13 C/C++ runtime, HiQLite defaults, writable `/data` |
| `runtime` | Runtime plus `/app/app`, running as UID/GID `65532:65532` |

The runtime contains the binary and embedded migrations/Swagger assets, with no
compiler or shell. [.dockerignore](../.dockerignore) excludes local environments,
database state, Git metadata, and host build artifacts. The default build uses
one Cargo job; larger builders can pass `--build-arg CARGO_BUILD_JOBS=4`.

Override app and HiQLite settings with `--env` or a deployment-specific env file.
Replace `HQL_SECRET_RAFT` and `HQL_SECRET_API` demo values before deployment.
Keep the HTTP listener on `0.0.0.0` for published ports; the host-oriented
`.env.tpl` instead binds it to `127.0.0.1` and stores database files in `.data`.
The image uses `/data` and internal loopback database listeners by default.

`HQL_NODES` entries contain node ID, Raft address, and database API address.
Ports `18100` and `18200` are exposed as metadata for those database protocols;
`--publish` controls host access. The application's port is `13000` by default.

The named volume retains database/Raft state across container replacement.
Without an explicit mount, `--rm` removes the anonymous volume with the container.
Changing `HQL_DATA_DIR` at runtime does not change the image's declared `/data`
volume; mount writable storage at the configured path when overriding it.

## Publishing

[push-image.yml](../.github/workflows/push-image.yml) accepts SemVer release tag
pushes, with an optional lowercase `v` prefix. It validates the tag, runs lint and
tests, builds native amd64/arm64 builder and runtime images on separate runners,
and publishes multi-architecture manifests to `ghcr.io/<owner>/<repository>` using
`GITHUB_TOKEN`. Each runtime consumes its architecture's exact builder digest.
Builds use one Cargo job and separate architecture caches.

Commit and push the release's source and workflow first, then use a new tag:

```bash
git tag v1.2.3
git push origin v1.2.3
```

| Tag | Image |
| --- | --- |
| `v1.2.3` | Runtime from the release source |
| `latest` | Most recently published runtime |
| `builder-v1.2.3` | Rust toolchain, native tools, and compiled dependencies |
| `builder-latest` | Most recently published builder |

Both aliases follow the most recently published tag build, including prereleases.
SemVer build metadata's `+` becomes `_` in image tags. Release tags are limited to
120 characters, leaving room for `builder-` within Docker's 128-character limit.
Each publication summary reports its tags and the digest for an exact pull.

Publishing uses `GITHUB_TOKEN` with `packages: write`; grant the repository Actions
access to existing packages. Public and private GHCR packages are supported.
Public images allow anonymous pulls; authenticate private pulls and grant consuming
repositories package access. Manage visibility in GHCR package settings. Forks use
their own repository path.

## CI steps and debugging

| Workflow | Trigger and visible checks |
| --- | --- |
| [ci.yml](../.github/workflows/ci.yml) | Pull requests and pushes to `main`; calls the shared lint and test workflows |
| [lint.yml](../.github/workflows/lint.yml) | Helper tests, shell syntax, native dependencies, pinned Rust install/version, formatting, workspace checking, repository rules and Clippy |
| [unit-test.yml](../.github/workflows/unit-test.yml) | Native dependencies, pinned Rust install/version, workspace unit and integration tests |
| [push-image.yml](../.github/workflows/push-image.yml) | Release validation → lint/tests → native builds → builder/runtime manifests and summaries |

Open the failed job's named step to locate the failing check. Build jobs separate
native-architecture validation, registry login, builder compilation, runtime
compilation, and digest upload. Publishing validates exactly two architecture
digests before creating each manifest; helper tests exercise malformed artifacts
and Docker failures without contacting a registry. Rerun failed jobs for transient
runner or registry failures. Changes to release source require a new release tag.

`push-image.yml` replaces the old `publish-image.yml`; keep one release publisher.
It does not delete existing registry images.

## Reusing compiled dependencies

Build the Dockerfile's dependency stage separately for local reuse:

```bash
docker build --target builder -t app:builder .
docker build --build-arg BUILDER_IMAGE=app:builder -t app:local .
```

A downstream Dockerfile can consume the released builder and runtime together:

```dockerfile
FROM ghcr.io/<owner>/<repository>:builder-v1.2.3 AS build
WORKDIR /build
COPY . .
RUN cargo build --locked --release --package app --bin app \
    && install -Dm755 target/release/app /out/app

FROM ghcr.io/<owner>/<repository>:v1.2.3 AS runtime
COPY --from=build --chown=65532:65532 /out/app /app/app
ENV APP_ADDR=0.0.0.0:8080
EXPOSE 8080/tcp
```

Replace image references, package, and binary names as needed; publish the example
listener with `--publish 8080:8080`. The runtime supplies working directory, user,
HiQLite defaults, storage declaration, stop signal, and entrypoint.

Dependency reuse requires matching Rust toolchain, Linux architecture, `/build`
working directory, release profile, features, and compiler flags. Preserve
`CARGO_INCREMENTAL=0`, `CARGO_PROFILE_RELEASE_DEBUG=0`, and
`CARGO_PROFILE_RELEASE_STRIP=symbols` from the builder. Changed dependencies,
features, or source compile normally. Use a downstream `.dockerignore` to exclude
host `target/`, credentials, local environments, and database state.

The binary must match the runtime's Linux architecture and Debian 13 glibc.
Provide any additional dynamic libraries the downstream service needs. Migrations
remain embedded in the service binary.
