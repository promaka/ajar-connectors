// SPDX-License-Identifier: Apache-2.0
//! `settings`: what an instance is set to, and changing where a producer gets its feed or where
//! a consumer delivers.

use ajar_doctor::report::Status;
use ajar_tooling::invite::{ConnectorId, Invite};
use ajar_tooling::prompt::{Plan, Prompt};
use anyhow::Context as _;

use crate::commands::join;
use crate::context::{Context, Root};
use crate::instances::{Instance, InstanceRecord, ProcessState};

#[derive(Debug, clap::Args)]
pub struct SettingsArgs {
    pub connector_id: String,
    /// How a producer gets its feed from now on, such as
    /// kind=mqtt,host=broker:8883,topic=tracks/#,tls=true.
    #[arg(long, conflicts_with = "target")]
    pub transport: Option<String>,
    /// Where a consumer delivers from now on, such as tls://takserver:8089.
    #[arg(long)]
    pub target: Option<String>,
    /// Skip the confirmation.
    #[arg(long)]
    pub yes: bool,
}

pub fn run(ctx: &Context, prompt: &mut Prompt, args: SettingsArgs) -> anyhow::Result<()> {
    let root = ctx.root()?;
    let mut instance = Instance::load(root, &ConnectorId::try_from(args.connector_id)?)?;
    let connector_id = instance.connector_id().clone();
    let current = instance.record.clone();
    let (setting, invite_sets_it) = match &current.invite {
        Invite::Producer(p) => ("transport", p.transport.is_some()),
        Invite::Consumer(_) => ("target", false),
    };

    if args.transport.is_none() && args.target.is_none() {
        prompt.say(&format!(
            "{connector_id}: {} {}",
            current.invite.connector_type(),
            current.version
        ))?;
        prompt.say(&format!("  {setting:9}  {}", describe(&current)))?;
        prompt.say(&format!(
            "  options    {}",
            instance.settings_path().display()
        ))?;
        if invite_sets_it {
            prompt.note("The invite sets the transport, so only the operator can change it.")?;
            return Ok(());
        }
        let question = format!("Do you want to change the {setting}?");
        if !prompt.is_interactive() || !prompt.ask_yes_no(&question, "", false)? {
            return Ok(());
        }
    }

    match &current.invite {
        Invite::Producer(_) => {
            if args.target.is_some() {
                anyhow::bail!("{connector_id} is a producer, which has no target");
            }
            if invite_sets_it {
                anyhow::bail!(
                    "the invite sets {connector_id}'s transport: ask the operator for an invite \
                     without one"
                );
            }
            instance.record.transport = Some(match &args.transport {
                Some(spec) => ajar_tooling::transport::parse(spec)?,
                None => join::ask_transport(prompt, &connector_id, current.transport.as_ref())?,
            });
        }
        Invite::Consumer(_) => {
            if args.transport.is_some() {
                anyhow::bail!("{connector_id} is a consumer, which has no transport");
            }
            instance.record.target = Some(match args.target {
                Some(target) => target,
                None => join::ask_target(prompt, &connector_id, current.target.as_deref())?,
            });
        }
    }
    apply(prompt, root, instance, current, setting, args.yes)
}

/// Checks the new `setting` in `instance`, then saves it and restarts a running connector, which
/// goes back to `current` if it does not start.
fn apply(
    prompt: &mut Prompt,
    root: &Root,
    mut instance: Instance,
    current: InstanceRecord,
    setting: &str,
    yes: bool,
) -> anyhow::Result<()> {
    let connector_id = instance.connector_id().clone();
    if instance.record == current {
        prompt.note(&format!(
            "That is the current {setting}: nothing was changed."
        ))?;
        return Ok(());
    }

    let running = matches!(instance.state()?, ProcessState::Running(_));
    let mut plan = Plan::default();
    plan.add_step(format!(
        "change {connector_id} from {} to {}",
        describe(&current),
        describe(&instance.record)
    ));
    if running {
        plan.add_step(format!("restart {connector_id}"));
    }
    for finding in instance.preflight()? {
        if !["config", setting].contains(&finding.step) {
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
    if !prompt.confirm(&plan, yes)? {
        prompt.note("Nothing was changed.")?;
        return Ok(());
    }
    instance.save_record()?;
    if running {
        instance.stop(false)?;
        if let Err(e) = instance.start(root) {
            instance.record = current;
            instance.save_record()?;
            instance.start(root).with_context(|| {
                format!("{connector_id} is stopped: it started with neither {setting}")
            })?;
            return Err(e).with_context(|| {
                format!("{connector_id} did not start, and runs with its old {setting} again")
            });
        }
    }
    prompt.say(&format!("Changed {connector_id}."))?;
    Ok(())
}

/// The producer's transport or the consumer's target.
fn describe(record: &InstanceRecord) -> String {
    match (&record.transport, &record.target) {
        (Some(transport), _) => join::describe(transport),
        (None, Some(target)) => target.clone(),
        (None, None) => "not set".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connectors::ConnectorVersion;
    use crate::instances::StagedInstance;
    use crate::testutil::{create, machine, producer, write_invite, Machine};
    use ajar_tooling::invite::ConsumerInvite;
    use ajar_tooling::transport::parse;

    fn producer_with_transport(set_by_invite: bool, spec: &str) -> (tempfile::TempDir, Context) {
        let machine = machine();
        let mut invite = producer();
        if let Invite::Producer(p) = &mut invite {
            p.transport = set_by_invite.then(|| parse(spec).unwrap());
        }
        let invite = write_invite(&machine, &invite);
        let mut staged = StagedInstance::stage(&machine.root, &invite).unwrap();
        staged
            .prepare(
                &machine.root,
                version(),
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

    fn consumer_delivering_to(target: &str) -> (tempfile::TempDir, Context) {
        let machine = machine();
        let invite = Invite::Consumer(ConsumerInvite {
            connector_id: producer().connector_id().clone(),
            connector_type: producer().connector_type().clone(),
            nats_url: "tls://10.0.0.5:4222".into(),
            egress_subject: "ajar.egress.signed.>".into(),
        });
        let invite = write_invite(&machine, &invite);
        create(&machine.root, &invite, version(), Some(target.into()), None).unwrap();
        let Machine { tmp, root } = machine;
        let ctx = Context::in_root(root, tmp.path().to_path_buf());
        (tmp, ctx)
    }

    fn version() -> ConnectorVersion {
        ConnectorVersion::try_from("0.6.7".to_owned()).unwrap()
    }

    fn change(ctx: &Context, transport: Option<&str>, target: Option<&str>) -> anyhow::Result<()> {
        let args = SettingsArgs {
            connector_id: "radar-1".into(),
            transport: transport.map(Into::into),
            target: target.map(Into::into),
            yes: true,
        };
        run(ctx, &mut Prompt::terminal(), args)
    }

    fn record(ctx: &Context) -> InstanceRecord {
        Instance::load(ctx.root().unwrap(), producer().connector_id())
            .unwrap()
            .record
    }

    #[test]
    fn new_transport_replaces_every_setting_of_the_old() {
        let old = "kind=mqtt,host=127.0.0.1:1,topic=t,tls=true,username=u,password_file=/p";
        let (_tmp, ctx) = producer_with_transport(false, old);
        change(&ctx, Some("udp:127.0.0.1:0"), None).unwrap();
        assert_eq!(record(&ctx).transport, parse("udp:127.0.0.1:0").ok());
    }

    #[test]
    fn transport_that_fails_the_check_is_not_saved() {
        let (_tmp, ctx) = producer_with_transport(false, "udp:127.0.0.1:0");
        for (spec, step) in [
            ("kind=mqtt,host=127.0.0.1:1,topic=t", "transport: "),
            ("kind=mqtt,host=127.0.0.1:1,topik=t", "config: "),
        ] {
            let err = change(&ctx, Some(spec), None).unwrap_err();
            assert!(err.to_string().starts_with(step), "{err}");
            assert_eq!(record(&ctx).transport, parse("udp:127.0.0.1:0").ok());
        }
    }

    #[test]
    fn transport_the_invite_sets_cannot_change() {
        let (_tmp, ctx) = producer_with_transport(true, "udp:127.0.0.1:0");
        let err = change(&ctx, Some("udp:127.0.0.1:1"), None).unwrap_err();
        assert!(err.to_string().contains("the invite sets"), "{err}");
    }

    #[test]
    fn consumer_changes_its_target_and_has_no_transport() {
        let (_tmp, ctx) = consumer_delivering_to("udp://127.0.0.1:1");
        change(&ctx, None, Some("udp://127.0.0.1:2")).unwrap();
        assert_eq!(record(&ctx).target.as_deref(), Some("udp://127.0.0.1:2"));
        let err = change(&ctx, Some("udp:127.0.0.1:0"), None).unwrap_err();
        assert!(err.to_string().contains("no transport"), "{err}");
    }

    #[test]
    fn producer_has_no_target() {
        let (_tmp, ctx) = producer_with_transport(false, "udp:127.0.0.1:0");
        let err = change(&ctx, None, Some("udp://127.0.0.1:2")).unwrap_err();
        assert!(err.to_string().contains("no target"), "{err}");
        assert_eq!(record(&ctx).target, None);
    }

    /// Starts a fake connector that exits when its config names port 2, changes its transport
    /// to `spec` and returns the outcome with its pid before and after.
    #[cfg(target_os = "linux")]
    fn change_running(ctx: &Context, spec: &str) -> (anyhow::Result<()>, u32, u32) {
        let root = ctx.root().unwrap();
        let body = "grep -q 127.0.0.1:2 \"$1\" && exit 3\nwhile :; do sleep 0.1; done";
        crate::testutil::install_script(root, body);
        let instance = Instance::load(root, producer().connector_id()).unwrap();
        let before = instance.start(root).unwrap();
        let outcome = change(ctx, Some(spec), None);
        let ProcessState::Running(after) = instance.state().unwrap() else {
            panic!("the connector does not run");
        };
        instance.stop(false).unwrap();
        (outcome, before, after)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn change_restarts_a_running_connector() {
        let (_tmp, ctx) = producer_with_transport(false, "udp:127.0.0.1:0");
        let (outcome, before, after) = change_running(&ctx, "udp:127.0.0.1:1");
        outcome.unwrap();
        assert_ne!(before, after);
        assert_eq!(record(&ctx).transport, parse("udp:127.0.0.1:1").ok());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn change_goes_back_when_the_connector_does_not_start() {
        let (_tmp, ctx) = producer_with_transport(false, "udp:127.0.0.1:0");
        let (outcome, before, after) = change_running(&ctx, "udp:127.0.0.1:2");
        let err = outcome.unwrap_err();
        assert!(err.to_string().contains("old transport again"), "{err}");
        assert_ne!(before, after);
        assert_eq!(record(&ctx).transport, parse("udp:127.0.0.1:0").ok());
    }
}
