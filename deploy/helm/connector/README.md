<!-- SPDX-License-Identifier: Apache-2.0 -->
# Connector Helm chart

Runs one connector on Kubernetes. It does not install Ajar or the message bus.

```bash
kubectl create secret generic radar-seed --from-file=seed=radar-1.seed
helm install radar deploy/helm/connector \
  --set connector.name=asterix \
  --set image.tag=<version> \
  --set signingSeed.existingSecret=radar-seed \
  --set-file connector.config=./asterix.toml
```

`image.tag` is the connector's version from the [list](../../../README.md#connectors).
Start `asterix.toml` from the connector's `<name>.example.toml`, with
`signing_key_path = "/etc/ajar/seed"`, where the chart mounts the key.

The published images are private. Ask whoever runs Ajar for access, and name your
pull secret in `imagePullSecrets`.

## Values

| Value | For |
|---|---|
| `connector.name` | A published connector, such as `asterix` |
| `image.repository` | Your own image, instead of `connector.name` |
| `image.tag` or `image.digest` | Required. `latest` is refused; a digest is safest |
| `connector.config` or `connector.existingConfigMap` | Required. The connector's TOML |
| `signingSeed.existingSecret` | Required. The Secret holding the key, under `seed` |
| `tls.existingSecret` | A Secret with `tls.crt`, `tls.key` and `ca.crt`, for a `tls://` address |
| `imagePullSecrets` | Access to private images |
| `networkPolicy.enabled` | Lets the pod reach only DNS and the bus, on `networkPolicy.natsPort` |
| `health.enabled` | Health checks and metrics on port 9090. On by default |

[`values.yaml`](values.yaml) lists the rest. The pod runs as user 65532, with a
read-only filesystem and no added privileges.
