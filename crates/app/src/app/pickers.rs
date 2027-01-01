use requestor_core::draft::FileSlot;

use crate::file_picker;
use crate::state::{Action, DesignAction, DesignEffect, Effect};

pub fn follow_up(effect: Effect) -> Result<Option<Action>, Box<Effect>> {
    Ok(match effect {
        Effect::PickWorkspaceArchiveLocation => {
            file_picker::workspace_archive_location().map(Action::ExportWorkspaceArchive)
        }
        Effect::PickImportFiles => file_picker::postman_export_files().map(Action::ImportFiles),
        Effect::PickImportFile => file_picker::import_files().map(Action::FilesDropped),
        Effect::PickExportLocation {
            target,
            suggested,
            keep_credentials,
        } => file_picker::export_location(&suggested).map(|file_path| Action::Export {
            target,
            file_path,
            keep_credentials,
        }),
        Effect::PickResponseLocation(file) => file_picker::response_location(&file.name)
            .map(|path| Action::WriteResponse { path, file }),
        Effect::PickProtoFile(tab) => {
            file_picker::proto_file().map(|path| Action::ProtoFilePicked { tab, path })
        }
        Effect::PickCertificateFile(file) => {
            file_picker::certificate_file().map(|path| Action::CertificateFilePicked { file, path })
        }
        Effect::PickRequestFile(file) => {
            let picked = match file.slot {
                FileSlot::ProtoSchema => file_picker::proto_file(),
                FileSlot::WholeBody | FileSlot::FormRow(_) => file_picker::request_file(),
            };
            picked.map(|path| Action::RequestFilePicked { file, path })
        }
        Effect::Design(DesignEffect::PickFile) => {
            file_picker::openapi_file().map(|path| DesignAction::Open(path).into())
        }
        Effect::Design(DesignEffect::PickNewFile) => {
            file_picker::new_openapi_file().map(|path| DesignAction::Create(path).into())
        }
        Effect::PickFolder(purpose) => {
            file_picker::folder(&purpose).map(|path| Action::FolderPicked { purpose, path })
        }
        other => return Err(Box::new(other)),
    })
}
