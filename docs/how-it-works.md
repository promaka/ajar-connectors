<!-- SPDX-License-Identifier: Apache-2.0 -->
# How it works

```mermaid
flowchart LR
    A[Equipment] -->|its own format| B[Connector]
    B -->|signed event| C[Message bus<br/>NATS]
    C --> D[Ajar<br/>checks, stores, signs again]
    D -->|signed event| E[Message bus]
    E --> F[Outgoing connector<br/>or your app]
```

A connector does four things to each message:

1. **Read** it, and work out what it says: a position, a speed, a name.
2. **Build** one event from it, in the same shape whatever the equipment.
3. **Sign** the event with the connector's private key.
4. **Send** it to the message bus, where Ajar picks it up.

The connector and Ajar never connect to each other directly. Both connect out to
the bus, so neither needs an opening in its firewall.

## Nothing is lost

The original bytes travel inside the event, unchanged, next to the fields the
connector understood. A field nobody uses today can still be read from them later.

## Why you can trust an event

The signature covers every byte of the event. If one changes on the way, the
check fails. So trust does not depend on the network, or on who passed the event
along.

Ajar checks each event in this order:

1. **Signature.** Was it signed with the key registered for this connector?
2. **Policy.** May this connector send this kind of thing, this often?
3. **Names.** Is it a kind of thing Ajar knows? Fields it does not know are set
   aside as metadata. A site in strict mode refuses the event instead.

What passes is stored and signed again with Ajar's own key. An outgoing
connector, or your app, checks that key.

Check a signature yourself, with no network and no Ajar, with
[`ajar-verify`](wire-contract-v1.md#3-the-seal).

## The keys

| Key | Who holds the private half | What it proves |
|---|---|---|
| Signing key | The connector | This connector sent the event |
| Connection certificate | The connector | It may use the message bus |
| Ajar's egress key | Ajar | The event passed Ajar's checks |

`join` puts them in place from the invite. An invite is signed too, so `join`
notices a change made after it was signed. It cannot tell you who sent it, so get
it over a channel you trust.

## Build once, keep running

**A connector that works today keeps working. You are never forced to upgrade.**

What matters is the event format, called `contract-v1`, and it is frozen. Ajar
goes on accepting it, whichever version of a connector sent it. Within `v1` we
never remove or change a field, and never refuse an event that was valid before.
New optional fields can be added. The full promise is in the
[wire contract](wire-contract-v1.md#7-what-is-frozen).

Three things have a version, and each moves on its own:

| What | Example | Changes when |
|---|---|---|
| Event format | `v1` | Almost never. A `v2` would run beside `v1` |
| Library, for all languages | `v0.6.6` | You choose to upgrade |
| Each connector | `adsb-v0.8.0` | You choose to upgrade |

Renaming or removing something a connector sends is always a new major version.

## Does my code make the right bytes?

Every library must produce exactly the same bytes for the same event. The
[wire contract](wire-contract-v1.md#6-proving-conformance) shows how to prove
yours does, offline.

[Back to the start](../README.md#find-what-you-need)
