// SPDX-License-Identifier: Apache-2.0
//! `join` enrols a connector on this machine from an invite: check the invite, check the
//! machine, run the preflight, show the plan, then create and start the instance. `request`
//! makes the keys for an invite that should carry none.

use std::path::PathBuf;

use ajar_doctor::report::Status;
use ajar_tooling::invite::{ConnectorId, ConnectorType, Invite};
use ajar_tooling::prompt::{MenuOption, Plan, Prompt};
use ajar_tooling::releases::Platform;
use ajar_tooling::request::Role;
use anyhow::Context as _;
use serde_json::{Map, Value};

use crate::connectors::{ConnectorVersion, Location, Overview};
use crate::context::Context;
use crate::instances::StagedInstance;

#[derive(Debug, clap::Args)]
pub struct JoinArgs {
    /// The invite file from the operator.
    pub invite: PathBuf,
    /// Check the invite, this machine and the connection, and change nothing.
    #[arg(long)]
    pub check: bool,
    /// Create the instance without starting it. Failed network checks don't stop the join then.
    #[arg(long)]
    pub no_start: bool,
    /// The installed version to run. Without it, the newest installed version.
    #[arg(long)]
    pub version: Option<String>,
    /// The egress connector's delivery target, such as tls://takserver:8089.
    #[arg(long)]
    pub target: Option<String>,
    /// How a producer gets its feed, when the invite leaves it to the join: such as
    /// tcp-client:10.0.0.6:30003, or kind=udp,bind=0.0.0.0:6969.
    #[arg(long)]
    pub transport: Option<String>,
    /// A settings.toml to copy into the instance.
    #[arg(long)]
    pub settings: Option<PathBuf>,
    /// Delete the invite file after joining, without asking.
    #[arg(long)]
    pub delete_invite: bool,
    /// Skip the confirmation.
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, clap::Args)]
pub struct RequestArgs {
    /// The connector type, such as adsb.
    pub connector: String,
    /// The connector ID to ask the operator for, such as radar-1.
    pub connector_id: String,
    /// The connector's role: it publishes events or reads Core's egress. Without it, request asks.
    #[arg(long, value_enum)]
    pub role: Option<RoleArg>,
    /// Skip the confirmation.
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum RoleArg {
    Producer,
    Consumer,
}

pub fn join(ctx: &Context, prompt: &mut Prompt, args: JoinArgs) -> anyhow::Result<()> {
    // Doctor steps about what the connector meets once it starts: the network and its feed.
    // `--no-start` lets the join go ahead when only these fail.
    const START_STEPS: [&str; 5] = ["endpoint", "tls handshake", "clock", "target", "transport"];
    prompt.say(&format!("Joining with {}...", args.invite.display()))?;
    let root = ctx.root()?;
    let mut staged = StagedInstance::stage(root, &args.invite)?;
    let invite = staged.invite().clone();
    let connector_id = invite.connector_id();
    let connector_type = invite.connector_type();
    prompt.say(&format!(
        "{} is intact: it enrols {connector_id} ({connector_type}).",
        args.invite.display()
    ))?;

    let version = match &args.version {
        Some(text) => ConnectorVersion::try_from(text.clone())?,
        None => Overview::on_machine(root, Platform::current())?
            .on_machine_connectors()
            .iter()
            .filter(|c| &c.connector_type == connector_type)
            .filter(|c| matches!(c.location, Location::Installed(_)))
            .map(|c| c.version.clone())
            .max()
            .with_context(|| {
                format!(
                    "{connector_type} is not installed: run `ajar-connectors install \
                     {connector_type}`, then join again"
                )
            })?,
    };
    let target = match &invite {
        Invite::Producer(_) => args.target,
        Invite::Consumer(_) => match args.target {
            Some(target) => Some(target),
            None => Some(ask_target(prompt, connector_id, None)?),
        },
    };
    let transport = match &invite {
        Invite::Producer(producer) => {
            let transport = if let Some(transport) = &producer.transport {
                if args.transport.is_some() {
                    anyhow::bail!(
                        "the invite sets {connector_id}'s transport, so --transport can't"
                    );
                }
                transport.clone()
            } else if let Some(spec) = &args.transport {
                ajar_tooling::transport::parse(spec)?
            } else {
                ask_transport(prompt, connector_id, None)?
            };
            Some(transport)
        }
        Invite::Consumer(_) => {
            if args.transport.is_some() {
                anyhow::bail!("--transport is for a producer, and {connector_id} is a consumer");
            }
            None
        }
    };
    let reading = transport
        .as_ref()
        .map(|transport| format!(", reading {}", describe(transport)))
        .unwrap_or_default();
    let instance = staged.prepare(
        root,
        version.clone(),
        target,
        transport,
        args.settings.as_deref(),
    )?;

    let findings = instance.preflight()?;
    let (report, _) = ajar_doctor::report::render(&findings);
    prompt.say(report.trim_end())?;
    let failed: Vec<&str> = findings
        .iter()
        .filter(|f| f.status == Status::Fail)
        .map(|f| f.step)
        .collect();
    let blocking: Vec<&str> = failed
        .iter()
        .copied()
        .filter(|step| !(args.no_start && START_STEPS.contains(step)))
        .collect();
    if args.check {
        prompt.note("Checked only: nothing was changed.")?;
        if !failed.is_empty() {
            anyhow::bail!("the preflight failed at {}", failed.join(", "));
        }
        return Ok(());
    }
    if !blocking.is_empty() {
        let start_only = blocking.iter().all(|step| START_STEPS.contains(step));
        let way_out = if start_only {
            ", or join with --no-start to create the instance without starting it"
        } else {
            ""
        };
        anyhow::bail!(
            "the preflight failed at {}: fix the first FAIL above{way_out}",
            blocking.join(", ")
        );
    }

    let mut plan = Plan::default();
    plan.add_step(format!(
        "create instance {connector_id} for {connector_type} {version} in {}{reading}",
        staged.dir().display()
    ));
    if !staged.invite_held_keys() {
        plan.add_step(format!(
            "move the keys from this machine's request for {connector_id} into it"
        ));
    }
    if !args.no_start {
        plan.add_step(format!("start {connector_id}"));
    }
    if args.delete_invite {
        plan.add_step(format!("delete {}", args.invite.display()));
    }
    if !prompt.confirm(&plan, args.yes)? {
        prompt.note("Nothing was changed.")?;
        return Ok(());
    }
    let invite_held_keys = staged.invite_held_keys();
    let instance = staged.commit()?;
    prompt.say(&format!("Created instance {connector_id}."))?;
    let mut start_failed = false;
    if !args.no_start {
        match instance.start(root) {
            Ok(pid) => prompt.say(&format!("{connector_id} is running as pid {pid}."))?,
            Err(e) => {
                start_failed = true;
                prompt.warn(&format!(
                    "{connector_id} was created but did not start: {e:#}\n\
                     See `ajar-connectors logs {connector_id}`, then `ajar-connectors start \
                     {connector_id}`."
                ))?;
            }
        }
    }

    if args.delete_invite {
        std::fs::remove_file(&args.invite)
            .with_context(|| format!("deleting {}", args.invite.display()))?;
        prompt.say(&format!("Deleted {}.", args.invite.display()))?;
    } else if invite_held_keys {
        prompt.say(&format!(
            "{} holds {connector_id}'s private keys, which are now in the instance. Anyone who \
             has the file can connect as {connector_id}.",
            args.invite.display()
        ))?;
        let question = format!("Delete {}?", args.invite.display());
        if prompt.is_interactive() && prompt.ask_yes_no(&question, "--delete-invite", false)? {
            std::fs::remove_file(&args.invite)
                .with_context(|| format!("deleting {}", args.invite.display()))?;
            prompt.say(&format!("Deleted {}.", args.invite.display()))?;
        } else {
            prompt.warn(&format!(
                "{} is kept: delete it, or keep it somewhere only you can read",
                args.invite.display()
            ))?;
        }
    }
    if start_failed {
        anyhow::bail!("{connector_id} was created but is not running");
    }
    Ok(())
}

pub fn ask_target(
    prompt: &mut Prompt,
    connector_id: &ConnectorId,
    current: Option<&str>,
) -> anyhow::Result<String> {
    let question = format!("Where does {connector_id} deliver to (a URL or host:port)");
    Ok(prompt.ask(&question, "--target", current)?)
}

/// The transports the menu offers.
#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum TransportKind {
    TcpClient,
    TcpServer,
    Udp,
    UdpMulticast,
    Mqtt,
    Serial,
    File,
    Dir,
}

/// Asks how a producer gets its feed. The answers offered are `current`'s when it has the kind
/// chosen, and its settings that no question covers are kept. The kinds with more settings than
/// a few questions are set with `--transport`.
pub fn ask_transport(
    prompt: &mut Prompt,
    connector_id: &ConnectorId,
    current: Option<&Map<String, Value>>,
) -> anyhow::Result<Map<String, Value>> {
    let options = [
        MenuOption::available("connect to a feed (tcp-client)", TransportKind::TcpClient),
        MenuOption::available(
            "accept feeds that connect here (tcp-server)",
            TransportKind::TcpServer,
        ),
        MenuOption::available("receive datagrams (udp)", TransportKind::Udp),
        MenuOption::available(
            "join a multicast group (udp-multicast)",
            TransportKind::UdpMulticast,
        ),
        MenuOption::available("subscribe to an MQTT broker (mqtt)", TransportKind::Mqtt),
        MenuOption::available("read a serial port (serial)", TransportKind::Serial),
        MenuOption::available("follow a file (file)", TransportKind::File),
        MenuOption::available(
            "read the files dropped in a folder (dir)",
            TransportKind::Dir,
        ),
    ];
    let question = format!("How does {connector_id} get its feed?");
    let others = "Set any other kind with `--transport`. docs/transports.md in the \
                  ajar-connectors repository lists them.";
    let kind = *prompt.choose_explained(&question, Some(others), "--transport", &options)?;
    let kind_name = serde_json::to_value(kind)?;
    let mut transport = current
        .filter(|current| current.get("kind") == Some(&kind_name))
        .cloned()
        .unwrap_or_default();
    transport.insert("kind".to_owned(), kind_name);
    let mut ask = |key, question, default| ask_setting(prompt, &transport, key, question, default);
    let settings = match kind {
        TransportKind::TcpClient => vec![ask("connect", "Address of the feed (host:port)", None)?],
        TransportKind::TcpServer | TransportKind::Udp => {
            vec![ask("bind", "Address to listen on (host:port)", None)?]
        }
        TransportKind::UdpMulticast => vec![
            ask("bind", "Address to listen on (host:port)", None)?,
            ask("group", "Multicast group", None)?,
        ],
        TransportKind::Mqtt => ask_mqtt(prompt, &mut transport)?,
        TransportKind::Serial => {
            let device = ask("device", "Serial device", Some("/dev/ttyUSB0"))?;
            let baud = transport
                .get("baud")
                .map_or("38400".to_owned(), Value::to_string);
            let baud: u32 = prompt.ask_parsed("Baud rate", "--transport", Some(&baud))?;
            vec![device, ("baud", baud.into())]
        }
        TransportKind::File => vec![ask("path", "File to follow", None)?],
        TransportKind::Dir => vec![ask("path", "Folder", None)?],
    };
    for (key, value) in settings {
        transport.insert(key.to_owned(), value);
    }
    Ok(transport)
}

/// Asks for the MQTT settings, and removes the ones the answers rule out from `transport`.
fn ask_mqtt(
    prompt: &mut Prompt,
    transport: &mut Map<String, Value>,
) -> anyhow::Result<Vec<(&'static str, Value)>> {
    let known = transport.contains_key("host");
    let mut settings = vec![
        ask_setting(prompt, transport, "host", "Broker (host:port)", None)?,
        ask_setting(prompt, transport, "topic", "Topic, wildcards allowed", None)?,
    ];
    let tls =
        !known || transport.contains_key("tls_ca") || transport.get("tls") == Some(&true.into());
    let tls = prompt.ask_yes_no("Connect over TLS?", "--transport", tls)?;
    settings.push(("tls", tls.into()));
    if !tls {
        transport.remove("tls_ca");
    }
    let login = !known || transport.contains_key("username");
    if prompt.ask_yes_no("Does the broker ask for a login?", "--transport", login)? {
        let question = "File holding the password (full path)";
        settings.extend([
            ask_setting(prompt, transport, "username", "Username", None)?,
            ask_setting(prompt, transport, "password_file", question, None)?,
        ]);
    } else {
        transport.remove("username");
        transport.remove("password_file");
    }
    Ok(settings)
}

/// Asks for one text setting, offering the value `transport` has, else `default`.
fn ask_setting(
    prompt: &mut Prompt,
    transport: &Map<String, Value>,
    key: &'static str,
    question: &str,
    default: Option<&str>,
) -> anyhow::Result<(&'static str, Value)> {
    let offered = transport.get(key).and_then(Value::as_str).or(default);
    let answer = prompt.ask(question, "--transport", offered)?;
    Ok((key, answer.into()))
}

/// The transport as `--transport` writes it: its kind, then its settings, without the values
/// that can hold a secret.
pub fn describe(transport: &Map<String, Value>) -> String {
    const SECRET_KEYS: [&str; 5] = ["token", "headers", "auth_header", "body", "subscribe"];
    let settings =
        transport
            .iter()
            .filter(|(key, _)| *key != "kind")
            .map(|(key, value)| match value {
                _ if SECRET_KEYS.contains(&key.as_str()) => format!("{key}=(hidden)"),
                Value::String(text) => format!("{key}={text}"),
                other => format!("{key}={other}"),
            });
    let kind = transport
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    std::iter::once(kind.to_owned())
        .chain(settings)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn request(ctx: &Context, prompt: &mut Prompt, args: RequestArgs) -> anyhow::Result<()> {
    prompt.say(&format!("Making a request for {}...", args.connector_id))?;
    let root = ctx.root()?;
    let connector_type = ConnectorType::try_from(args.connector)?;
    let connector_id = ConnectorId::try_from(args.connector_id)?;
    let role = match args.role {
        Some(RoleArg::Producer) => Role::Producer,
        Some(RoleArg::Consumer) => Role::Consumer,
        None => {
            let options = [
                MenuOption::available("producer: publishes events to Core", Role::Producer),
                MenuOption::available("consumer: reads Core's egress", Role::Consumer),
            ];
            *prompt.choose(&format!("What does {connector_id} do?"), "--role", &options)?
        }
    };
    let request_path = ctx.current_dir.join(format!("{connector_id}.request"));
    if request_path.exists() {
        anyhow::bail!("{} already exists", request_path.display());
    }
    if root.instance_dir(&connector_id).exists() {
        anyhow::bail!("instance {connector_id} already exists on this machine");
    }
    let keys_dir = root.requests_dir().join(connector_id.as_str());
    if keys_dir.exists() {
        anyhow::bail!(
            "a request for {connector_id} was already made here, and its keys wait in {}",
            keys_dir.display()
        );
    }

    let mut plan = Plan::default();
    plan.add_step(format!(
        "create {connector_id}'s private keys in {}",
        keys_dir.display()
    ));
    plan.add_step(format!(
        "write {} with their public halves",
        request_path.display()
    ));
    if !prompt.confirm(&plan, args.yes)? {
        prompt.note("Nothing was changed.")?;
        return Ok(());
    }
    let (request, keys) =
        ajar_tooling::request::create(role, connector_id.clone(), connector_type)?;
    let keys_dir = crate::instances::store_request_keys(root, &connector_id, &keys)?;
    if let Err(e) = ajar_tooling::request::write(&request, &request_path) {
        let _ = std::fs::remove_dir_all(&keys_dir);
        return Err(e.into());
    }
    prompt.say(&format!(
        "Wrote {}. Send it to your operator: their invite will hold no private keys, and joins \
         only on this machine.",
        request_path.display()
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instances::Instance;
    use crate::testutil::{machine, producer, request_keys, write_answer, Machine};

    #[test]
    fn describe_hides_secrets() {
        let spec = "kind=http-server,bind=0.0.0.0:8080,token=s3cret";
        let transport = ajar_tooling::transport::parse(spec).unwrap();
        assert_eq!(
            describe(&transport),
            "http-server bind=0.0.0.0:8080 token=(hidden)"
        );
    }

    /// A producer whose bus nothing listens on, so the preflight's network steps fail.
    fn on_a_closed_bus() -> Invite {
        let mut invite = producer();
        if let Invite::Producer(p) = &mut invite {
            p.nats_url = "tls://127.0.0.1:1".into();
            p.transport = Some(ajar_tooling::transport::parse("udp:127.0.0.1:0").unwrap());
        }
        invite
    }

    fn join_args(invite: PathBuf, no_start: bool) -> JoinArgs {
        JoinArgs {
            invite,
            check: false,
            no_start,
            version: None,
            target: None,
            transport: None,
            settings: None,
            delete_invite: true,
            yes: true,
        }
    }

    #[test]
    fn the_transport_from_the_flag_goes_into_the_instance() {
        let machine = machine();
        let keys = request_keys(&machine);
        let mut left_to_the_join = on_a_closed_bus();
        if let Invite::Producer(p) = &mut left_to_the_join {
            p.transport = None;
        }
        let invite = write_answer(&machine, &left_to_the_join, &keys.mtls_key_pem);
        let Machine { tmp, root } = machine;
        let ctx = Context::in_root(root, tmp.path().to_path_buf());

        let mut args = join_args(invite, true);
        args.transport = Some("udp:127.0.0.1:0".into());
        join(&ctx, &mut Prompt::terminal(), args).unwrap();
        let instance = Instance::load(ctx.root().unwrap(), producer().connector_id()).unwrap();
        assert_eq!(
            instance.record.transport,
            Some(ajar_tooling::transport::parse("udp:127.0.0.1:0").unwrap())
        );
    }

    #[test]
    fn the_flag_cannot_change_a_transport_the_invite_sets() {
        let machine = machine();
        let keys = request_keys(&machine);
        let invite = write_answer(&machine, &on_a_closed_bus(), &keys.mtls_key_pem);
        let Machine { tmp, root } = machine;
        let ctx = Context::in_root(root, tmp.path().to_path_buf());

        let mut args = join_args(invite, true);
        args.transport = Some("udp:127.0.0.1:0".into());
        let err = join(&ctx, &mut Prompt::terminal(), args).unwrap_err();
        assert!(err.to_string().contains("the invite sets"), "{err}");
    }

    #[test]
    fn answer_joins_without_start_and_its_invite_is_deleted() {
        let machine = machine();
        let keys = request_keys(&machine);
        let invite = write_answer(&machine, &on_a_closed_bus(), &keys.mtls_key_pem);
        let Machine { tmp, root } = machine;
        let ctx = Context::in_root(root, tmp.path().to_path_buf());

        join(
            &ctx,
            &mut Prompt::terminal(),
            join_args(invite.clone(), true),
        )
        .unwrap();
        let root = ctx.root().unwrap();
        let connector_id = producer().connector_id().clone();
        assert!(root
            .instance_dir(&connector_id)
            .join("instance.toml")
            .is_file());
        assert!(!root.requests_dir().join(connector_id.as_str()).exists());
        assert!(
            !invite.exists(),
            "--delete-invite holds for an invite without keys"
        );
    }

    #[test]
    fn failed_network_check_stops_the_join_before_anything_changes() {
        let machine = machine();
        let keys = request_keys(&machine);
        let invite = write_answer(&machine, &on_a_closed_bus(), &keys.mtls_key_pem);
        let Machine { tmp, root } = machine;
        let ctx = Context::in_root(root, tmp.path().to_path_buf());

        let err = join(
            &ctx,
            &mut Prompt::terminal(),
            join_args(invite.clone(), false),
        )
        .unwrap_err();
        assert!(err.to_string().contains("--no-start"), "{err}");
        let root = ctx.root().unwrap();
        let connector_id = producer().connector_id().clone();
        assert!(!root.instance_dir(&connector_id).exists());
        assert!(root.requests_dir().join(connector_id.as_str()).exists());
        assert!(invite.exists());
    }
}
