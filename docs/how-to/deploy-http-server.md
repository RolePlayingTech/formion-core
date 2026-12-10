# How to deploy Formion (HTTP, Docker, Cloud, and Sandboxes)

Use this guide to run Formion as a headless HTTP microservice (`formion-server`), deploy the `FROM scratch` container to cloud providers (AWS, Cloudflare Containers, Google Cloud Run, Fly.io), or package static Linux `musl` binaries for AWS Lambda and air-gapped sandboxes.

`formion-server` is excluded from Cargo's `default-members` so core CLI/MCP builds stay minimal. It disables host filesystem access (`allow_fs_import = false`), caps script size (`max_statements = 1024`), enforces a `16 MiB` body limit, and processes jobs across a bounded worker pool.

## Option A: Build and run `formion-server` natively with Cargo

Build with `--profile static-release` (full LTO, single codegen unit, stripped symbols) or `--release`:

```bash
cargo build --profile static-release -p formion-server
./target/static-release/formion-server --bind 127.0.0.1:8080 --workers 4
```

You can also configure bind address and worker count through environment variables:

```bash
FORMION_BIND=0.0.0.0:8080 FORMION_WORKERS=4 ./target/static-release/formion-server
```

Verify the server is live:

```bash
curl -s http://127.0.0.1:8080/health
```

Expected response:

```json
{"status":"ok","version":"0.4.6","workers":4}
```

## Option B: Deploy the `FROM scratch` Docker image (AWS, Cloudflare, Cloud Run, Fly.io)

The repository [`Dockerfile`](../../Dockerfile) builds static `musl` binaries (`formion-server` and `formion` using `--profile static-release`) and copies them into `FROM scratch` (`< 5 MB` final image) with `FORMION_BIND=0.0.0.0:8080` and port `8080` exposed:

```bash
docker build -t formion-server:0.4.6 .
docker run --rm -p 8080:8080 -e FORMION_WORKERS=4 formion-server:0.4.6
```

Because the container requires zero GPU and ~15 MB RAM, it deploys directly to **AWS ECS/Fargate/App Runner**, **Cloudflare Containers**, **Google Cloud Run**, **Azure Container Apps**, **Fly.io**, **Railway**, and **Render**.

## Option C: Static Linux binaries & offline sandboxes (AWS Lambda, ChatGPT VM)

GitHub Releases (`.github/workflows/server-release.yml`) publish static `+crt-static` Linux `musl` binaries for both **`x86_64`** and **`aarch64`** (AWS Lambda Graviton):

- `formion-linux-{x86_64,aarch64}-musl.tar.gz` — standalone `formion` CLI
- `formion-server-linux-{x86_64,aarch64}-musl.tar.gz` — standalone `formion-server` HTTP worker
- `formion-sandbox-linux-{x86_64,aarch64}.zip` — single-file offline kit (`formion` + [`sandbox/formion.py`](../../sandbox/formion.py) + `SKILL.md`)

For **AWS Lambda**:
- *Node.js runtime:* `npm install formion-core` (architecture-independent WASM, fits a 128 MB Lambda).
- *Python runtime:* bundle `formion-sandbox-linux-{x86_64,aarch64}.zip` (or place `formion` in a Lambda Layer at `/opt/bin/formion`) and `import formion`.
- *Container / Custom runtime:* deploy `Dockerfile` with AWS Lambda Web Adapter (`AWS_LWA_PORT=8080`).

For **agent VMs (`boat.dev`, Modal, E2B, Daytona, Colab)**: run `npx -y formion-core`, `cargo build --release`, or the static `musl` tarball directly.

## Evaluate a script and receive a binary mesh or render

Send `POST /v1/eval` with `format` set to `"glb"`, `"obj"`, `"stl"`, `"3mf"`, `"step"`, `"png"`, or `"svg"` to receive binary output plus `X-Formion-*` invariant headers:

```bash
curl -sS -D - http://127.0.0.1:8080/v1/eval \
  -H 'Content-Type: application/json' \
  -d '{
    "code": "p = box(40, 20, 6) | cut(cyl(5, 10)) | bevel(vertical, 1.5)",
    "unit": "mm",
    "strict": true,
    "format": "glb"
  }' \
  -o bracket.glb
```

Inspect the response headers for geometry telemetry:

- `X-Formion-Exec-Ms`: server-side execution time in milliseconds.
- `X-Formion-Watertight`: `true` or `false`.
- `X-Formion-NonManifold`: count of non-manifold edges.
- `X-Formion-Verts` / `X-Formion-Faces`: output vertex and face counts.

Set `"format": "json"` (the default) when you want `ok`, `elapsed_ms`, `text`, `parts`, `diff`, and `warnings`, or `"format": "text"` for plain-text observations.

## Pass external meshes safely without host disk access

Because `formion-server` sets `allow_fs_import = false`, `load("...")` only reads keys supplied in the request's `assets` base64 map:

```bash
MESH_B64=$(base64 < input.glb | tr -d '\n')
curl -sS http://127.0.0.1:8080/v1/eval \
  -H 'Content-Type: application/json' \
  -d "{
    \"code\": \"p = load(\\\"input.glb\\\") | decimate(ratio=0.5)\",
    \"format\": \"glb\",
    \"assets\": { \"input.glb\": \"$MESH_B64\" }
  }" \
  -o lod.glb
```

For single-asset cleanup without writing a script, call `POST /v1/process`:

```bash
curl -sS http://127.0.0.1:8080/v1/process \
  -H 'Content-Type: application/json' \
  -d "{
    \"asset_base64\": \"$MESH_B64\",
    \"input_format\": \"glb\",
    \"output_format\": \"glb\",
    \"yup\": true,
    \"center_z0\": true,
    \"decimate\": 0.5
  }" \
  -o cleaned.glb
```

## Handle concurrency and backpressure in production

- Worker count defaults to `available_parallelism().clamp(1, 8)` and can be tuned up to `64` via `--workers` or `FORMION_WORKERS`.
- The request queue is bounded to `workers * 8` pending jobs. When saturated, `formion-server` immediately returns `503 Service Unavailable` with JSON error `"worker queue saturated"` so an upstream load balancer can shed load or retry.
- Do not send `Transfer-Encoding: chunked` requests; `formion-server` requires `Content-Length` and returns `501 Not Implemented` for chunked bodies.
- Place `formion-server` behind a TLS-terminating reverse proxy (such as Caddy, nginx, or Envoy) when exposing it beyond loopback.

## Related references

- [Reference: MCP, JS/TS, and HTTP APIs](../reference/apis.md)
- [Explanation: Architecture](../explanation/architecture.md)
