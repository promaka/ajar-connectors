<!-- SPDX-License-Identifier: Apache-2.0 -->
# Deploy

Running a connector for real, once you have
[connected your equipment](../README.md#connect-your-equipment).

A connector made by `join` keeps its options in `settings.toml`.
`ajar-connectors settings radar-1` prints where that file is. After changing it:

```sh
sudo ajar-connectors stop radar-1
sudo ajar-connectors start radar-1
```

If [systemd runs it](#keep-it-running), use `systemctl` for both instead.

## When nothing arrives

```sh
sudo ajar-connectors check radar-1
sudo ajar-connectors logs radar-1
```

`check` tests the config, key, network, certificates, clock and feed in order,
and says what is broken and how to fix it. It sends no events, so it is safe on
a live system. For a connector you run yourself, set
`AJAR_TLS_CA`, `AJAR_TLS_CERT` and `AJAR_TLS_KEY` to its certificate files and use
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
Without it, events made while the network is down are lost. To change the limits,
use a table instead:

```toml
[spool]
dir = "/var/lib/ajar/spool"
max_bytes = 268435456
drain_rate = 50.0   # events a second when catching up; keep it below Ajar's limit
```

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
of the two.

## Keep it running

`join` starts the connector in the background, but nothing restarts it after a crash
or a restart of the machine. Linux can do that, with systemd. This is for a setup
made with `sudo`.

**1. Once per machine**, paste this:

```sh
sudo tee /etc/systemd/system/ajar-connector@.service >/dev/null <<'EOF'
[Unit]
Description=Ajar connector %i
After=network-online.target
Wants=network-online.target

[Service]
Type=forking
PIDFile=/opt/ajar-connectors/instances/%i/connector.pid
ExecStartPre=-/usr/local/bin/ajar-connectors stop %i
ExecStart=/usr/local/bin/ajar-connectors start %i
Restart=on-failure
RestartSec=5

[Install]
WantedBy=multi-user.target
EOF
```

**2. Once per connector**, with its name after the `@`:

```sh
sudo systemctl enable --now ajar-connector@radar-1
```

`ajar-connectors status`, `check` and `logs` work as before. From now on, start and
stop it with `systemctl`, and stop it before you change a setting:

```sh
sudo systemctl stop ajar-connector@radar-1
sudo ajar-connectors settings radar-1
sudo systemctl start ajar-connector@radar-1
```

## Docker

Build an image for any connector from the root of this repository, and run it
with your config and key:

```sh
docker build -f deploy/docker/Dockerfile.build \
  --build-arg WSDIR=rust/connectors --build-arg PKG=ajar-asterix \
  -t my-asterix .
docker run \
  -v ./asterix.toml:/etc/ajar/connector.toml:ro \
  -v ./radar-1.seed:/etc/ajar/seed:ro \
  my-asterix /etc/ajar/connector.toml
```

Start `asterix.toml` from the connector's `<name>.example.toml`, with
`signing_key_path = "/etc/ajar/seed"`. The image runs as user 65532, which must be
able to read both files: `sudo chown 65532 radar-1.seed`. For certificates, mount
them too and set `AJAR_TLS_CA`, `AJAR_TLS_CERT` and `AJAR_TLS_KEY` to their paths.

## Kubernetes

Use the [Helm chart](../deploy/helm/connector).

## Health and metrics

Set `AJAR_HEALTH_ADDR` when starting the connector. It then answers `/healthz`,
and `/metrics` in Prometheus format:

```sh
sudo AJAR_HEALTH_ADDR=0.0.0.0:9090 ajar-connectors start radar-1
```

With systemd, add `Environment=AJAR_HEALTH_ADDR=0.0.0.0:9090` under `[Service]`
with `sudo systemctl edit ajar-connector@radar-1`.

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

The connector calls out to the address in your invite, usually on port 443 or
4222, and Ajar never calls in. Open a port only for equipment that sends to the
connector, and for health and metrics if you turn them on.

A connector uses about 10 MB of memory and handles about 50,000 events a second
on one laptop core. `scripts/footprint.sh` measures it on your machine.

[Back to the start](../README.md#find-what-you-need)
