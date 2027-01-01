use std::path::PathBuf;

use requestor_core::prepared::PreparedRequest;
use requestor_core::secret::Secret;
use requestor_core::settings::RequestSettings;
use requestor_core::update::Release;
use requestor_core::workspace::{PendingDelete, PendingWrite, StoreWrite};

use super::api_design::DesignEffect;
use super::certificates::CertificateFile;
use super::collection_run::CollectionRunJob;
use super::folders::FolderPurpose;
use super::overlay::LibraryTarget;
use super::request_files::RequestFile;
use super::tab::TabId;
use crate::response::ResponseFile;

#[derive(Debug)]
pub enum Effect {
    Send {
        tab: TabId,
        job: u64,
        request: Box<PreparedRequest>,
        settings: Box<RequestSettings>,
    },
    OpenSocket {
        tab: TabId,
        job: u64,
        request: Box<PreparedRequest>,
        settings: Box<RequestSettings>,
    },
    FetchSchema {
        tab: TabId,
        job: u64,
        request: Box<PreparedRequest>,
        settings: Box<RequestSettings>,
    },
    SocketSend {
        job: u64,
        text: String,
    },
    RunCollection(Box<CollectionRunJob>),
    Persist(StoreWrite),
    DeleteFile(PathBuf),
    WriteFile {
        path: PathBuf,
        contents: String,
    },
    CopyText(String),
    OpenUrl(String),
    CheckForUpdate(Box<RequestSettings>),
    InstallUpdate {
        release: Box<Release>,
        settings: Box<RequestSettings>,
    },
    Relaunch,
    AbortSend(u64),
    PickImportFile,
    PickImportFiles,
    PickWorkspaceArchiveLocation,
    WriteArchive {
        path: PathBuf,
        contents: Vec<u8>,
    },
    LoadPostmanKey,
    StorePostmanKey(Option<Secret>),
    ListPostmanWorkspaces {
        job: u64,
        key: Secret,
        settings: Box<RequestSettings>,
    },
    MigratePostmanWorkspace {
        job: u64,
        key: Secret,
        workspace_id: String,
        settings: Box<RequestSettings>,
    },
    ImportFiles {
        job: u64,
        paths: Vec<PathBuf>,
    },
    DownloadImport {
        job: u64,
        address: String,
        settings: Box<RequestSettings>,
    },
    PickExportLocation {
        target: LibraryTarget,
        suggested: PathBuf,
        keep_credentials: bool,
    },
    PickResponseLocation(ResponseFile),
    WriteResponse {
        path: PathBuf,
        file: ResponseFile,
    },
    PickProtoFile(TabId),
    PickFolder(FolderPurpose),
    PickCertificateFile(CertificateFile),
    PickRequestFile(RequestFile),
    Design(DesignEffect),
}

impl Effect {
    pub fn store(self) -> Result<(), String> {
        match self {
            Effect::Persist(write) => write.commit().map_err(|error| error.to_string()),
            Effect::DeleteFile(path) => PendingDelete::new(path)
                .commit()
                .map_err(|error| error.to_string()),
            Effect::WriteArchive { path, contents } => PendingWrite::new(path, contents)
                .commit()
                .map_err(|error| error.to_string()),
            Effect::WriteFile { path, contents } => PendingWrite::new(path, contents)
                .commit()
                .map_err(|error| error.to_string()),
            Effect::WriteResponse { path, file } => PendingWrite::new(path, file.contents)
                .commit()
                .map_err(|error| error.to_string()),
            Effect::Send { .. }
            | Effect::OpenSocket { .. }
            | Effect::SocketSend { .. }
            | Effect::RunCollection(_)
            | Effect::FetchSchema { .. }
            | Effect::CopyText(_)
            | Effect::OpenUrl(_)
            | Effect::CheckForUpdate(_)
            | Effect::InstallUpdate { .. }
            | Effect::Relaunch
            | Effect::AbortSend(_)
            | Effect::PickImportFile
            | Effect::PickImportFiles
            | Effect::PickWorkspaceArchiveLocation
            | Effect::LoadPostmanKey
            | Effect::StorePostmanKey(_)
            | Effect::ListPostmanWorkspaces { .. }
            | Effect::MigratePostmanWorkspace { .. }
            | Effect::ImportFiles { .. }
            | Effect::DownloadImport { .. }
            | Effect::PickExportLocation { .. }
            | Effect::PickResponseLocation(_)
            | Effect::PickProtoFile(_)
            | Effect::PickFolder(_)
            | Effect::PickCertificateFile(_)
            | Effect::PickRequestFile(_)
            | Effect::Design(_) => Ok(()),
        }
    }
}
