<!-- SPDX-License-Identifier: Apache-2.0 -->
# Ajar for Python

For sending events from your own software, or reading Ajar's events into it. To
connect equipment, use a [ready-made connector](https://github.com/promaka/ajar-connectors/blob/main/README.md#connectors) instead.

| I want to... | Go to |
|---|---|
| Send events | [Send](#send) |
| Read Ajar's events | [Read](#read) |
| Send back what my model worked out | [Publishing derived events](#publishing-derived-events-ai-assessments) |

## Before you start

You need a name (`source_id`) and a signing key that Ajar knows. Make the key:

```bash
scripts/gen-connector-key.sh acme-radar-1
```

It writes `acme-radar-1.seed`, which stays secret, and prints the public key.
Send whoever runs Ajar the name, the public key and the
[types](https://github.com/promaka/ajar-connectors/blob/main/docs/mapping-to-mim.md#which-type) you will send. They give you an address and
three certificate files. Reading events needs Ajar's egress key too.

The certificate's key must be PKCS#8 (`BEGIN PRIVATE KEY`). If it says
`BEGIN EC PRIVATE KEY`, convert it:

```bash
openssl pkcs8 -topk8 -nocrypt -in client-sec1.key -out client.key
```

## Send

```bash
pip install "ajar-connector[producer]"
```

```python
import asyncio
import ssl

import nats
from ajar_connector import EventBuilder, SigningKey, canonical_bytes, ingest_headers, seal


async def main():
    key = SigningKey.from_seed(open("acme-radar-1.seed", "rb").read())
    event = (
        EventBuilder("acme-radar-1", "mim:aircraft")
        .new_id()
        .now()
        .location(25.27, 51.52, 10600.0)  # latitude, longitude, metres
        .attribute("speed", "231.50")  # metres a second
        .attribute("source_uid", "4CA2D6")  # your equipment's own id
        .payload(b"the bytes you received")
        .build()
    )

    tls = ssl.create_default_context(cafile="ca.pem")
    tls.load_cert_chain("client.pem", "client.key")
    bus = await nats.connect("tls://nats.operator.example:4443", tls=tls)
    await bus.publish(
        "ajar.ingest.acme-radar-1",
        seal(canonical_bytes(event), key),
        headers=ingest_headers(event),  # stops duplicates
    )
    await bus.drain()


asyncio.run(main())
```

`from_seed` takes the 32 raw bytes that the script writes. Read
[Mapping](https://github.com/promaka/ajar-connectors/blob/main/docs/mapping-to-mim.md) before you choose names and units: a wrong one gives
no error here.

To try it with no Ajar, copy the
[template](https://github.com/promaka/ajar-connectors/blob/main/python/examples/connector_template.py),
edit the function marked `EDIT`, and run:

```bash
echo '{"lat":26.4,"lon":50.9,"alt_m":11000,"quality":0.9}' \
  | python connector_template.py --dry-run
```

Without `--dry-run` it publishes. It reads `NATS_URL`, `AJAR_SOURCE_ID`,
`AJAR_SIGNING_SEED`, `AJAR_TLS_CA`, `AJAR_TLS_CERT`, `AJAR_TLS_KEY` and
`AJAR_HEALTH_ADDR`.

## Read

```bash
pip install "ajar-connector[consumer]"
```

```python
from ajar_connector.consumer import consume

async for delivery in consume(
    "tls://nats.operator.example:4443",
    subject="ajar.egress.signed.>",
    egress_verifying_key="<64-hex from your operator>",
    ca="ca.pem", cert="client.pem", key="client.key",
):
    handle(delivery.event)
```

You only see events whose signature is good. The rest are counted and dropped.
The same event can arrive twice, so skip an `event.id` you have already seen.
Never subscribe to `ajar.cue.>`: it is a separate channel for controlling
effectors.

## Publishing derived events (AI assessments)

If your software reads Ajar's events and works something out, send the result
back, saying which events it came from:

```bash
pip install "ajar-connector[producer]"
```

```python
from ajar_connector.producer import connect, publish_assessment

handle = await connect(
    "tls://nats.operator.example:4443",
    source_id="assess-1",
    signing_seed="./assess-1.seed",
    ca="ca.pem", cert="client.pem", key="client.key",
)

await publish_assessment(
    handle,
    entity_type="mim:vessel",
    model="assessment-engine@1.4",  # what worked it out
    derived_from=[source_event.id],  # what it was worked out from
    attributes={"threat_level": "High"},
)
```

`model` and `derived_from` are required. Pass
`skip_source_ids={"assess-1"}` to `consume`, so you never read your own results,
or `skip_derived=True` to skip every model's.
[`derived_producer.py`](https://github.com/promaka/ajar-connectors/blob/main/python/examples/derived_producer.py) shows the whole loop.

## Change the library

```bash
pip install -e ".[producer]" pytest && python -m pytest
PYTHONPATH=. python conformance/golden_vectors.py
```

## Check your bytes

The [wire contract](https://github.com/promaka/ajar-connectors/blob/main/docs/wire-contract-v1.md#6-proving-conformance) shows how to prove,
offline, that your code makes the bytes Ajar accepts.

[Back to the start](https://github.com/promaka/ajar-connectors/blob/main/README.md#find-what-you-need)
