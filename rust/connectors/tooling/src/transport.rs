// SPDX-License-Identifier: Apache-2.0
//! The `--transport` notation that `ajar invite` and `ajar-connectors join` share. It only
//! turns the text into a connector's `[transport]` table; the connector checks the table when
//! it loads its config.

use serde_json::{Map, Number, Value};

#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    #[error("transport entry is not key=value: {0}")]
    NotKeyValue(String),
    #[error("transport has no kind: {0}")]
    NoKind(String),
    #[error("not a number in {spec}: {number}")]
    NotANumber { spec: String, number: String },
    #[error("transport not understood: {0}; give it as kind=<kind>,<key>=<value>,...")]
    NotUnderstood(String),
}

/// `key=value[,key=value...]`, e.g. `kind=tcp-server,bind=0.0.0.0:10110,framing=line`.
/// Numbers and booleans are written as such so the connector's types match; a quoted value
/// stays a string. The `kind:host:port` short forms read the same.
pub fn parse(spec: &str) -> Result<Map<String, Value>, TransportError> {
    if !spec.contains('=') {
        return short_form(spec);
    }
    let mut table = Map::new();
    for pair in spec.split(',') {
        let (key, value) = pair
            .split_once('=')
            .filter(|(key, _)| !key.is_empty())
            .ok_or_else(|| TransportError::NotKeyValue(pair.to_owned()))?;
        table.insert(key.to_owned(), scalar(value));
    }
    if !table.contains_key("kind") {
        return Err(TransportError::NoKind(spec.to_owned()));
    }
    Ok(table)
}

fn scalar(value: &str) -> Value {
    if let Some(quoted) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        return quoted.into();
    }
    if let Ok(n) = value.parse::<i64>() {
        return n.into();
    }
    if let Some(n) = value.parse::<f64>().ok().and_then(Number::from_f64) {
        return n.into();
    }
    match value {
        "true" => true.into(),
        "false" => false.into(),
        _ => value.into(),
    }
}

fn short_form(spec: &str) -> Result<Map<String, Value>, TransportError> {
    let number = |n: &str| -> Result<u32, TransportError> {
        n.parse().map_err(|_| TransportError::NotANumber {
            spec: spec.to_owned(),
            number: n.to_owned(),
        })
    };
    let parts: Vec<&str> = spec.split(':').collect();
    let entries: Vec<(&str, Value)> = match parts.as_slice() {
        ["udp", host, port] => vec![
            ("kind", "udp".into()),
            ("bind", format!("{host}:{port}").into()),
        ],
        ["udp-multicast", host, port, group] => vec![
            ("kind", "udp-multicast".into()),
            ("bind", format!("{host}:{port}").into()),
            ("group", (*group).into()),
        ],
        ["tcp-server", host, port] => vec![
            ("kind", "tcp-server".into()),
            ("bind", format!("{host}:{port}").into()),
        ],
        ["tcp-client", host, port] => vec![
            ("kind", "tcp-client".into()),
            ("connect", format!("{host}:{port}").into()),
        ],
        ["serial", device] => vec![("kind", "serial".into()), ("device", (*device).into())],
        ["serial", device, baud] => vec![
            ("kind", "serial".into()),
            ("device", (*device).into()),
            ("baud", number(baud)?.into()),
        ],
        ["file", path] => vec![("kind", "file".into()), ("path", (*path).into())],
        ["dir", path] => vec![("kind", "dir".into()), ("path", (*path).into())],
        ["dds", domain, topic, rest @ ..] if !rest.is_empty() => {
            let (type_name, payload) = match rest.split_last() {
                Some((payload, type_name))
                    if ["body", "octets", "string"].contains(payload) && !type_name.is_empty() =>
                {
                    (type_name.join(":"), *payload)
                }
                _ => (rest.join(":"), "body"),
            };
            vec![
                ("kind", "dds".into()),
                ("domain", number(domain)?.into()),
                ("topic", (*topic).into()),
                ("type_name", type_name.into()),
                ("payload", payload.into()),
            ]
        }
        _ => return Err(TransportError::NotUnderstood(spec.to_owned())),
    };
    Ok(entries
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(spec: &str) -> Map<String, Value> {
        parse(spec).unwrap_or_else(|e| panic!("{spec}: {e}"))
    }

    #[test]
    fn any_kind_passes_through_unchanged() {
        let t = table("kind=rest-poll,url=https://feed.local/tracks,interval_secs=5");
        assert_eq!(t["kind"], "rest-poll");
        assert_eq!(t["url"], "https://feed.local/tracks");
        assert_eq!(t["interval_secs"], 5);
    }

    #[test]
    fn numbers_and_booleans_keep_their_type() {
        let t = table("kind=file,path=/var/feed/ais.log,from_start=true,framing=line");
        assert_eq!(t["from_start"], true);
        assert_eq!(
            table("kind=serial,device=/dev/ttyUSB0,baud=38400")["baud"],
            38400
        );
        assert_eq!(
            table("kind=pcap-replay,path=/x.pcap,speed=2.5")["speed"],
            2.5
        );
        assert_eq!(table(r#"kind=mqtt,host=broker,topic="42""#)["topic"], "42");
    }

    #[test]
    fn a_table_without_kind_is_refused() {
        assert!(parse("bind=0.0.0.0:6969").is_err());
        assert!(parse("kind=udp,bind").is_err());
    }

    #[test]
    fn short_forms_match_their_long_forms() {
        for (short, long) in [
            ("udp:0.0.0.0:8600", "kind=udp,bind=0.0.0.0:8600"),
            (
                "udp-multicast:0.0.0.0:6969:239.2.3.1",
                "kind=udp-multicast,bind=0.0.0.0:6969,group=239.2.3.1",
            ),
            (
                "tcp-server:0.0.0.0:10110",
                "kind=tcp-server,bind=0.0.0.0:10110",
            ),
            (
                "tcp-client:10.0.0.5:30003",
                "kind=tcp-client,connect=10.0.0.5:30003",
            ),
            (
                "serial:/dev/ttyUSB0:57600",
                "kind=serial,device=/dev/ttyUSB0,baud=57600",
            ),
            ("file:/var/feed/ais.log", "kind=file,path=/var/feed/ais.log"),
            ("dir:/var/feed/in", "kind=dir,path=/var/feed/in"),
        ] {
            assert_eq!(table(short), table(long), "{short}");
        }
    }

    #[test]
    fn short_dds_keeps_the_type_name() {
        let t = table("dds:3:RadarAsterix:Radar::AsterixBlock:octets");
        assert_eq!(t["domain"], 3);
        assert_eq!(t["type_name"], "Radar::AsterixBlock");
        assert_eq!(t["payload"], "octets");
        assert_eq!(table("dds:5:Tracks:Tracks::Track")["payload"], "body");
        assert_eq!(table("dds:1:42:T")["topic"], "42");
        assert!(parse("dds:0:RadarAsterix").is_err());
    }

    #[test]
    fn unknown_short_form_names_the_long_form() {
        let e = parse("mqtt:broker:1883").unwrap_err();
        assert!(e.to_string().contains("kind=<kind>"), "{e}");
    }
}
