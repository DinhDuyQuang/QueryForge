//! Streaming SQL/CSV/JSON/NDJSON import & export engine (`qf-transfer`).

pub mod export;
pub mod import;
pub mod schema_transfer;

pub use export::{
    format_cli_args_preview, run_export_job, CsvOptions, ExportContentMode, ExportFormat,
    ExportJobRequest, ExportReport, ExportTarget, JsonOptions, SqlExportOptions,
    TransferProgressEvent,
};
pub use import::{
    preview_import_file, run_import_job, ColumnMapping, ImportFormat, ImportInsertMode,
    ImportJobRequest, ImportPreview, ImportReport,
};
pub use schema_transfer::{
    build_transfer_script, compare_schemas, execute_schema_transfer, verify_schema_transfer,
    DiffItem, DiffStatus, SchemaCompareReport, SchemaCompareRequest, SchemaScriptPlan,
    SchemaTransferOptions, SchemaTransferReport, SchemaTransferRequest, SelectedObject,
    TableCopyStat, TableDiffStrategy, TransferObjectKind,
};

/// Returns the crate identifier for smoke-testing workspace wiring.
#[must_use]
pub const fn crate_name() -> &'static str {
    "qf-transfer"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_crate_name() {
        assert_eq!(crate_name(), "qf-transfer");
    }
}
