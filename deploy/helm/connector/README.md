<!-- SPDX-License-Identifier: Apache-2.0 -->
# connector Helm chart

Deploys **a connector** into Kubernetes — the same clean way Core deploys (pairs
with the Core chart in `promaka/ajar`, `deploy/helm/ajar`; same conventions).
For clusters at a C2/hub or a forward outpost. The chart is **generic**: you
name a published connector (or bring your own image) and supply its TOML config. The chart renders the config into a
ConfigMap and passes its path as the connector's first argument, mounts the
signing key from a Secret, and sets the TLS and health environment the runtime
reads (`AJAR_TLS_CA` / `AJAR_TLS_CERT` / `AJAR_TLS_KEY`, `AJAR_HEALTH_ADDR`).

Identity, transport and key path come from the TOML, not the environment — set
`connector.config` to the contents of the connector's `<name>.example.toml`. A
release with neither `connector.config` nor `connector.existingConfigMap` is
rejected at template time rather than crash-looping in the cluster.

> It does **not** deploy NATS or Ajar Core — those are operator/core-side.

> **Key and certificate permissions.** The image runs as `nonroot` (uid 65532).
> A signing seed or TLS key mounted with `0600` and a different owner is
> unreadable inside the container, and the failure is quiet: the connector logs
> that mTLS is enabled, the TLS config never builds, and the bus logs only a
> handshake EOF. Mount them from a Secret with `defaultMode: 0444`, or set
> `fsGroup` to match.

> **Registry access.** The published connector images are private. Your cluster
> needs a pull secret with `read:packages` for `ghcr.io/promaka`, referenced via
> `imagePullSecrets`, or the pods will fail to pull with `unauthorized`.

A reference connector image (multi-stage, distroless non-root) is at
[`deploy/docker/Dockerfile`](../../docker/Dockerfile).

## Quick start

```bash
# 1. Put your connector's 32-byte seed in a Secret (from scripts/gen-connector-key.sh):
kubectl create secret generic radar-seed --from-file=seed=radar-1.seed

# 2. Install a published connector with your config:
helm install radar deploy/helm/connector \
  --set connector.name=asterix \
  --set image.tag=<version> \
  --set signingSeed.existingSecret=radar-seed \
  --set-file connector.config=./asterix.toml
```

`signing_key_path` in the config must be `/etc/ajar/seed`, where the chart mounts
the seed. To run an image you built, set `image.repository` instead of
`connector.name`.

## Key values

| Value | Default | Notes |
|-------|---------|-------|
| `connector.name` | `""` | a published connector, such as `asterix` |
| `connector.config` | `""` | **required** — the connector's TOML |
| `image.repository` | `""` | your own image, instead of `connector.name` |
| `image.tag` / `image.digest` | `""` / `""` | **one is required**; `latest` is refused |
| `connector.sourceId` | `demo-connector` | must equal the `AJAR_SOURCE_ID` Ajar registered |
| `connector.ingestPrefix` | `ajar.ingest` | subject is `<prefix>.<sourceId>` |
| `connector.natsUrl` | `nats://ajar-ajar-nats:4222` | in-cluster NATS, or an external `tls://…` host |
| `signingSeed.existingSecret` | `""` | **recommended** — Secret holding the 32-byte seed |
| `signingSeed.secretKey` / `mountPath` | `seed` / `/etc/ajar/seed` | `AJAR_SIGNING_SEED` points at the mount |
| `signingSeed.create` / `valueBase64` | `false` / `""` | **dev only** — create the Secret inline; never in prod |
| `tls.existingSecret` / `mountPath` | `""` / `/etc/ajar/tls` | mounts mTLS certs + sets `AJAR_TLS_CERT/KEY/CA` |
| `networkPolicy.enabled` / `natsPort` | `false` / `4222` | egress-only-to-NATS (+ DNS), mirroring Core |
| `extraEnv` / `extraVolumes` / `extraVolumeMounts` | `[]` | escape hatches |

## Security posture (matches Core)

- `podSecurityContext`: `runAsNonRoot: true`, **`runAsUser: 65532`**
  (required — distroless's `nonroot` is a non-numeric user, so without an
  explicit numeric uid the pod fails `CreateContainerConfigError`),
  `seccompProfile: RuntimeDefault`.
- `securityContext`: `allowPrivilegeEscalation: false`, `readOnlyRootFilesystem:
  true`, all capabilities dropped.
- Optional `networkPolicy.enabled` restricts egress to NATS + DNS only.

## Guard rails

The chart refuses to render an unsafe/incomplete release:
- neither `connector.name` nor `image.repository` → templating error,
- no signing key (`existingSecret` unset and `create` false) → templating error.

## Notes

- **Production mTLS to NATS:** set `tls.existingSecret` to a Secret with
  `tls.crt` / `tls.key` / `ca.crt`; the chart mounts them and exports
  `AJAR_TLS_CERT` / `AJAR_TLS_KEY` / `AJAR_TLS_CA` for the connector to use.
- This chart packages a connector for k8s; the same connector binary also runs
  fine as a plain process or systemd unit at the edge — see
  [Deploy](../../../docs/deploy.md).
