// SPDX-License-Identifier: Apache-2.0
//! The commands on instances and their connectors: `run`, `start`, `stop`, `status`, `logs`,
//! `check`, `configure` and `remove`.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use ajar_doctor::report::Status;
use ajar_tooling::invite::{ConnectorId, Invite};
use ajar_tooling::prompt::{Plan, Prompt};
use ajar_tooling::releases::Platform;
use anyhow::Context as _;

use crate::commands::join;
use crate::connectors::{ConnectorVersion, Location, Overview};
use crate::context::Context;
use crate::instances::{Instance, ProcessState};

#[derive(Debug, clap::Args)]
pub struct RunArgs {
    /// An installed connector type, optionally with a version: adsb or adsb@0.6.7.
    pub connector: String,
    /// The connector's config file.
    pub config: PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct StartArgs {
    pub connector_id: String,
    /// Move the instance to this installed version first.
    #[arg(long)]
    pub version: Option<String>,
    /// Change where a consumer delivers first.
    #[arg(long)]
    pub target: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct StopArgs {
    pub connector_id: String,
    /// Kill the connector instead of asking it to stop.
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, clap::Args)]
pub struct LogsArgs {
    pub connector_id: String,
    /// The number of lines to show.
    #[arg(long, default_value_t = 50)]
    pub lines: usize,
    /// Keep showing lines as the connector writes them.
    #[arg(long)]
    pub follow: bool,
}

#[derive(Debug, clap::Args)]
pub struct CheckArgs {
    /// The instance to check.
    #[arg(required_unless_present = "config", conflicts_with = "config")]
    pub connector_id: Option<String>,
    /// A connector config to check instead, with the AJAR_TLS_* environment.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// The connector ID of a consumer config given with --config.
    #[arg(long, requires = "config")]
    pub consumer: Option<String>,
}

#[derive(Debug, clap::Args)]
pub struct ConfigureArgs {
    pub connector_id: String,
    /// The new transport, such as kind=mqtt,host=broker:8883,topic=tracks/#,tls=true. Without
    /// it, configure asks, offering the current settings.
    #[arg(long)]
    pub transport: Option<String>,
    /// Skip the confirmation.
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, clap::Args)]
pub struct RemoveArgs {
    pub connector_id: String,
    /// Skip the confirmation.
    #[arg(long)]
    pub yes: bool,
}

/// Runs an installed connector in the foreground with `config`, as this process.
pub fn run(ctx: &Context, args: RunArgs) -> anyhow::Result<()> {
    let root = ctx.root()?;
    let (connector_type, version) = super::install::parse_spec(&args.connector)?;
    let installed = Overview::on_machine(root, Platform::current())?
        .on_machine_connectors()
        .iter()
        .filter(|c| c.connector_type == connector_type)
        .filter_map(|c| match &c.location {
            Location::Installed(dir) => Some((c.version.clone(), dir.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    let (_, dir) = match version {
        Some(text) => {
            let version = ConnectorVersion::try_from(text)?;
            installed
                .into_iter()
                .find(|(v, _)| *v == version)
                .with_context(|| format!("{connector_type} {version} is not installed"))?
        }
        None => installed.into_iter().max_by(|a, b| a.0.cmp(&b.0)).with_context(|| {
            format!("{connector_type} is not installed: run `ajar-connectors install {connector_type}`")
        })?,
    };
    let binary = crate::connectors::installed_binary(&dir)?;
    // exec only returns when the binary could not be started.
    let error = Command::new(&binary).arg(&args.config).exec();
    Err(error).with_context(|| format!("running {}", binary.display()))
}

pub fn start(ctx: &Context, prompt: &mut Prompt, args: StartArgs) -> anyhow::Result<()> {
    let root = ctx.root()?;
    let mut instance = Instance::load(root, &ConnectorId::try_from(args.connector_id)?)?;
    let connector_id = instance.connector_id().clone();
    if let ProcessState::Running(pid) = instance.state()? {
        anyhow::bail!("{connector_id} is already running as pid {pid}");
    }
    if args.target.is_some() && matches!(instance.record.invite, Invite::Producer(_)) {
        anyhow::bail!("{connector_id} is a producer, which has no target");
    }
    if let Some(text) = args.version {
        let version = ConnectorVersion::try_from(text)?;
        instance.set_version(root, version.clone())?;
        prompt.say(&format!("{connector_id} now runs {version}."))?;
    }
    if let Some(target) = args.target {
        instance.set_target(target.clone())?;
        prompt.say(&format!("{connector_id} now delivers to {target}."))?;
    }
    let pid = instance.start(root)?;
    prompt.say(&format!("{connector_id} is running as pid {pid}."))?;
    Ok(())
}

pub fn stop(ctx: &Context, prompt: &mut Prompt, args: StopArgs) -> anyhow::Result<()> {
    let root = ctx.root()?;
    let instance = Instance::load(root, &ConnectorId::try_from(args.connector_id)?)?;
    let connector_id = instance.connector_id();
    let state = instance.state()?;
    if state == ProcessState::Stopped {
        prompt.say(&format!(
            "{connector_id} is not running, so nothing changes."
        ))?;
        return Ok(());
    }
    instance.stop(args.force)?;
    match state {
        ProcessState::Died(pid) => prompt.say(&format!(
            "{connector_id} was not running any more (was pid {pid}): `ajar-connectors logs \
             {connector_id}` shows why"
        ))?,
        _ => prompt.say(&format!("{connector_id} is stopped."))?,
    }
    Ok(())
}

pub fn status(ctx: &Context, prompt: &mut Prompt) -> anyhow::Result<()> {
    let root = ctx.root()?;
    let instances = Instance::load_all(root)?;
    if instances.is_empty() {
        prompt.say("No instances yet: `ajar-connectors join <invite>` creates one.")?;
        return Ok(());
    }
    for instance in &instances {
        let state = match instance.state()? {
            ProcessState::Running(pid) => format!("running as pid {pid}"),
            ProcessState::Stopped => "stopped".to_owned(),
            ProcessState::Died(pid) => format!(
                "not running (was pid {pid}; it exited, or the machine restarted): see \
                 ajar-connectors logs {}",
                instance.connector_id()
            ),
        };
        let target = match &instance.record.target {
            Some(target) => format!(", delivers to {target}"),
            None => String::new(),
        };
        prompt.say(&format!(
            "{}: {} {}{target}, {state}",
            instance.connector_id(),
            instance.record.invite.connector_type(),
            instance.record.version
        ))?;
    }
    Ok(())
}

pub fn logs(ctx: &Context, args: LogsArgs) -> anyhow::Result<()> {
    const TAIL_BYTES: u64 = 256 * 1024;
    let root = ctx.root()?;
    let instance = Instance::load(root, &ConnectorId::try_from(args.connector_id)?)?;
    let path = instance.log_path();
    let mut file = match File::open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            anyhow::bail!(
                "{} has no log yet: it has never been started",
                instance.connector_id()
            )
        }
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let end = file.metadata()?.len();
    file.seek(SeekFrom::Start(end.saturating_sub(TAIL_BYTES)))?;
    // Read as bytes: the tail can start inside a multi-byte character.
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .with_context(|| format!("reading {}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    // Straight to stdout, so the lines show exactly as the connector wrote them.
    let mut stdout = std::io::stdout().lock();
    for line in &lines[lines.len().saturating_sub(args.lines)..] {
        writeln!(stdout, "{line}")?;
    }

    if !args.follow {
        return Ok(());
    }
    let mut partial = Vec::new();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        file.read_to_end(&mut partial)
            .with_context(|| format!("reading {}", path.display()))?;
        if let Some(end) = partial.iter().rposition(|byte| *byte == b'\n') {
            stdout.write_all(&partial[..=end])?;
            stdout.flush()?;
            partial.drain(..=end);
        }
    }
}

pub fn check(ctx: &Context, prompt: &mut Prompt, args: CheckArgs) -> anyhow::Result<()> {
    let findings = if let Some(connector_id) = args.connector_id {
        let root = ctx.root()?;
        Instance::load(root, &ConnectorId::try_from(connector_id)?)?.preflight()?
    } else if let Some(config) = args.config {
        let role = match args.consumer {
            Some(connector_id) => ajar_doctor::Role::Consumer { connector_id },
            None => ajar_doctor::Role::Producer,
        };
        let options = ajar_doctor::Options {
            role,
            config_path: config.to_string_lossy().into_owned(),
            tls_files: None,
            timeout: Duration::from_secs(5),
            connector_runs: false,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("starting the check")?;
        runtime.block_on(ajar_doctor::run(&options))
    } else {
        anyhow::bail!("name an instance, or a config with --config");
    };
    let (report, _) = ajar_doctor::report::render(&findings);
    prompt.say(report.trim_end())?;
    let failed: Vec<&str> = findings
        .iter()
        .filter(|f| f.status == Status::Fail)
        .map(|f| f.step)
        .collect();
    if !failed.is_empty() {
        anyhow::bail!("the check failed at {}", failed.join(", "));
    }
    Ok(())
}

pub fn configure(ctx: &Context, prompt: &mut Prompt, args: ConfigureArgs) -> anyhow::Result<()> {
    let root = ctx.root()?;
    let mut instance = Instance::load(root, &ConnectorId::try_from(args.connector_id)?)?;
    let connector_id = instance.connector_id().clone();
    instance.check_transport_changeable()?;
    let current = instance
        .record
        .transport
        .clone()
        .context("the producer has no transport")?;
    let transport = match &args.transport {
        Some(spec) => ajar_tooling::transport::parse(spec)?,
        None => join::ask_transport(prompt, &connector_id, Some(&current))?,
    };
    if transport == current {
        prompt.note("That is the current transport: nothing was changed.")?;
        return Ok(());
    }
    let running = matches!(instance.state()?, ProcessState::Running(_));
    let mut plan = Plan::default();
    plan.add_step(format!(
        "change {connector_id} from {} to {}",
        join::describe(&current),
        join::describe(&transport)
    ));
    if running {
        plan.add_step(format!("restart {connector_id}"));
    }

    instance.record.transport = Some(transport);
    for finding in instance.preflight()? {
        if !["config", "transport"].contains(&finding.step) {
            continue;
        }
        match finding.status {
            Status::Ok => {}
            Status::Warn | Status::Skip => prompt.note(&finding.detail)?,
            Status::Fail => {
                anyhow::bail!("{}: {}\nNothing was changed.", finding.step, finding.detail)
            }
        }
    }
    if !prompt.confirm(&plan, args.yes)? {
        prompt.note("Nothing was changed.")?;
        return Ok(());
    }
    instance.save_record()?;
    if running {
        instance.stop(false)?;
        if let Err(e) = instance.start(root) {
            instance.record.transport = Some(current);
            instance.save_record()?;
            instance.start(root)?;
            return Err(e).with_context(|| {
                format!("{connector_id} did not start, and runs with its old transport again")
            });
        }
    }
    prompt.say(&format!("Changed {connector_id}."))?;
    Ok(())
}

pub fn remove(ctx: &Context, prompt: &mut Prompt, args: RemoveArgs) -> anyhow::Result<()> {
    prompt.say(&format!("Removing {}...", args.connector_id))?;
    let root = ctx.root()?;
    let connector_id = ConnectorId::try_from(args.connector_id)?;
    let instance = Instance::load(root, &connector_id)?;
    if let ProcessState::Running(pid) = instance.state()? {
        anyhow::bail!(
            "{connector_id} is running as pid {pid}: `ajar-connectors stop {connector_id}` first"
        );
    }
    let mut plan = Plan::default();
    plan.add_step(format!(
        "remove {} with its keys, settings and log; Core still knows {connector_id} until the \
         operator revokes it",
        root.instance_dir(&connector_id).display()
    ));
    plan.default_to_no();
    if !prompt.confirm(&plan, args.yes)? {
        prompt.note("Nothing was changed.")?;
        return Ok(());
    }
    instance.remove()?;
    prompt.say(&format!("Removed {connector_id}."))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instances::StagedInstance;
    use crate::testutil::{create, machine, producer, write_invite, Machine};
    use ajar_tooling::transport::parse;
    use serde_json::{Map, Value};

    #[test]
    fn producer_given_a_target_keeps_its_version() {
        let machine = machine();
        let invite = write_invite(&machine, &producer());
        let version = ConnectorVersion::try_from("0.6.7".to_owned()).unwrap();
        create(&machine.root, &invite, version.clone(), None, None).unwrap();
        let newer = machine.root.connectors_dir().join("adsb/0.7.0");
        std::fs::create_dir_all(&newer).unwrap();
        std::fs::write(newer.join("ajar-adsb"), b"binary").unwrap();
        let Machine { tmp, root } = machine;
        let ctx = Context::in_root(root, tmp.path().to_path_buf());

        let args = StartArgs {
            connector_id: "radar-1".into(),
            version: Some("0.7.0".into()),
            target: Some("tls://tak:8089".into()),
        };
        let err = start(&ctx, &mut Prompt::terminal(), args).unwrap_err();
        assert!(err.to_string().contains("no target"), "{err}");
        let instance = Instance::load(ctx.root().unwrap(), producer().connector_id()).unwrap();
        assert_eq!(instance.record.version, version);
    }

    fn producer_with_transport(set_by_invite: bool, spec: &str) -> (tempfile::TempDir, Context) {
        let machine = machine();
        let mut invite = producer();
        if let Invite::Producer(p) = &mut invite {
            p.transport = set_by_invite.then(|| parse(spec).unwrap());
        }
        let invite = write_invite(&machine, &invite);
        let mut staged = StagedInstance::stage(&machine.root, &invite).unwrap();
        let version = ConnectorVersion::try_from("0.6.7".to_owned()).unwrap();
        staged
            .prepare(
                &machine.root,
                version,
                None,
                Some(parse(spec).unwrap()),
                None,
            )
            .unwrap();
        staged.commit().unwrap();
        let Machine { tmp, root } = machine;
        let ctx = Context::in_root(root, tmp.path().to_path_buf());
        (tmp, ctx)
    }

    fn configure_to(ctx: &Context, spec: &str) -> anyhow::Result<()> {
        let args = ConfigureArgs {
            connector_id: "radar-1".into(),
            transport: Some(spec.into()),
            yes: true,
        };
        configure(ctx, &mut Prompt::terminal(), args)
    }

    fn transport(ctx: &Context) -> Map<String, Value> {
        Instance::load(ctx.root().unwrap(), producer().connector_id())
            .unwrap()
            .record
            .transport
            .unwrap()
    }

    #[test]
    fn configure_replaces_every_setting_of_the_old_transport() {
        let old = "kind=mqtt,host=127.0.0.1:1,topic=t,tls=true,username=u,password_file=/p";
        let (_tmp, ctx) = producer_with_transport(false, old);
        configure_to(&ctx, "udp:127.0.0.1:0").unwrap();
        assert_eq!(transport(&ctx), parse("udp:127.0.0.1:0").unwrap());
    }

    #[test]
    fn configure_keeps_a_transport_whose_replacement_fails_the_check() {
        let (_tmp, ctx) = producer_with_transport(false, "udp:127.0.0.1:0");
        for (spec, step) in [
            ("kind=mqtt,host=127.0.0.1:1,topic=t", "transport: "),
            ("kind=mqtt,host=127.0.0.1:1,topik=t", "config: "),
        ] {
            let err = configure_to(&ctx, spec).unwrap_err();
            assert!(err.to_string().starts_with(step), "{err}");
            assert_eq!(transport(&ctx), parse("udp:127.0.0.1:0").unwrap());
        }
    }

    #[test]
    fn configure_cannot_change_a_transport_the_invite_sets() {
        let (_tmp, ctx) = producer_with_transport(true, "udp:127.0.0.1:0");
        let err = configure_to(&ctx, "udp:127.0.0.1:1").unwrap_err();
        assert!(err.to_string().contains("the invite sets"), "{err}");
    }

    /// Starts a fake connector that exits when its config names port 2, configures it to `spec`
    /// and returns the outcome with its pid before and after.
    #[cfg(target_os = "linux")]
    fn configure_running(ctx: &Context, spec: &str) -> (anyhow::Result<()>, u32, u32) {
        let root = ctx.root().unwrap();
        let body = "grep -q 127.0.0.1:2 \"$1\" && exit 3\nwhile :; do sleep 0.1; done";
        crate::testutil::install_script(root, body);
        let instance = Instance::load(root, producer().connector_id()).unwrap();
        let before = instance.start(root).unwrap();
        let outcome = configure_to(ctx, spec);
        let ProcessState::Running(after) = instance.state().unwrap() else {
            panic!("the connector does not run");
        };
        instance.stop(false).unwrap();
        (outcome, before, after)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn configure_restarts_a_running_connector() {
        let (_tmp, ctx) = producer_with_transport(false, "udp:127.0.0.1:0");
        let (outcome, before, after) = configure_running(&ctx, "udp:127.0.0.1:1");
        outcome.unwrap();
        assert_ne!(before, after);
        assert_eq!(transport(&ctx), parse("udp:127.0.0.1:1").unwrap());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn configure_goes_back_when_the_connector_does_not_start() {
        let (_tmp, ctx) = producer_with_transport(false, "udp:127.0.0.1:0");
        let (outcome, before, after) = configure_running(&ctx, "udp:127.0.0.1:2");
        let err = outcome.unwrap_err();
        assert!(err.to_string().contains("old transport again"), "{err}");
        assert_ne!(before, after);
        assert_eq!(transport(&ctx), parse("udp:127.0.0.1:0").unwrap());
    }
}
