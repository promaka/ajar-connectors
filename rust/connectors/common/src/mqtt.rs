// SPDX-License-Identifier: Apache-2.0
//! MQTT transport: subscribe to a topic; each message payload is one frame. The
//! client reconnects underneath, and the source resubscribes.

use std::time::Duration;

use anyhow::Context;
use rumqttc::{
    AsyncClient, Event, EventLoop, MqttOptions, Packet, QoS, SubscribeReasonCode, TlsConfiguration,
    Transport,
};
use uuid::Uuid;

use crate::runtime::FrameSource;

pub type Options = crate::config::MqttOptions;

pub struct MqttSource {
    client: AsyncClient,
    eventloop: EventLoop,
    topic: String,
}

#[async_trait::async_trait]
impl FrameSource for MqttSource {
    async fn recv(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            match self.eventloop.poll().await {
                Ok(Event::Incoming(Packet::Publish(p))) => {
                    let n = p.payload.len().min(buf.len());
                    buf[..n].copy_from_slice(&p.payload[..n]);
                    return Ok(n);
                }
                Ok(Event::Incoming(Packet::ConnAck(_))) => self
                    .client
                    .subscribe(self.topic.as_str(), QoS::AtMostOnce)
                    .await
                    .map_err(std::io::Error::other)?,
                Ok(Event::Incoming(Packet::SubAck(ack)))
                    if ack.return_codes.contains(&SubscribeReasonCode::Failure) =>
                {
                    tracing::error!(topic = %self.topic, "mqtt broker refused the subscription");
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "mqtt connection error, reconnecting");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    }

    fn describe(&self) -> String {
        format!("mqtt {}", self.topic)
    }
}

/// Build an MQTT source; the connection opens on the first read.
pub fn open(opts: &Options) -> anyhow::Result<MqttSource> {
    let tls = opts.tls || opts.tls_ca.is_some();
    let (host, port) = match opts.host.rsplit_once(':') {
        Some((h, p)) => (
            h,
            p.parse()
                .map_err(|_| anyhow::anyhow!("mqtt host port '{p}'"))?,
        ),
        None => (opts.host.as_str(), if tls { 8883 } else { 1883 }),
    };
    // Random, as a broker drops the earlier of two sessions under one id. MQTT
    // 3.1.1 obliges a broker to accept ids of up to 23 characters only.
    let client_id = opts.client_id.clone().unwrap_or_else(|| {
        let random = Uuid::new_v4().simple().to_string();
        format!("ajar{}", &random[..19])
    });
    let mut mqtt = MqttOptions::new(client_id, (host, port));
    mqtt.set_keep_alive(30);
    // The largest frame the runtime reads, under the longest topic.
    let packet_max = crate::MAX_FRAME_BYTES + usize::from(u16::MAX) + 4;
    mqtt.set_max_packet_size(packet_max, packet_max);
    if tls {
        crate::nats::install_crypto_provider();
        mqtt.set_transport(Transport::tls_with_config(match &opts.tls_ca {
            Some(path) => TlsConfiguration::Simple {
                ca: std::fs::read(path).with_context(|| format!("reading mqtt tls_ca {path}"))?,
                alpn: None,
                client_auth: None,
            },
            None => TlsConfiguration::try_default_rustls()
                .context("loading the system's root certificates")?,
        }));
    }
    match (&opts.username, &opts.password_file) {
        (Some(user), Some(path)) => {
            anyhow::ensure!(tls, "an mqtt password needs tls = true");
            let password = std::fs::read_to_string(path)
                .with_context(|| format!("reading mqtt password_file {path}"))?;
            let password = password.trim();
            anyhow::ensure!(!password.is_empty(), "mqtt password_file {path} is empty");
            mqtt.set_credentials(user, password.to_string());
        }
        (Some(user), None) => {
            mqtt.set_username(user);
        }
        (None, Some(_)) => anyhow::bail!("an mqtt password_file needs a username"),
        (None, None) => {}
    }
    let (client, eventloop) = AsyncClient::builder(mqtt).capacity(64).build();
    Ok(MqttSource {
        client,
        eventloop,
        topic: opts.topic.clone(),
    })
}

/// Log in and subscribe, waiting at most `wait` for the broker to accept.
pub async fn probe(opts: &Options, wait: Duration) -> anyhow::Result<()> {
    let mut src = open(opts)?;
    let accepted = async {
        loop {
            match src.eventloop.poll().await? {
                Event::Incoming(Packet::ConnAck(_)) => {
                    src.client
                        .subscribe(src.topic.as_str(), QoS::AtMostOnce)
                        .await?;
                }
                Event::Incoming(Packet::SubAck(ack)) => {
                    anyhow::ensure!(
                        !ack.return_codes.contains(&SubscribeReasonCode::Failure),
                        "the broker refused the subscription to {}",
                        src.topic
                    );
                    return Ok(());
                }
                _ => {}
            }
        }
    };
    tokio::time::timeout(wait, accepted)
        .await
        .with_context(|| format!("{} did not accept the login in time", opts.host))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
    use tokio_rustls::rustls::ServerConfig;
    use tokio_rustls::TlsAcceptor;

    const LONG: usize = 20_000;

    fn options(host: &str) -> Options {
        Options {
            host: host.into(),
            topic: "feeds/#".into(),
            client_id: None,
            tls: false,
            tls_ca: None,
            username: None,
            password_file: None,
        }
    }

    fn open_error(opts: Options) -> String {
        open(&opts).err().unwrap().to_string()
    }

    /// One MQTT packet shorter than 128 bytes, without its two header bytes.
    async fn packet(stream: &mut (impl AsyncRead + Unpin)) -> Vec<u8> {
        let mut head = [0u8; 2];
        stream.read_exact(&mut head).await.unwrap();
        let mut body = vec![0u8; head[1] as usize];
        stream.read_exact(&mut body).await.unwrap();
        body
    }

    #[tokio::test]
    async fn logs_in_over_tls_and_reads_messages() {
        crate::nats::install_crypto_provider();
        let issued = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let ca = dir.path().join("ca.pem");
        let password = dir.path().join("password");
        std::fs::write(&ca, issued.cert.pem()).unwrap();
        std::fs::write(&password, "s3cret\n").unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(
            ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(
                    vec![CertificateDer::from(issued.cert.der().to_vec())],
                    PrivateKeyDer::try_from(issued.signing_key.serialize_der()).unwrap(),
                )
                .unwrap(),
        ));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (connect_tx, connect_rx) = tokio::sync::oneshot::channel();
        let broker = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut tls = acceptor.accept(tcp).await.unwrap();
            let connect = packet(&mut tls).await;
            tls.write_all(&[0x20, 2, 0, 0]).await.unwrap();
            let subscribe = packet(&mut tls).await;
            tls.write_all(&[0x90, 3, subscribe[0], subscribe[1], 0])
                .await
                .unwrap();
            tls.write_all(b"\x30\x0e\x00\x07feeds/ahello")
                .await
                .unwrap();
            tls.write_all(b"\x30\xa9\x9c\x01\x00\x07feeds/a")
                .await
                .unwrap();
            tls.write_all(&[b'x'; LONG]).await.unwrap();
            connect_tx.send(connect).unwrap();
            // Held open until the test ends, so the client sees no disconnect.
            std::future::pending::<()>().await;
        });

        let mut src = open(&Options {
            tls_ca: Some(ca.to_string_lossy().into_owned()),
            username: Some("radar-1".into()),
            password_file: Some(password.to_string_lossy().into_owned()),
            ..options(&format!("localhost:{port}"))
        })
        .unwrap();
        let mut buf = vec![0u8; crate::MAX_FRAME_BYTES];
        let n = src.recv(&mut buf).await.unwrap();
        assert_eq!(&buf[..n], b"hello");
        let n = src.recv(&mut buf).await.unwrap();
        assert_eq!(n, LONG, "a message over the client's default limit");

        let connect = connect_rx.await.unwrap();
        for field in [&b"\x00\x07radar-1"[..], b"\x00\x06s3cret"] {
            assert!(connect.windows(field.len()).any(|w| w == field));
        }
        broker.abort();
    }

    /// A full request queue would block the source for good.
    #[tokio::test(start_paused = true)]
    async fn a_long_outage_leaves_the_request_queue_empty() {
        let mut src = open(&options("127.0.0.1:1")).unwrap();
        let outage = Duration::from_secs(600);
        let mut buf = [0u8; 8];
        assert!(tokio::time::timeout(outage, src.recv(&mut buf))
            .await
            .is_err());
        src.client.try_subscribe("t", QoS::AtMostOnce).unwrap();
    }

    #[tokio::test]
    async fn probe_reports_a_refused_login_and_subscription() {
        for (connack, suback, reason) in [(5, 0, "NotAuthorized"), (0, 0x80, "refused the sub")] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let host = listener.local_addr().unwrap().to_string();
            let broker = tokio::spawn(async move {
                let (mut tcp, _) = listener.accept().await.unwrap();
                packet(&mut tcp).await;
                tcp.write_all(&[0x20, 2, 0, connack]).await.unwrap();
                if connack == 0 {
                    let subscribe = packet(&mut tcp).await;
                    tcp.write_all(&[0x90, 3, subscribe[0], subscribe[1], suback])
                        .await
                        .unwrap();
                }
                tcp
            });
            let err = probe(&options(&host), Duration::from_secs(5))
                .await
                .unwrap_err();
            assert!(format!("{err:#}").contains(reason), "{err:#}");
            broker.await.unwrap();
        }
    }

    #[test]
    fn password_without_tls_is_refused() {
        let password = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(password.path(), "s3cret").unwrap();
        let err = open_error(Options {
            username: Some("radar-1".into()),
            password_file: Some(password.path().to_string_lossy().into_owned()),
            ..options("localhost")
        });
        assert!(err.contains("needs tls"), "{err}");
    }

    #[test]
    fn password_without_username_is_refused() {
        let err = open_error(Options {
            tls: true,
            password_file: Some("unread".into()),
            ..options("localhost")
        });
        assert!(err.contains("needs a username"), "{err}");
    }

    #[test]
    fn empty_password_file_is_refused() {
        let password = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(password.path(), " \n").unwrap();
        let err = open_error(Options {
            tls: true,
            username: Some("radar-1".into()),
            password_file: Some(password.path().to_string_lossy().into_owned()),
            ..options("localhost")
        });
        assert!(err.contains("is empty"), "{err}");
    }
}
