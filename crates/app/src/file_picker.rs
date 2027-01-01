use std::path::{Path, PathBuf};

use rfd::FileDialog;

use crate::state::FolderPurpose;

const IMPORT_TITLE: &str = "Import into Requestor";
const EXPORT_TITLE: &str = "Export from Requestor";
const SAVE_FOLDER_TITLE: &str = "Choose an empty folder for the collection";
const OPEN_FOLDER_TITLE: &str = "Open a collection folder";
const DATA_FOLDER_TITLE: &str = "Choose where Requestor keeps its data";
const POSTMAN_FILES_TITLE: &str = "Choose Postman export files";
const POSTMAN_FOLDER_TITLE: &str = "Choose a folder of Postman exports";
const POSTMAN_FILTER_NAME: &str = "Postman exports";
const POSTMAN_EXTENSIONS: [&str; 2] = ["json", "zip"];
const ARCHIVE_TITLE: &str = "Export the workspace as a zip";
const ARCHIVE_FILTER_NAME: &str = "Zip archive";
const ARCHIVE_EXTENSIONS: [&str; 1] = ["zip"];
const ARCHIVE_FILE_NAME: &str = "Requestor workspace.zip";
const RESPONSE_TITLE: &str = "Save the response";
const REQUEST_FILE_TITLE: &str = "Choose a file to send";
const CERTIFICATE_TITLE: &str = "Choose a PEM certificate or key";
const PROTO_TITLE: &str = "Choose a .proto file";
const PROTO_FILTER_NAME: &str = "Protocol Buffers schema";
const PROTO_EXTENSIONS: [&str; 1] = ["proto"];
const OPENAPI_TITLE: &str = "Choose an OpenAPI file to edit";
const NEW_OPENAPI_TITLE: &str = "Create an OpenAPI file";
const OPENAPI_FILTER_NAME: &str = "OpenAPI";
const OPENAPI_EXTENSIONS: [&str; 3] = ["yaml", "yml", "json"];
const NEW_OPENAPI_EXTENSIONS: [&str; 2] = ["yaml", "yml"];
const NEW_OPENAPI_NAME: &str = "openapi.yaml";
const PEM_FILTER_NAME: &str = "PEM";
const PEM_EXTENSIONS: [&str; 4] = ["pem", "crt", "cer", "key"];

pub fn import_files() -> Option<Vec<PathBuf>> {
    FileDialog::new().set_title(IMPORT_TITLE).pick_files()
}

pub fn postman_export_files() -> Option<Vec<PathBuf>> {
    FileDialog::new()
        .set_title(POSTMAN_FILES_TITLE)
        .add_filter(POSTMAN_FILTER_NAME, &POSTMAN_EXTENSIONS)
        .pick_files()
}

pub fn workspace_archive_location() -> Option<PathBuf> {
    FileDialog::new()
        .set_title(ARCHIVE_TITLE)
        .add_filter(ARCHIVE_FILTER_NAME, &ARCHIVE_EXTENSIONS)
        .set_file_name(ARCHIVE_FILE_NAME)
        .save_file()
}

pub fn response_location(suggested_name: &str) -> Option<PathBuf> {
    FileDialog::new()
        .set_title(RESPONSE_TITLE)
        .set_file_name(suggested_name)
        .save_file()
}

pub fn request_file() -> Option<PathBuf> {
    FileDialog::new().set_title(REQUEST_FILE_TITLE).pick_file()
}

pub fn openapi_file() -> Option<PathBuf> {
    FileDialog::new()
        .set_title(OPENAPI_TITLE)
        .add_filter(OPENAPI_FILTER_NAME, &OPENAPI_EXTENSIONS)
        .pick_file()
}

pub fn new_openapi_file() -> Option<PathBuf> {
    FileDialog::new()
        .set_title(NEW_OPENAPI_TITLE)
        .add_filter(OPENAPI_FILTER_NAME, &NEW_OPENAPI_EXTENSIONS)
        .set_file_name(NEW_OPENAPI_NAME)
        .save_file()
}

pub fn proto_file() -> Option<PathBuf> {
    FileDialog::new()
        .set_title(PROTO_TITLE)
        .add_filter(PROTO_FILTER_NAME, &PROTO_EXTENSIONS)
        .pick_file()
}

pub fn certificate_file() -> Option<PathBuf> {
    FileDialog::new()
        .set_title(CERTIFICATE_TITLE)
        .add_filter(PEM_FILTER_NAME, &PEM_EXTENSIONS)
        .pick_file()
}

pub fn folder(purpose: &FolderPurpose) -> Option<PathBuf> {
    let title = match purpose {
        FolderPurpose::SaveCollection(_) => SAVE_FOLDER_TITLE,
        FolderPurpose::OpenCollection => OPEN_FOLDER_TITLE,
        FolderPurpose::DataFolder => DATA_FOLDER_TITLE,
        FolderPurpose::PostmanExport => POSTMAN_FOLDER_TITLE,
    };
    FileDialog::new().set_title(title).pick_folder()
}

pub fn export_location(suggested: &Path) -> Option<PathBuf> {
    let mut dialog = FileDialog::new().set_title(EXPORT_TITLE);
    if let Some(directory) = suggested.parent().filter(|directory| directory.is_dir()) {
        dialog = dialog.set_directory(directory);
    }
    if let Some(name) = suggested.file_name() {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    dialog.save_file()
}
