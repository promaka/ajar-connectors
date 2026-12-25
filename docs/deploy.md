<!-- SPDX-License-Identifier: Apache-2.0 -->
# Deploy

Running a connector for real. Start with
[Connect your equipment](../README.md#connect-your-equipment); come here when
you need one of these.

| I need to... | Go to |
|---|---|
| Fix a connector that sends nothing | [When nothing arrives](#when-nothing-arrives) |
| Lose nothing when the network drops | [Bad networks](#bad-networks) |
| Mark data as restricted, secret and so on | [Security markings](#security-markings) |
| Restart after a crash or a reboot | [Keep it running](#keep-it-running) |
| Use Docker or Kubernetes | [Docker](#docker), [Kubernetes](#kubernetes) |
| Watch it with my monitoring | [Health and metrics](#health-and-metrics) |
| Install with no internet | [No internet](#no-internet) |
| Keep private keys on my own machine | [Make your own keys](#make-your-own-keys) |
| Open the firewall, or size the machine | [Ports and size](#ports-and-size) |

A connector made by `join` keeps its options in `settings.toml`.
`ajar-connectors settings radar-1` prints where that file is. After changing it:

```sh
sudo ajar-connectors stop radar-1
sudo ajar-connectors start radar-1
```

## When nothing arrives

```sh
sudo ajar-connectors check radar-1
sudo ajar-connectors logs radar-1
```

`check` tests the config, key, network, certificates, clock and feed in order,
and says what is broken and how to fix it. It sends no events, so it is safe on
a live system. For a connector you run yourself, use
`ajar-connectors check --config <file>`.

If the check passes and Ajar still shows nothing, the event was refused there:

| Ajar says | Fix |
|---|---|
| signature invalid | The key or the name is not the one Ajar registered. Ask for a new invite |
| unknown entity type | Use a type from [Mapping](mapping-to-mim.md), or ask for yours to be registered |
| an attribute is missing from the picture | Its name, unit or spelling is not the declared one. See [Mapping](mapping-to-mim.md) |

## Bad networks

One line in `settings.toml` keeps events on disk while the network is down, and
sends them in order when it returns:

```toml
spool = "/var/lib/ajar/spool"
```

It holds 256 MiB. When it is full, the oldest events are dropped and counted.
Without it, events made while the network is down are lost. To change the limits:

```toml
[spool]
dir = "/var/lib/ajar/spool"
max_bytes = 268435456
drain_rate = 50.0   # events a second when catching up
```

Keep `drain_rate` below the rate Ajar allows this connector, because Ajar
discards what is over it. In a container, put `dir` on a volume. A power cut can
lose the last few events.

## Security markings

Most equipment sends no classification. This marks every event, inside its
signature:

```toml
[marking]
classification = "restricted"   # unclassified, restricted, confidential, secret or top-secret
releasable_to = ["GBR", "ITA"]
policy = "NATO"
caveats = ["EXERCISE"]
```

Each line is optional. If the feed carries its own marking, Ajar uses the higher
of the two. `ajar-connectors check` shows the marking before anything is sent.

## Keep it running

`join` and `start` run the connector in the background. Nothing restarts it after
a crash or a reboot. For that, let systemd run it. Stop the background one first
with `ajar-connectors stop radar-1`, then create
`/etc/systemd/system/ajar-radar-1.service`:

```ini
[Unit]
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=/usr/local/bin/ajar-connectors run adsb /opt/ajar-connectors/instances/radar-1/config.toml
Environment=AJAR_TLS_CA=/opt/ajar-connectors/instances/radar-1/ca.crt
Environment=AJAR_TLS_CERT=/opt/ajar-connectors/instances/radar-1/mtls.crt
Environment=AJAR_TLS_KEY=/opt/ajar-connectors/instances/radar-1/mtls.key
Restart=always

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl enable --now ajar-radar-1
```

`start` writes `config.toml` from your settings. So to change a setting, stop the
service, run `ajar-connectors start radar-1` and then `stop radar-1`, and start
the service again.

## Docker

Build an image for any connector from the root of this repository:

```sh
docker build -f deploy/docker/Dockerfile.build \
  --build-arg WSDIR=rust/connectors --build-arg PKG=ajar-asterix \
  -t my-asterix .
```

Copy the connector's `<name>.example.toml` to `asterix.toml`, set
`signing_key_path = "/etc/ajar/seed"` in it, and run:

```sh
docker run \
  -v ./asterix.toml:/etc/ajar/connector.toml:ro \
  -v ./radar-1.seed:/etc/ajar/seed:ro \
  my-asterix /etc/ajar/connector.toml
```

The image runs as user 65532, which must be able to read both files. For
certificates, mount them too and set `AJAR_TLS_CA`, `AJAR_TLS_CERT` and
`AJAR_TLS_KEY` to their paths. Ready-made images are private: ask whoever runs
Ajar for access to `ghcr.io/promaka/ajar-connector-<name>`.

## Kubernetes

```sh
kubectl create secret generic radar-seed --from-file=seed=radar-1.seed
helm install radar deploy/helm/connector \
  --set connector.name=asterix \
  --set image.tag=<version> \
  --set signingSeed.existingSecret=radar-seed \
  --set-file connector.config=./asterix.toml
```

In the config, set `signing_key_path = "/etc/ajar/seed"`. `image.tag` is the
connector's version from the
[list](../README.md#connectors). Certificates, private images and network rules
are in the [chart's page](../deploy/helm/connector).

## Health and metrics

Set `AJAR_HEALTH_ADDR` when starting the connector. It then answers `/healthz`,
and `/metrics` in Prometheus format:

```sh
sudo AJAR_HEALTH_ADDR=0.0.0.0:9090 ajar-connectors start radar-1
```

| Counter | If it grows |
|---|---|
| `connector_spooled_total` | The network is down or too slow, and events wait on disk |
| `connector_dropped_backpressure_total` | The network is too slow, and events are lost. Add a [spool](#bad-networks) |
| `connector_spool_dropped_segments_total` | The spool is full, and the oldest events are lost |
| `connector_over_limit_total` | Events are too big for Ajar: over 64 fields, or 4,096 bytes in one value |

## No internet

On a machine with internet, download the connector's `.tar.gz` and `.sha256` from
the [list](../README.md#connectors). Copy both into the `packages` folder, which
is `/opt/ajar-connectors/packages` for a setup with `sudo`. Then install as usual:

```sh
sudo ajar-connectors install adsb
```

## Make your own keys

An invite normally carries the private keys. If they must never leave your
machine, make them there and send only a request:

```sh
sudo ajar-connectors request adsb radar-1   # writes radar-1.request
```

Send that file to whoever runs Ajar. They answer it with
`ajar invite radar-1.request`, and you `join` with the invite that comes back.

For a connector you run without `join`, make a signing key with
`scripts/gen-connector-key.sh radar-1`. It writes `radar-1.seed`, which stays
secret, and prints the public key to register.

## Ports and size

| Direction | Port | For |
|---|---|---|
| Out | The one in your invite, usually 443 or 4222 | Ajar. Nothing connects back |
| In | The one your feed uses, if the equipment sends to the connector | The feed |
| In | 9090, only if you turn it on | Health and metrics |

A connector uses about 10 MB of memory and handles about 50,000 events a second
on one laptop core. `scripts/footprint.sh` measures it on your machine.

[Back to the start](../README.md#find-what-you-need)
