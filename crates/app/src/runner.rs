mod api_design;
mod collection_run;
mod import;
mod postman;
mod schema;
mod sockets;

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use eframe::egui::Context;
use requestor_core::prepared::PreparedRequest;
use requestor_core::settings::RequestSettings;
use requestor_core::transport::{Cancellation, ReqwestTransport, TransportError};
use requestor_core::update::{
    download_package, newer_release, GithubReleaseClient, Release, Version, LATEST_RELEASE_URL,
};

use crate::failure::SendFailure;
use crate::state::{Action, StreamUpdate, TabId};
use crate::updater;
use sockets::SocketWorkers;

const WORKER_NAME: &str = "requestor-send";
const UPDATE_WORKER_NAME: &str = "requestor-update-check";
const INSTALL_WORKER_NAME: &str = "requestor-update-install";
const CACHED_TRANSPORTS: usize = 4;

struct SharedTransport {
    settings: RequestSettings,
    transport: Arc<ReqwestTransport>,
}

pub struct Runner {
    finished: Receiver<Action>,
    report: Sender<Action>,
    shared: Vec<SharedTransport>,
    running: HashMap<u64, Cancellation>,
    sockets: SocketWorkers,
}

impl Runner {
    pub fn new() -> Self {
        let (report, finished) = channel();
        Runner {
            finished,
            report,
            shared: Vec::new(),
            running: HashMap::new(),
            sockets: SocketWorkers::default(),
        }
    }

    pub fn send(
        &mut self,
        tab: TabId,
        job: u64,
        request: PreparedRequest,
        settings: &RequestSettings,
        wake: &Context,
    ) {
        let timeout = settings.request_timeout();
        let transport = match self.transport_for(&settings.without_request_timeout()) {
            Ok(transport) => transport,
            Err(error) => return self.report_failure(tab, job, SendFailure::from(error)),
        };
        let report = self.report.clone();
        let wake = wake.clone();
        let cancellation = Cancellation::default();
        self.running.retain(|_, running| !running.is_abandoned());
        self.running.insert(job, cancellation.clone());
        let spawned = thread::Builder::new()
            .name(WORKER_NAME.to_string())
            .spawn(move || {
                let progress_report = report.clone();
                let progress_wake = wake.clone();
                let result = transport
                    .send_within(request, timeout, &cancellation, &mut |progress| {
                        let update = StreamUpdate::from(progress);
                        let action = Action::StreamProgress { tab, job, update };
                        if progress_report.send(action).is_ok() {
                            progress_wake.request_repaint();
                        }
                    })
                    .map_err(SendFailure::from);
                let delivered = report.send(Action::SendFinished { tab, job, result });
                if delivered.is_ok() {
                    wake.request_repaint();
                }
            });
        if let Err(error) = spawned {
            self.report_failure(tab, job, SendFailure::from(error));
        }
    }

    pub fn open_socket(
        &mut self,
        tab: TabId,
        job: u64,
        request: PreparedRequest,
        settings: &RequestSettings,
        wake: &Context,
    ) {
        if let Err(reason) = self.sockets.open(tab, job, request, settings, wake) {
            let result = Err(reason);
            self.report
                .send(Action::SocketEnded { tab, job, result })
                .ok();
        }
    }

    pub fn socket_send(&mut self, job: u64, text: String) {
        self.sockets.send(job, text);
    }

    pub fn check_for_update(&self, settings: &RequestSettings, wake: &Context) {
        let settings = settings.for_update_check();
        let report = self.report.clone();
        let wake = wake.clone();
        thread::Builder::new()
            .name(UPDATE_WORKER_NAME.to_string())
            .spawn(move || {
                let result = ReqwestTransport::new(&settings)
                    .map_err(|error| error.to_string())
                    .and_then(|transport| {
                        let client = GithubReleaseClient::new(transport, LATEST_RELEASE_URL);
                        newer_release(&client, &Version::current())
                            .map_err(|error| error.to_string())
                    });
                if report.send(Action::UpdateChecked(result)).is_ok() {
                    wake.request_repaint();
                }
            })
            .ok();
    }

    pub fn install_update(&self, release: Release, settings: &RequestSettings, wake: &Context) {
        let settings = settings.for_update_download();
        let report = self.report.clone();
        let wake = wake.clone();
        thread::Builder::new()
            .name(INSTALL_WORKER_NAME.to_string())
            .spawn(move || {
                let result = download_and_install(&release, &settings);
                if report.send(Action::UpdateInstalled(result)).is_ok() {
                    wake.request_repaint();
                }
            })
            .ok();
    }

    pub fn abort(&mut self, job: u64) {
        if let Some(cancellation) = self.running.remove(&job) {
            cancellation.cancel();
        }
        self.sockets.stop(job);
    }

    pub fn finished(&mut self) -> Vec<Action> {
        let mut finished: Vec<Action> = self.finished.try_iter().collect();
        finished.extend(self.sockets.drain());
        finished
    }

    fn transport_for(
        &mut self,
        settings: &RequestSettings,
    ) -> Result<Arc<ReqwestTransport>, TransportError> {
        let cached = self
            .shared
            .iter()
            .position(|shared| shared.settings == *settings);
        let entry = match cached {
            Some(position) => self.shared.remove(position),
            None => SharedTransport {
                settings: settings.clone(),
                transport: Arc::new(ReqwestTransport::new(settings)?),
            },
        };
        let transport = Arc::clone(&entry.transport);
        self.shared.insert(0, entry);
        self.shared.truncate(CACHED_TRANSPORTS);
        Ok(transport)
    }

    fn report_failure(&self, tab: TabId, job: u64, failure: SendFailure) {
        let result = Err(failure);
        if self
            .report
            .send(Action::SendFinished { tab, job, result })
            .is_err()
        {
            unreachable!("the runner owns the receiving end");
        }
    }
}

fn download_and_install(release: &Release, settings: &RequestSettings) -> Result<(), String> {
    let name = updater::PACKAGE_NAME.ok_or(updater::UNSUPPORTED)?;
    let transport = ReqwestTransport::new(settings).map_err(|error| error.to_string())?;
    let client = GithubReleaseClient::new(transport, LATEST_RELEASE_URL);
    let package = download_package(&client, release, name).map_err(|error| error.to_string())?;
    updater::install(&package)
}
