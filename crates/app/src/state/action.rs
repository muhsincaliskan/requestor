use std::path::PathBuf;

use requestor_core::collection::RunStepOutcome;
use requestor_core::graphql::GraphQlSchema;
use requestor_core::history::HistoryEntry;
use requestor_core::import::{ImportError, Imported};
use requestor_core::migration::MigrationReport;
use requestor_core::postman_cloud::{CloudWorkspace, MigrationProgress};
use requestor_core::prepared::CodeLanguage;
use requestor_core::response::HttpResponse;
use requestor_core::secret::Secret;
use requestor_core::transport::SocketEvent;
use requestor_core::workspace::VariableAssignment;

use super::api_design::DesignAction;
use super::certificates::CertificateFile;
use super::examples::ExampleRef;
use super::folders::FolderPurpose;
use super::overlay::{LibraryTarget, Overlay, SaveTabForm};
use super::request_files::RequestFile;
use super::stream::StreamUpdate;
use super::tab::TabId;
use super::updates::{UpdateCheckOrigin, UpdateCheckResult};
use crate::failure::SendFailure;
use crate::response::ResponseFile;

#[derive(Debug)]
pub enum Action {
    NewTab,
    OpenItem {
        collection_id: String,
        item_id: String,
    },
    ActivateTab(TabId),
    ActivateNeighbourTab {
        forward: bool,
    },
    CloseTab(TabId),
    ForceCloseTab(TabId),
    CloseOtherTabs(TabId),
    DuplicateTab(TabId),
    TabEdited(TabId),
    SaveTab(TabId),
    SaveAndCloseTab(TabId),
    SaveTabInto {
        tab: TabId,
        name: String,
        collection_id: String,
        folder_id: Option<String>,
        close_after: bool,
    },
    Send(TabId),
    SendConfirmed(TabId),
    SendDespiteScript(TabId),
    CancelSend(TabId),
    FetchSchema(TabId),
    CancelSchema(TabId),
    SchemaFetched {
        tab: TabId,
        job: u64,
        result: Result<GraphQlSchema, String>,
    },
    SendFinished {
        tab: TabId,
        job: u64,
        result: Result<HttpResponse, SendFailure>,
    },
    StreamProgress {
        tab: TabId,
        job: u64,
        update: StreamUpdate,
    },
    SocketEvent {
        tab: TabId,
        job: u64,
        event: SocketEvent,
    },
    SocketEnded {
        tab: TabId,
        job: u64,
        result: Result<(), SendFailure>,
    },
    SendSocketMessage(TabId),
    CopyAsCurl {
        tab: TabId,
        include_secrets: bool,
    },
    OpenCode(TabId),
    ToggleCodePanel,
    CodePanelOptions {
        language: CodeLanguage,
        include_secrets: bool,
    },
    ShowCode {
        tab: TabId,
        language: CodeLanguage,
        include_secrets: bool,
    },
    CopyText(String),
    OpenHistoryEntry(Box<HistoryEntry>),
    OpenExample(ExampleRef),
    SaveExample(TabId),
    DeleteExample(ExampleRef),
    ChooseResponseLocation(TabId),
    ChooseReceivedBodyLocation(TabId),
    ChooseProtoFile(TabId),
    ProtoFilePicked {
        tab: TabId,
        path: PathBuf,
    },
    ChooseExampleResponseLocation(ExampleRef),
    WriteResponse {
        path: PathBuf,
        file: ResponseFile,
    },
    ClearHistory,
    NewCollection,
    NewCollectionForSave(SaveTabForm),
    AddFolder {
        collection_id: String,
        parent_id: Option<String>,
    },
    AddRequest {
        collection_id: String,
        parent_id: Option<String>,
    },
    DuplicateItem {
        collection_id: String,
        item_id: String,
    },
    MoveItem {
        collection_id: String,
        item_id: String,
        parent_id: Option<String>,
        index: usize,
    },
    MoveCollection {
        collection_id: String,
        index: usize,
    },
    Rename {
        target: LibraryTarget,
        name: String,
    },
    Delete(LibraryTarget),
    CollectionEdited(String),
    NewEnvironment,
    SelectEnvironment(Option<String>),
    EnvironmentEdited(String),
    AssignVariable(VariableAssignment),
    DefineVariables(TabId),
    ImportText(String),
    ImportFile(PathBuf),
    ImportDownloaded {
        job: u64,
        imported: Box<Result<Imported, ImportError>>,
    },
    ChooseImportFile,
    ImportFiles(Vec<PathBuf>),
    FilesDropped(Vec<PathBuf>),
    ChooseWorkspaceArchiveLocation,
    ExportWorkspaceArchive(PathBuf),
    OpenPostmanMigration,
    PostmanKeyLoaded(Option<Secret>),
    ListPostmanWorkspaces,
    PostmanWorkspacesListed {
        job: u64,
        listed: Result<Vec<CloudWorkspace>, String>,
    },
    MigratePostmanWorkspace,
    MigrationProgressed {
        job: u64,
        progress: MigrationProgress,
    },
    ChooseImportFiles,
    MigrationFinished {
        job: u64,
        report: Box<MigrationReport>,
    },
    ChooseCertificateFile(CertificateFile),
    ChooseRequestFile(RequestFile),
    ChooseEncodedBodyLocation(TabId),
    RequestFilePicked {
        file: RequestFile,
        path: PathBuf,
    },
    CertificateFilePicked {
        file: CertificateFile,
        path: PathBuf,
    },
    ChooseExportLocation {
        target: LibraryTarget,
        suggested: PathBuf,
        keep_credentials: bool,
    },
    Export {
        target: LibraryTarget,
        file_path: PathBuf,
        keep_credentials: bool,
    },
    ChooseFolder(FolderPurpose),
    ResetDataFolder,
    FolderPicked {
        purpose: FolderPurpose,
        path: PathBuf,
    },
    StopSavingToFolder(String),
    SettingsEdited,
    LayoutChanged,
    CheckForUpdates(UpdateCheckOrigin),
    UpdateChecked(UpdateCheckResult),
    OpenReleasePage,
    InstallUpdate,
    UpdateInstalled(Result<(), String>),
    RestartForUpdate,
    OpenRunner(String),
    CloseRunner,
    StartRun,
    StopRun(u64),
    RunStepFinished {
        job: u64,
        outcome: Box<RunStepOutcome>,
    },
    RunFinished {
        job: u64,
        error: Option<String>,
    },
    Design(DesignAction),
    Show(Overlay),
    DismissNotice,
    ConfirmImport,
    UndoImport,
    DismissImportToast,
}

impl Action {
    pub fn may_change_request_code(&self) -> bool {
        !matches!(
            self,
            Action::StreamProgress { .. }
                | Action::SocketEvent { .. }
                | Action::MigrationProgressed { .. }
                | Action::DismissNotice
                | Action::DismissImportToast
                | Action::LayoutChanged
                | Action::Design(DesignAction::Edited | DesignAction::Reviewed { .. })
        )
    }
}
