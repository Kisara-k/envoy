//! Envoy from the command line: the same `DigestService` the window uses, for scripts and for
//! checking a setup without opening the window. It works on the owner's real data unless `--dev`
//! or `ENVOY_HOME` says otherwise.

use std::process::ExitCode;
use std::sync::Arc;

use envoy_digest::{ChangeCtx, Changed, DigestService, Host, KeyName, RunStatus, RunWhat, SettingsPatch};
use envoy_mail::{KeyringStore, MailService, paths};

const HELP: &str = "Envoy, from the command line.

Usage: envoy-cli [--dev] <command>

  status            Keys, sources and the last run
  run               Collect from due sources and judge what is new
  brief             Collect, judge and write today's brief (replaces today's if there is one)
  show              Print the latest brief as Markdown
  sources           List sources and how their last collection went
  starters          Add the starter sources that are not there yet
  profile <file>    Set the interest profile from a text file
  key <name> <VAR>  Store a key (anthropic, model, x, reddit) read from the environment variable VAR

  --dev             Use the development data and credentials instead of the real ones
  ENVOY_HOME        Environment variable: use this folder for data

The key for reddit is written as client-id:client-secret.";

/// The command line's side of a change: the mail service follows read-only mode. Starting with
/// Windows is applied by the window when it notices the change.
struct MailHost(Arc<MailService>);

impl Host for MailHost {
    fn set_read_only(&self, on: bool) {
        self.0.set_read_only(on);
    }

    fn set_autostart(&self, _on: bool) {}

    fn changed(&self, _changed: &[Changed]) {}
}

fn progress(status: &RunStatus) {
    if status.running {
        eprintln!("  {}", status.detail);
    }
}

async fn command(service: &DigestService, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["status"] => {
            let overview = service.overview()?;
            let yes = |b: bool| if b { "set" } else { "not set" };
            println!("Model ({:?}): {}", overview.engine, yes(overview.model_ready));
            println!("X key: {}   Reddit key: {}", yes(overview.keys.x), yes(overview.keys.reddit));
            println!("Profile: {}", if overview.profile_set { "written" } else { "not written" });
            println!("Sources switched on: {}", overview.sources_enabled);
            println!("Stories waiting to be judged: {}", overview.waiting);
            match overview.brief {
                Some(brief) => println!("Latest brief: {} ({})", brief.day, brief.headline),
                None => println!("Latest brief: none yet"),
            }
            if let Some(last) = overview.status.last {
                println!(
                    "Last run: {} new, {} judged, {} source errors",
                    last.new_items,
                    last.judged,
                    last.errors.len()
                );
                if let Some(note) = last.note {
                    println!("  {note}");
                }
            }
        }
        [what @ ("run" | "brief")] => {
            let what = if *what == "brief" { RunWhat::Brief } else { RunWhat::Collect };
            let report = service.run(what, &progress).await?;
            println!(
                "{} sources read, {} new stories, {} judged",
                report.sources_read, report.new_items, report.judged
            );
            for error in &report.errors {
                println!("  {}: {}", error.source, error.message);
            }
            if let Some(note) = &report.note {
                println!("  {note}");
            }
            let cost = if report.usage.cost_unknown {
                "unknown".to_string()
            } else {
                format!("about ${:.3}", report.usage.cost_usd)
            };
            println!("Cost of this run: {cost}");
            if report.brief_made {
                println!("Today's brief is written. `envoy-cli show` prints it.");
            }
        }
        ["show"] => match service.list_briefs()?.first() {
            Some(brief) => println!("{}", service.brief_markdown(brief.id)?),
            None => println!("No brief yet. `envoy-cli brief` writes one."),
        },
        ["sources"] => {
            for source in service.list_sources()? {
                let state = match (&source.enabled, &source.last_error) {
                    (false, _) => "off".to_string(),
                    (true, Some(error)) => format!("failed: {error}"),
                    (true, None) if source.last_ok_ms.is_some() => "ok".to_string(),
                    (true, None) => "not read yet".to_string(),
                };
                println!("{:<32} {:<12} {:>5} stories  {state}", source.name, source.kind.as_str(), source.item_count);
            }
        }
        ["starters"] => {
            let starters = service.starter_sources()?;
            let ctx = service.group(&ChangeCtx::owner("Add the starter sources"))?;
            for source in &starters {
                service.save_source(source, &ctx)?;
                println!("Added {}", source.name);
            }
            if starters.is_empty() {
                println!("All starter sources are already there.");
            }
        }
        ["profile", file] => {
            let profile = std::fs::read_to_string(file)?;
            let patch = SettingsPatch::from_iter([("profile".to_string(), profile.into())]);
            let saved = service.set_settings(&patch, &ChangeCtx::owner("Set the profile"))?;
            println!("Profile set ({} characters).", saved.profile.chars().count());
        }
        ["key", name, var] => {
            let key = match *name {
                "anthropic" => KeyName::Anthropic,
                "model" => KeyName::Model,
                "x" => KeyName::X,
                "reddit" => KeyName::Reddit,
                _ => return Err("The key is one of: anthropic, model, x, reddit".into()),
            };
            let value = std::env::var(var).map_err(|_| format!("The environment variable {var} is not set"))?;
            service.set_key(key, &value)?;
            println!("Stored the {name} key in the Windows credential store.");
        }
        _ => println!("{HELP}"),
    }
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let dev = args.iter().any(|a| a == "--dev");
    args.retain(|a| a != "--dev");
    if args.is_empty() || args[0] == "help" || args[0] == "--help" {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let (app_name, secret_service) = envoy_digest::names(dev);
    let data_dir = paths::data_dir(app_name);
    let secrets = Arc::new(KeyringStore::new(secret_service));
    let whatsapp_dir = data_dir.clone();
    let opened = MailService::open(envoy_mail::Config {
        data_dir: data_dir.clone(),
        endpoints: envoy_mail::Endpoints::default(),
        secrets: secrets.clone(),
    })
    .map_err(|e| e.to_string())
    .and_then(|mail| {
        let mail = Arc::new(mail);
        let history = envoy_digest::history::History::open(&data_dir.join("history.db")).map_err(|e| e.to_string())?;
        DigestService::open(envoy_digest::Config {
            data_dir,
            endpoints: envoy_digest::Endpoints::default(),
            secrets,
            mail: mail.clone(),
            host: Arc::new(MailHost(mail)),
            log: Arc::new(history),
            whatsapp: Arc::new(envoy_whatsapp::Store::open(&whatsapp_dir).map_err(|e| e.to_string())?),
        })
        .map_err(|e| e.to_string())
    });
    let service = match opened {
        Ok(service) => service,
        Err(e) => {
            eprintln!("Could not open Envoy's data: {e}");
            return ExitCode::FAILURE;
        }
    };
    match command(&service, &args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
