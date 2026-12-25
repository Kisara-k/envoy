//! AC35: the saved queue with a scripted worker. The record of changes and the service are the real
//! ones, in a temporary folder, so that "lists its changes" and undo are checked end to end. No
//! source is collected, no model is asked and no account signs in.

use std::collections::VecDeque;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_kit::AgentName;
use envoy_assist::{
    Ask, Assist, AssistConfig, Failure, Job, NewRequest, Outcome, QuestionKind, Request, RequestView, State, Worker,
};
use envoy_digest::history::{ChangeQuery, History, RequestState};
use envoy_digest::{Config, DigestService, Endpoints, NoHost, Origin};
use envoy_mail::{MailService, MemoryStore};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

type Run = Box<dyn FnOnce(Job) -> Pin<Box<dyn Future<Output = Outcome> + Send>> + Send>;

#[derive(Default)]
struct Scripted {
    runs: Mutex<VecDeque<Run>>,
    /// What each run found on its request when it started.
    seen: Mutex<Vec<Request>>,
}

#[async_trait::async_trait]
impl Worker for Scripted {
    async fn run(&self, job: Job) -> Outcome {
        self.seen.lock().unwrap().push(job.request().unwrap());
        let run = self.runs.lock().unwrap().pop_front().expect("a run nobody scripted");
        run(job).await
    }
}

fn script<F, Fut>(run: F) -> Run
where
    F: FnOnce(Job) -> Fut + Send + 'static,
    Fut: Future<Output = Outcome> + Send + 'static,
{
    Box::new(move |job| Box::pin(run(job)))
}

fn done(summary: &str) -> Outcome {
    Outcome::Done { summary: summary.into(), answer: None }
}

fn says(summary: &'static str) -> Run {
    script(move |_| async move { done(summary) })
}

fn asks(kind: QuestionKind, text: &'static str, data: Value) -> Run {
    script(move |_| async move { Outcome::Ask(Ask { kind, text: text.into(), options: vec![], data }) })
}

struct World {
    assist: Assist,
    runner: Option<JoinHandle<()>>,
    worker: Arc<Scripted>,
    history: Arc<History>,
    service: Arc<DigestService>,
    changed: Arc<Mutex<Vec<i64>>>,
    dir: tempfile::TempDir,
}

fn service(dir: &Path, history: Arc<History>) -> Arc<DigestService> {
    let secrets = Arc::new(MemoryStore::default());
    let mail = MailService::open(envoy_mail::Config {
        data_dir: dir.to_path_buf(),
        endpoints: envoy_mail::Endpoints::default(),
        secrets: secrets.clone(),
    })
    .unwrap();
    Arc::new(
        DigestService::open(Config {
            data_dir: dir.to_path_buf(),
            endpoints: Endpoints::default(),
            secrets,
            mail: Arc::new(mail),
            whatsapp: Arc::new(envoy_whatsapp::Store::open(dir).unwrap()),
            host: Arc::new(NoHost),
            log: history,
        })
        .unwrap(),
    )
}

fn open(dir: &Path, history: Arc<History>, worker: Arc<Scripted>, changed: Arc<Mutex<Vec<i64>>>) -> Assist {
    Assist::open(AssistConfig {
        data_dir: dir.to_path_buf(),
        worker,
        history,
        changed: Arc::new(move |id| changed.lock().unwrap().push(id)),
    })
    .unwrap()
}

fn start(assist: &Assist) -> JoinHandle<()> {
    let assist = assist.clone();
    tokio::spawn(async move { assist.run().await })
}

impl World {
    fn new(runs: Vec<Run>) -> World {
        let dir = tempfile::tempdir().unwrap();
        let history = Arc::new(History::open(&dir.path().join("history.db")).unwrap());
        let worker = Arc::new(Scripted { runs: Mutex::new(runs.into()), ..Scripted::default() });
        let changed = Arc::default();
        let assist = open(dir.path(), history.clone(), worker.clone(), Arc::clone(&changed));
        let service = service(dir.path(), history.clone());
        let runner = Some(start(&assist));
        World { assist, runner, worker, history, service, changed, dir }
    }

    /// Ends the runner as closing Envoy would, and opens the queue again with another script.
    async fn restart(&mut self, runs: Vec<Run>) {
        self.close().await;
        self.worker = Arc::new(Scripted { runs: Mutex::new(runs.into()), ..Scripted::default() });
        self.assist = open(self.dir.path(), self.history.clone(), self.worker.clone(), self.changed.clone());
    }

    async fn close(&mut self) {
        if let Some(runner) = self.runner.take() {
            runner.abort();
            let _ = runner.await;
        }
    }

    fn run(&mut self) {
        self.runner = Some(start(&self.assist));
    }

    fn submit(&self, text: &str) -> i64 {
        self.assist.submit(NewRequest { text: text.into(), ..NewRequest::default() }).unwrap().id
    }

    async fn until(&self, id: i64, done: impl Fn(&RequestView) -> bool) -> RequestView {
        for _ in 0..2000 {
            let view = self.assist.get(id).unwrap();
            if done(&view) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("still {:?}", self.assist.get(id).unwrap());
    }

    async fn settled(&self, id: i64) -> RequestView {
        self.until(id, |r| !matches!(r.state, State::Waiting | State::Working)).await
    }

    fn seen(&self, run: usize) -> Request {
        self.worker.seen.lock().unwrap()[run].clone()
    }
}

/// One tool call that changes a setting, made the way the Assistant's tools make it.
fn set_brief_time(job: &Job, service: &DigestService, time: &str) -> String {
    let args = json!({ "briefTime": time });
    if let Some(result) = job.replay("set_setting", &args) {
        return result;
    }
    let step = job.begin_step("set_setting", &args).unwrap();
    service.set_settings(args.as_object().unwrap(), job.change_ctx()).unwrap();
    job.end_step(step, "saved", false).unwrap();
    "saved".into()
}

#[tokio::test]
async fn requests_run_in_order_and_one_at_a_time() {
    let release = Arc::new(Notify::new());
    let held = release.clone();
    let w = World::new(vec![
        script(move |_| async move {
            held.notified().await;
            done("First done.")
        }),
        says("Second done."),
    ]);
    let first = w.submit("first");
    let second = w.submit("second");
    w.until(first, |r| r.state == State::Working).await;
    assert_eq!(w.assist.get(second).unwrap().state, State::Waiting);
    assert_eq!(w.assist.progress(second, None).await.unwrap().summary, "Waiting in line.");
    release.notify_one();
    assert_eq!(w.settled(second).await.summary.as_deref(), Some("Second done."));
    assert_eq!(w.assist.get(first).unwrap().state, State::Done);
    assert_eq!((w.seen(0).text, w.seen(1).text), ("first".into(), "second".into()));
    let ids: Vec<i64> = w.assist.list(10).unwrap().iter().map(|r| r.id).collect();
    assert_eq!(ids, [second, first]);
    assert!(w.changed.lock().unwrap().contains(&first));
}

#[tokio::test]
async fn requests_waiting_for_the_owner_do_not_block_and_survive_reopening() {
    let mut w = World::new(vec![
        asks(QuestionKind::Fact, "Which feed?", Value::Null),
        asks(QuestionKind::Approval, "Remove 4 sources: a, b, c, d?", json!({ "remove": [1, 2, 3, 4] })),
        says("Third done."),
    ]);
    let first = w.submit("first");
    let second = w.submit("second");
    let third = w.submit("third");
    assert_eq!(w.settled(third).await.state, State::Done);
    assert_eq!(w.assist.get(first).unwrap().state, State::NeedsAnswer);
    assert_eq!(w.assist.get(second).unwrap().state, State::NeedsApproval);

    w.restart(vec![says("Removed four."), says("Added it.")]).await;
    let question = w.assist.get(first).unwrap().question.unwrap();
    assert_eq!((question.id.as_str(), question.text.as_str()), ("q1", "Which feed?"));
    let approval = w.assist.get(second).unwrap().question.unwrap();
    assert_eq!(approval.kind, QuestionKind::Approval);

    // A connected agent sees that an approval is pending but cannot see or give it.
    let progress = w.assist.progress(second, None).await.unwrap();
    assert_eq!((progress.state, progress.question), (State::NeedsApproval, None));
    let refused = w.assist.answer(second, &approval.id, "yes", Origin::Agent(AgentName::new("Helper"))).unwrap_err();
    assert_eq!(refused.kind(), "not_allowed");
    let bad = w.assist.answer(second, &approval.id, "maybe", Origin::Owner).unwrap_err();
    assert_eq!(bad.kind(), "invalid");
    assert_eq!(w.assist.progress(first, None).await.unwrap().question.unwrap().text, "Which feed?");

    w.run();
    w.assist.answer(second, &approval.id, "Yes", Origin::Owner).unwrap();
    assert_eq!(w.settled(second).await.state, State::Done);
    let answered = &w.seen(0).questions[0];
    assert_eq!((answered.answer.as_deref(), answered.answered_by), (Some("yes"), Some(Origin::Owner)));
    assert_eq!(answered.data, json!({ "remove": [1, 2, 3, 4] }));
    assert_eq!(w.assist.answer(second, &approval.id, "yes", Origin::Owner).unwrap_err().kind(), "invalid");

    w.assist.answer(first, &question.id, "Hacker News", Origin::Agent(AgentName::new("Helper"))).unwrap();
    assert_eq!(w.settled(first).await.state, State::Done);
    assert_eq!(w.seen(1).questions[0].answered_by, Some(Origin::Agent(AgentName::new("Helper"))));
}

#[tokio::test]
async fn requests_working_at_close_are_stopped_list_their_changes_and_continue() {
    let mut w = World::new(vec![]);
    let service = w.service.clone();
    let step_done = Arc::new(Notify::new());
    let told = step_done.clone();
    w.worker.runs.lock().unwrap().push_back(script(move |job| async move {
        set_brief_time(&job, &service, "06:00");
        job.note("Moved the brief to 06:00.").unwrap();
        job.begin_step("collect", &json!({})).unwrap();
        told.notify_one();
        std::future::pending().await
    }));
    let id = w.submit("Move the brief to 7 and collect");
    let other = w.submit("second");
    step_done.notified().await;

    let service = w.service.clone();
    w.restart(vec![
        says("Second done."),
        script(move |job| async move {
            // The model asks for the finished call again, then does something new.
            assert_eq!(set_brief_time(&job, &service, "06:00"), "saved");
            set_brief_time(&job, &service, "06:30");
            done("Moved the brief.")
        }),
    ])
    .await;
    let stopped = w.assist.get(id).unwrap();
    assert_eq!(stopped.state, State::Stopped);
    assert_eq!(stopped.error.as_ref().unwrap().kind, "closed");
    assert_eq!((stopped.changes, stopped.steps_done), (1, 1));
    assert_eq!(stopped.progress, ["Moved the brief to 06:00."]);
    let journal = stopped.journal.unwrap();
    let listed =
        w.history.changes(&w.service, &ChangeQuery { request: Some(journal), ..ChangeQuery::default() }).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].origin, Origin::Assistant);
    assert!(matches!(w.history.requests(1).unwrap()[0].state, RequestState::Stopped(_)));

    // Stopped requests stay stopped until resumed; the one behind it runs.
    w.run();
    assert_eq!(w.settled(other).await.state, State::Done);
    assert_eq!(w.assist.get(id).unwrap().state, State::Stopped);

    w.assist.resume(id).unwrap();
    let finished = w.settled(id).await;
    assert_eq!(finished.state, State::Done, "{finished:?}");
    assert_eq!(finished.error, None);
    assert_eq!((finished.journal, finished.changes), (Some(journal), 2));
    let resumed = w.seen(1);
    assert_eq!(resumed.steps.len(), 2);
    assert_eq!(resumed.steps[0].result.as_deref(), Some("saved"));
    assert_eq!((resumed.steps[1].name.as_str(), resumed.steps[1].result.as_ref()), ("collect", None));
    assert_eq!(w.assist.resume(id).unwrap_err().kind(), "invalid");

    w.history.undo_request(&w.service, Origin::Owner, journal).unwrap();
    assert_eq!(w.assist.get(id).unwrap().undone, 2);
    assert_eq!(w.service.settings().unwrap().brief_time, "07:30");
}

#[tokio::test]
async fn requests_can_be_stopped_by_the_owner() {
    let mut w = World::new(vec![asks(QuestionKind::Choice, "Which?", Value::Null)]);
    let service = w.service.clone();
    w.worker.runs.lock().unwrap().push_back(script(move |job| async move {
        set_brief_time(&job, &service, "06:00");
        job.cancel().cancelled().await;
        Outcome::Failed(Failure::new("model", "Cut off."))
    }));
    let asking = w.submit("first");
    let working = w.submit("second");
    let queued = w.submit("third");
    w.until(working, |r| r.steps_done == 1).await;

    let stopped = w.assist.cancel(queued).unwrap();
    assert_eq!((stopped.state, stopped.journal), (State::Stopped, None));
    assert_eq!(w.assist.cancel(asking).unwrap().question, None);
    w.assist.cancel(working).unwrap();
    let stopped = w.settled(working).await;
    assert_eq!((stopped.state, stopped.changes), (State::Stopped, 1));
    assert_eq!(stopped.error.unwrap().kind, "cancelled");
    assert_eq!(w.assist.cancel(working).unwrap().state, State::Stopped);
    assert_eq!(w.assist.cancel(99).unwrap_err().kind(), "not_found");

    // Continuing a request stopped at its question brings the question back.
    let again = w.assist.resume(asking).unwrap();
    assert_eq!((again.state, again.question.unwrap().text), (State::NeedsAnswer, "Which?".into()));
    w.close().await;
}

#[tokio::test]
async fn requests_that_fail_keep_the_reason_and_take_follow_ups() {
    let release = Arc::new(Notify::new());
    let held = release.clone();
    let w = World::new(vec![
        script(|_| async { Outcome::Failed(Failure::new("step_limit", "It stopped after too many steps.")) }),
        script(move |_| async move {
            held.notified().await;
            done("Listed them.")
        }),
        says("Dropped the third."),
    ]);
    let id = w.submit("list the feeds");
    let failed = w.settled(id).await;
    assert_eq!((failed.state, failed.error.unwrap().kind), (State::Stopped, "step_limit".into()));
    let progress = w.assist.progress(id, None).await.unwrap();
    assert_eq!(progress.summary, "It stopped after too many steps.");

    // A follow-up reopens it; one said while it is working gets a run of its own.
    w.assist.follow_up(id, "try again", None, Origin::Owner).unwrap();
    w.until(id, |r| r.state == State::Working).await;
    w.assist.follow_up(id, "drop the third one", Some("drop it"), Origin::Agent(AgentName::new("Helper"))).unwrap();
    release.notify_one();
    let finished = w.until(id, |r| r.state == State::Done).await;
    assert_eq!(finished.summary.as_deref(), Some("Dropped the third."));
    let last = w.seen(2);
    assert_eq!(last.follow_ups.len(), 2);
    assert_eq!(
        (last.follow_ups[0].user_words.as_str(), last.follow_ups[1].user_words.as_str()),
        ("try again", "drop it")
    );
}

#[tokio::test]
async fn a_follow_up_repeats_an_earlier_call() {
    let mut w = World::new(vec![]);
    let service = w.service.clone();
    let again = service.clone();
    let set = |service: Arc<DigestService>| {
        script(move |job| async move {
            set_brief_time(&job, &service, "06:00");
            done("Moved the brief.")
        })
    };
    w.worker.runs.lock().unwrap().extend([set(service.clone()), set(again)]);
    let id = w.submit("Move the brief to 6");
    w.settled(id).await;
    let journal = w.assist.get(id).unwrap().journal.unwrap();
    w.history.undo_request(&service, Origin::Owner, journal).unwrap();

    w.assist.follow_up(id, "move it again", None, Origin::Owner).unwrap();
    w.until(id, |r| r.state == State::Done && r.changes == 2).await;
    assert_eq!(service.settings().unwrap().brief_time, "06:00");
    w.close().await;
}

#[tokio::test]
async fn requests_report_progress_and_wait_for_a_change() {
    let release = Arc::new(Notify::new());
    let held = release.clone();
    let w = World::new(vec![script(move |_| async move {
        held.notified().await;
        Outcome::Done { summary: "Answered.".into(), answer: Some("Two contests.".into()) }
    })]);
    let new = NewRequest {
        text: "any contests?".into(),
        origin: Origin::Agent(AgentName::new("Helper")),
        ..NewRequest::default()
    };
    let id = w.assist.submit(new).unwrap().id;
    w.until(id, |r| r.state == State::Working).await;
    let early = w.assist.progress(id, Some(Duration::from_millis(20))).await.unwrap();
    assert_eq!((early.state, early.result), (State::Working, None));

    let assist = w.assist.clone();
    let waiting = tokio::spawn(async move { assist.progress(id, Some(Duration::from_secs(20))).await });
    tokio::time::sleep(Duration::from_millis(20)).await;
    release.notify_one();
    let progress = tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap().unwrap().unwrap();
    assert_eq!((progress.request_id, progress.state), (id.to_string(), State::Done));
    assert_eq!(progress.result.as_deref(), Some("Two contests."));
    // Words a connected agent's program did not pass are not taken for the owner's.
    assert_eq!(w.seen(0).user_words, "");
    assert_eq!(w.assist.submit(NewRequest::default()).unwrap_err().kind(), "invalid");
}

#[tokio::test]
async fn requests_asked_for_directly_wait_for_the_owners_yes() {
    let w = World::new(vec![says("Removed it.")]);
    let ask = Ask { kind: QuestionKind::Approval, text: "Remove a?".into(), options: vec![], data: json!(1) };
    let new = NewRequest {
        text: "Remove a".into(),
        origin: Origin::Agent(AgentName::new("Helper")),
        ask: Some(ask),
        ..NewRequest::default()
    };
    let waiting = w.assist.submit(new).unwrap();
    assert_eq!(waiting.state, State::NeedsApproval);
    w.assist.answer(waiting.id, "q1", "no", Origin::Owner).unwrap();
    w.settled(waiting.id).await;
    assert_eq!(w.seen(0).questions[0].answer.as_deref(), Some("no"));
}
