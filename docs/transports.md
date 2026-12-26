<!-- SPDX-License-Identifier: Apache-2.0 -->
# Transports

How your equipment's data reaches the connector. `ajar-connectors join` asks for
the common ones, and `ajar-connectors settings radar-1` changes them.

| Your equipment... | Use |
|---|---|
| Sends network packets to one address | [`udp`](#udp) |
| Sends network packets to a group address | [`udp-multicast`](#udp-multicast) |
| Waits for you to connect to it | [`tcp-client`](#tcp-client) |
| Connects to you | [`tcp-server`](#tcp-server) |
| Has a serial cable | [`serial`](#serial) |
| Publishes to an MQTT broker | [`mqtt`](#mqtt) |
| Publishes on DDS or ROS 2 | [`dds`](#dds) |
| Calls a web address (webhook) | [`http-server`](#http-server) |
| Has a web API you ask | [`rest-poll`](#rest-poll) |
| Has a WebSocket feed | [`ws-client`](#ws-client) |
| Writes to a file | [`file`](#file) |
| Drops files in a folder | [`dir`](#dir) |
| Comes with its own program | [`exec`](#exec), or [`stdin`](#stdin) |
| Was recorded with Wireshark | [`pcap-replay`](#pcap-replay) |

Set any of them when you join:

```sh
sudo ajar-connectors join radar-1.invite --transport kind=udp,bind=0.0.0.0:8600
```

In a config file, the same settings go in the `[transport]` table, as below. The
values shown for optional settings are the defaults, unless the comment says
"unset". One message can be at most 64 KiB; a longer one is dropped.

**Anything that can reach a `udp`, `udp-multicast` or `tcp-server` port can send
data that the connector signs.** Keep those ports on a network you trust.

## Framing

`tcp-client`, `tcp-server`, `file` and `stdin` need to know where one message ends:

| `framing` | One message is |
|---|---|
| `line` (default) | One line of text |
| `length-delimited` | A 2-byte big-endian length, then the message |
| `length-u32le` | A 4-byte little-endian length, then the message. SAPIENT uses this |

`exec`, `serial` and `dir` always read lines.

## `udp`

```toml
[transport]
kind = "udp"
bind = "0.0.0.0:8600"        # the address and port to listen on
```

## `udp-multicast`

```toml
[transport]
kind = "udp-multicast"
bind = "0.0.0.0:6969"
group = "239.2.3.1"
interface = "192.168.1.20"   # optional, unset: this machine's address on the feed's network
```

Set `interface` on a machine with two networks, or it may hear nothing.

## `tcp-client`

```toml
[transport]
kind = "tcp-client"
connect = "radar.example:9000"
framing = "line"             # optional
```

It reconnects by itself. There is no TLS.

## `tcp-server`

```toml
[transport]
kind = "tcp-server"
bind = "0.0.0.0:9000"
framing = "line"             # optional
```

Several sources can connect at once. There is no TLS.

## `serial`

```toml
[transport]
kind = "serial"
device = "/dev/ttyUSB0"
baud = 38400                 # optional
```

Built into `ais-nmea` only. If lines are too long or garbled, `baud` is probably wrong.

## `mqtt`

```toml
[transport]
kind = "mqtt"
host = "broker.example:8883" # without a port: 8883 with TLS, 1883 without
topic = "sensors/+/tracks"   # wildcards work
tls = true                   # optional, false: check the broker with the system's certificates
tls_ca = "/etc/ajar/ca.crt"  # optional, unset: check it with this file instead; turns TLS on
username = "radar-1"         # optional, unset
password_file = "/etc/ajar/radar-1.mqtt"  # optional, unset: needs username and TLS
client_id = "radar-1"        # optional, random: set it only if the broker asks for one
```

Messages sent while the connector is disconnected are missed (QoS 0). Two
connectors with the same `client_id` keep disconnecting each other.

## `dds`

```toml
[transport]
kind = "dds"
domain = 0                   # optional
topic = "RadarTracks"        # exactly as published
type_name = "Tracks::Track"  # exactly as published
reliability = "best-effort"  # optional: or "reliable", if the publisher is too
payload = "body"             # optional, see below
interface_ip = "192.168.1.20"  # optional, unset: use only this network
```

If `topic`, `type_name` or `reliability` does not match, nothing arrives and there
is no error. `ajar-connectors check` says which one is wrong.

| `payload` | The connector gets |
|---|---|
| `body` | The message as published, in CDR |
| `octets` | The bytes, when the type has one `sequence<octet>` field |
| `string` | The text, when the type has one `string` field, such as ROS 2 `std_msgs/String` |

`octets` and `string` skip samples in a delimited or parameter-list encoding. Only
the default partition is read. The connector holds 4,096 samples, then drops the
oldest.

## `http-server`

```toml
[transport]
kind = "http-server"
bind = "0.0.0.0:8443"
path = "/hook"                          # optional, "/"
tls_cert = "/etc/ajar/webhook.crt"      # optional, unset: with tls_key
tls_key = "/etc/ajar/webhook.key"
tls_client_ca = "/etc/ajar/senders.crt" # optional, unset: senders must show a certificate from it
token = "<secret>"                      # optional, unset: senders put it in X-Ajar-Token; needs TLS
```

Each `POST` or `PUT` body is one message, over HTTP/1.1. Prefer `tls_client_ca` to
`token`. Without TLS, anyone on the network can read the data.

| Answer | Meaning |
|---|---|
| 204 | Accepted. An empty body gets this too, and makes no message |
| 400, 404, 405, 501 | A bad request, path, method or transfer encoding |
| 401 | Wrong or missing `token` |
| 413 | Over 64 KiB |
| 503 | Too busy. Send it again after `Retry-After` |

A request must arrive within 30 seconds.

## `rest-poll`

```toml
[transport]
kind = "rest-poll"
url = "https://api.example.com/tracks"
interval_secs = 30           # optional
body = '{"area":"north"}'    # optional, unset: sends a POST with this JSON, not a GET
records = "/data/tracks"     # optional, unset: where the list is; each item is one message
auth_header = "Bearer <token>"  # optional, unset: or the oauth table, not both

[transport.oauth]            # optional: OAuth 2.0 client credentials
token_url = "https://auth.example.com/oauth2/token"
client_id = "acme-1"
client_secret_file = "/etc/ajar/acme-1.secret"
scope = "tracks"             # optional, unset
```

Built into `generic` only. Use `records = ""` when the whole answer is a list.
Without `records`, the whole answer is one message. A failed request is tried again
at the next interval. An answer over 16 MiB is refused, and only the first page of a
paged API is read.

## `ws-client`

```toml
[transport]
kind = "ws-client"
url = "wss://feed.example.com/stream"
subscribe = '{"action":"subscribe","channel":"tracks"}'  # optional, unset: sent on every connect

[transport.headers]          # optional
Authorization = "Bearer <token>"
```

No released connector includes it: see [Build features](#build-features). Most feeds
send nothing until they get a `subscribe` message. The server's certificate must come
from a public authority.

## `file`

```toml
[transport]
kind = "file"
path = "/var/log/feed.log"   # must exist when the connector starts
from_start = false           # optional: true also reads what is already there
framing = "line"             # optional
```

It follows new lines, and starts again from the top when the file gets shorter.

## `dir`

```toml
[transport]
kind = "dir"
path = "/data/drop"          # must exist when the connector starts
process_existing = false     # optional: true also reads files already there
```

A file is read once it stops growing for about a second, so write it elsewhere and
move it in. Files stay in the folder, so clean it up: past 100,000 names the oldest
are read again. With `process_existing = true`, a restart reads everything again.

## `exec`

```toml
[transport]
kind = "exec"
command = "vendor-cli"
args = ["--stream"]          # optional
```

It reads what the program prints, and starts it again if it stops.

## `stdin`

```toml
[transport]
kind = "stdin"
framing = "line"             # optional
```

For a connector you run by hand: `producer | ajar-generic config.toml`.

## `pcap-replay`

```toml
[transport]
kind = "pcap-replay"
path = "/data/radar.pcap"
port = 8600                  # optional, unset: only packets to this UDP port
speed = 1.0                  # optional: 10 is ten times faster
loop = false                 # optional: true replays forever
max_gap_ms = 5000            # optional: the longest wait between packets
```

It replays IPv4 UDP packets from a classic pcap. Convert a pcapng with
`tshark -F pcap -r in.pcapng -w out.pcap`. Without `loop`, the connector stays up
after the last packet.

## Build features

To add `serial`, `rest-poll` or `ws-client` to a connector that does not have it,
build it yourself with the feature `serial`, `rest-poll` or `websocket`:

```bash
cargo build --release -p ajar-asterix --features ajar-connector-common/websocket
```

`mqtt` and `dds` are in every connector that reads into Ajar.
`--no-default-features` leaves them out.

[Back to the start](../README.md#find-what-you-need)
