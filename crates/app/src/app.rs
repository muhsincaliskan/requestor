use std::time::Instant;

use eframe::egui::{Context, Ui, ViewportCommand};
use requestor_core::workspace::{DataFolder, LoadedWorkspace, WorkspaceStore};

use crate::app_menu::AppMenu;
use crate::browser;
use crate::keychain::PostmanKeychain;
use crate::panels;
use crate::runner::Runner;
use crate::saver::Saver;
use crate::shortcuts;
use crate::state::{Action, AppState, DesignEffect, Effect, UpdateCheckOrigin};
use crate::theme::Look;
use crate::updater;
use crate::widgets::variable_text_edit;

pub struct RequestorApp {
    state: AppState,
    runner: Runner,
    saver: Saver,
    started: Instant,
    look: Option<Look>,
    sends_active_tab_on_start: bool,
    update_check_pending: bool,
    menu: Option<AppMenu>,
}

mod pickers;
mod window;

impl RequestorApp {
    pub fn new(
        loaded: LoadedWorkspace,
        store: WorkspaceStore,
        data_folder: Option<(DataFolder, std::io::Result<()>)>,
    ) -> Self {
        let mut state = AppState::new(loaded, store);
        state.can_install_updates = updater::can_install();
        if let Some((folder, settled)) = data_folder {
            state = state.with_data_folder(folder, settled);
        }
        RequestorApp {
            state,
            runner: Runner::new(),
            saver: Saver::start(),
            started: Instant::now(),
            look: None,
            sends_active_tab_on_start: false,
            update_check_pending: true,
            menu: None,
        }
    }

    pub fn sending_active_tab_on_start(mut self, enabled: bool) -> Self {
        self.sends_active_tab_on_start = enabled;
        self
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn apply(&mut self, actions: Vec<Action>, ctx: &Context) {
        let mut queue = std::collections::VecDeque::from(actions);
        while let Some(action) = queue.pop_front() {
            let effects = self.state.apply(action, self.now());
            queue.extend(self.execute(effects, ctx));
        }
    }

    fn execute(&mut self, effects: Vec<Effect>, ctx: &Context) -> Vec<Action> {
        let mut follow_ups = Vec::new();
        for effect in effects {
            match effect {
                Effect::Send {
                    tab,
                    job,
                    request,
                    settings,
                } => self.runner.send(tab, job, *request, &settings, ctx),
                Effect::OpenSocket {
                    tab,
                    job,
                    request,
                    settings,
                } => self.runner.open_socket(tab, job, *request, &settings, ctx),
                Effect::FetchSchema {
                    tab,
                    job,
                    request,
                    settings,
                } => self.runner.fetch_schema(tab, job, *request, &settings, ctx),
                Effect::SocketSend { job, text } => self.runner.socket_send(job, text),
                Effect::RunCollection(run) => self.runner.run_collection(*run, ctx),
                Effect::CopyText(text) => ctx.copy_text(text),
                Effect::OpenUrl(url) => {
                    if let Err(error) = browser::open(&url) {
                        self.state
                            .report_error(format!("Could not open the browser: {error}"));
                    }
                }
                Effect::Design(DesignEffect::Review { revision, text }) => {
                    self.runner.review_design(revision, text, ctx)
                }
                Effect::AbortSend(job) => self.runner.abort(job),
                Effect::CheckForUpdate(settings) => self.runner.check_for_update(&settings, ctx),
                Effect::InstallUpdate { release, settings } => {
                    self.runner.install_update(*release, &settings, ctx)
                }
                Effect::Relaunch => match updater::relaunch() {
                    Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                    Err(reason) => self
                        .state
                        .report_error(format!("Could not restart Requestor: {reason}")),
                },
                Effect::DownloadImport {
                    job,
                    address,
                    settings,
                } => self.runner.download_import(job, address, &settings, ctx),
                Effect::ImportFiles { job, paths } => self.runner.import_files(job, paths, ctx),
                Effect::LoadPostmanKey => match PostmanKeychain::load() {
                    Ok(key) => follow_ups.push(Action::PostmanKeyLoaded(key)),
                    Err(error) => self.state.warn(format!(
                        "Could not read the Postman key from the keychain: {error}"
                    )),
                },
                Effect::StorePostmanKey(key) => {
                    if let Err(error) = PostmanKeychain::store(key.as_ref()) {
                        self.state.warn(format!(
                            "Could not update the Postman key in the keychain: {error}"
                        ));
                    }
                }
                Effect::ListPostmanWorkspaces { job, key, settings } => self
                    .runner
                    .list_postman_workspaces(job, key, &settings, ctx),
                Effect::MigratePostmanWorkspace {
                    job,
                    key,
                    workspace_id,
                    settings,
                } => self
                    .runner
                    .migrate_postman_workspace(job, key, workspace_id, &settings, ctx),
                other => match pickers::follow_up(other) {
                    Ok(picked) => follow_ups.extend(picked),
                    Err(storage) => self.store(*storage),
                },
            }
        }
        follow_ups
    }

    fn store(&mut self, storage: Effect) {
        if let Err(reason) = self.saver.submit(storage) {
            self.state.report_error(format!("Could not save: {reason}"));
        }
    }

    fn refresh_look(&mut self, ctx: &Context) {
        let wanted = Look::of(self.state.interface());
        if self.look != Some(wanted) {
            wanted.apply(ctx);
            self.look = Some(wanted);
        }
    }
}

impl eframe::App for RequestorApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let mut pending = self.runner.finished();
        if std::mem::take(&mut self.sends_active_tab_on_start) {
            pending.extend(self.state.active_tab.map(Action::Send));
        }
        let menu = self.menu.get_or_insert_with(|| AppMenu::install(ctx));
        pending.extend(menu.actions(ctx));
        if std::mem::take(&mut self.update_check_pending) {
            pending.push(Action::CheckForUpdates(UpdateCheckOrigin::Startup));
        }
        self.apply(pending, ctx);
        let failures: Vec<String> = self.saver.failures().collect();
        for failure in failures {
            self.state.report_error(format!("Could not save {failure}"));
        }
        if window::remember(ctx, &mut self.state.workspace.session.layout) {
            self.apply(vec![Action::LayoutChanged], ctx);
        }
        let now = self.now();
        let writes = self.state.tick(now);
        let follow_ups = self.execute(writes, ctx);
        self.apply(follow_ups, ctx);
        if let Some(wait) = self.state.seconds_until_next_save(now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        self.refresh_look(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut actions = Vec::new();
        shortcuts::collect(&ctx, &mut self.state, &mut actions);
        let now = self.now();
        panels::show(ui, &mut self.state, now, &mut actions);
        actions.extend(
            variable_text_edit::take_committed(&ctx)
                .into_iter()
                .map(Action::AssignVariable),
        );
        self.apply(actions, &ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let writes = self.state.flush();
        for write in writes {
            if let Err(reason) = self.saver.submit(write) {
                eprintln!("could not save on exit: {reason}");
            }
        }
        self.saver.finish();
    }
}
