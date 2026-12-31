#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod app_menu;
mod browser;
mod failure;
mod file_name;
mod file_picker;
mod gallery;
mod keychain;
mod palette;
mod panels;
mod response;
mod runner;
mod saver;
mod shortcuts;
mod state;
mod theme;
mod updater;
mod widgets;

use std::sync::Arc;

use app::RequestorApp;
use eframe::egui::ViewportBuilder;
use keychain::KeychainVaultStore;
use requestor_core::workspace::{DataFolder, WindowLayout, WorkspaceStore};

const APP_NAME: &str = "Requestor";
const FALLBACK_STORE_DIRECTORY: &str = ".requestor";
const SEND_ON_START_FLAG: &str = "--send-active-tab";
#[cfg(not(target_os = "macos"))]
const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../../../assets/icon/window-64.rgba");
#[cfg(not(target_os = "macos"))]
const WINDOW_ICON_SIZE: u32 = 64;

fn main() -> eframe::Result {
    if std::env::args().any(|argument| argument == gallery::GALLERY_FLAG) {
        return gallery::run();
    }
    let data_folder = WorkspaceStore::default_data_folder();
    let settled = data_folder
        .as_ref()
        .map(DataFolder::settle)
        .unwrap_or(Ok(()));
    let store = data_folder.as_ref().map_or_else(
        || WorkspaceStore::new(FALLBACK_STORE_DIRECTORY),
        |folder| WorkspaceStore::new(folder.location()),
    );
    let keychain_root = data_folder.as_ref().map_or_else(
        || store.root().to_path_buf(),
        |folder| folder.home().to_path_buf(),
    );
    let keychain = KeychainVaultStore::for_workspace(&keychain_root);
    let mut store = store.with_vault(Arc::new(keychain));
    let loaded = store.load();
    let layout = &loaded.workspace.session.layout;
    let send_on_start = std::env::args().any(|argument| argument == SEND_ON_START_FLAG);
    eframe::run_native(
        APP_NAME,
        eframe::NativeOptions {
            viewport: with_window_icon(
                ViewportBuilder::default()
                    .with_inner_size(layout.window_size())
                    .with_maximized(layout.is_maximized())
                    .with_min_inner_size(WindowLayout::MIN_WINDOW_SIZE),
            ),
            ..eframe::NativeOptions::default()
        },
        Box::new(move |creation_context| {
            theme::install_fonts(&creation_context.egui_ctx);
            Ok(Box::new(
                RequestorApp::new(loaded, store, data_folder.map(|folder| (folder, settled)))
                    .sending_active_tab_on_start(send_on_start),
            ))
        }),
    )
}

#[cfg(not(target_os = "macos"))]
fn with_window_icon(viewport: ViewportBuilder) -> ViewportBuilder {
    viewport.with_icon(eframe::egui::IconData {
        rgba: WINDOW_ICON_RGBA.to_vec(),
        width: WINDOW_ICON_SIZE,
        height: WINDOW_ICON_SIZE,
    })
}

#[cfg(target_os = "macos")]
fn with_window_icon(viewport: ViewportBuilder) -> ViewportBuilder {
    viewport.with_icon(eframe::egui::IconData::default())
}
