//! Versioned application settings, defaults, partial patches, and validation.

use crate::error::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Current settings schema version.
pub const SETTINGS_SCHEMA_VERSION: u32 = 1;

fn default_theme() -> String {
    "queryforge-dark".to_string()
}
fn default_density() -> String {
    "compact".to_string()
}
fn default_accent() -> String {
    "#3b82f6".to_string()
}
fn default_corner_style() -> String {
    "rounded".to_string()
}
fn default_background_preset() -> String {
    "grid".to_string()
}
const fn default_background_opacity() -> u8 {
    12
}
const fn default_background_blur() -> u8 {
    0
}
const fn default_true() -> bool {
    true
}
const fn default_sidebar_width() -> u16 {
    260
}
const fn default_bottom_panel_height() -> u16 {
    220
}
fn default_null_display() -> String {
    "NULL".to_string()
}
fn default_date_format() -> String {
    "iso".to_string()
}

/// Full application settings persisted as JSON in `qf-store`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Settings {
    pub schema_version: u32,
    pub ui: UiSettings,
    pub editor: EditorSettings,
    pub grid: GridSettings,
    pub query: QuerySettings,
    pub output: OutputSettings,
    pub security: SecuritySettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            ui: UiSettings::default(),
            editor: EditorSettings::default(),
            grid: GridSettings::default(),
            query: QuerySettings::default(),
            output: OutputSettings::default(),
            security: SecuritySettings::default(),
        }
    }
}

/// UI appearance & localization settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UiSettings {
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    pub skin: String,
    pub font_family: String,
    pub font_size: u16,
    #[serde(default = "default_density")]
    pub density: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_corner_style")]
    pub corner_style: String,
    #[serde(default = "default_background_preset")]
    pub background_preset: String,
    #[serde(default)]
    pub background_custom_path: Option<String>,
    #[serde(default = "default_background_opacity")]
    pub background_opacity: u8,
    #[serde(default = "default_background_blur")]
    pub background_blur: u8,
    #[serde(default)]
    pub background_in_editor: bool,
    #[serde(default = "default_true")]
    pub restore_session: bool,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: u16,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default = "default_bottom_panel_height")]
    pub bottom_panel_height: u16,
    #[serde(default)]
    pub bottom_panel_collapsed: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            language: "en".to_string(),
            theme: default_theme(),
            skin: "compact-pro".to_string(),
            font_family: "Inter, system-ui, -apple-system, Segoe UI, sans-serif".to_string(),
            font_size: 13,
            density: default_density(),
            accent: default_accent(),
            corner_style: default_corner_style(),
            background_preset: default_background_preset(),
            background_custom_path: None,
            background_opacity: default_background_opacity(),
            background_blur: default_background_blur(),
            background_in_editor: false,
            restore_session: true,
            sidebar_width: default_sidebar_width(),
            sidebar_collapsed: false,
            bottom_panel_height: default_bottom_panel_height(),
            bottom_panel_collapsed: false,
        }
    }
}

/// SQL Editor formatting and display settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EditorSettings {
    pub font_family: String,
    pub font_size: u16,
    pub tab_size: u8,
    pub word_wrap: bool,
    pub line_numbers: bool,
    #[serde(default = "default_true")]
    pub ligatures: bool,
    #[serde(default = "default_true")]
    pub autocomplete: bool,
    #[serde(default)]
    pub uppercase_keywords: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_family: "JetBrains Mono, Fira Code, Cascadia Mono, Consolas, monospace"
                .to_string(),
            font_size: 13,
            tab_size: 2,
            word_wrap: false,
            line_numbers: true,
            ligatures: true,
            autocomplete: true,
            uppercase_keywords: false,
        }
    }
}

/// Result grid display and count settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GridSettings {
    pub show_row_numbers: bool,
    pub auto_count_total: bool,
    pub count_timeout_s: u32,
    #[serde(default = "default_null_display")]
    pub null_display: String,
    #[serde(default = "default_date_format")]
    pub date_format: String,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            show_row_numbers: true,
            auto_count_total: true,
            count_timeout_s: 10,
            null_display: default_null_display(),
            date_format: default_date_format(),
        }
    }
}

/// Query execution behavior settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuerySettings {
    pub default_row_limit: u32,
    pub stop_on_error: bool,
}

impl Default for QuerySettings {
    fn default() -> Self {
        Self {
            default_row_limit: 1000,
            stop_on_error: true,
        }
    }
}

/// Output panel layout settings.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OutputSettings {
    pub pinned: bool,
}

/// Security and secret storage preference settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SecuritySettings {
    pub secret_backend: String,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            secret_backend: "auto".to_string(),
        }
    }
}

/// Partial update patch for [`Settings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SettingsPatch {
    pub ui: Option<UiSettingsPatch>,
    pub editor: Option<EditorSettingsPatch>,
    pub grid: Option<GridSettingsPatch>,
    pub query: Option<QuerySettingsPatch>,
    pub output: Option<OutputSettingsPatch>,
    pub security: Option<SecuritySettingsPatch>,
}

/// Partial update for [`UiSettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UiSettingsPatch {
    pub language: Option<String>,
    pub theme: Option<String>,
    pub skin: Option<String>,
    pub font_family: Option<String>,
    pub font_size: Option<u16>,
    pub density: Option<String>,
    pub accent: Option<String>,
    pub corner_style: Option<String>,
    pub background_preset: Option<String>,
    pub background_custom_path: Option<Option<String>>,
    pub background_opacity: Option<u8>,
    pub background_blur: Option<u8>,
    pub background_in_editor: Option<bool>,
    pub restore_session: Option<bool>,
    pub sidebar_width: Option<u16>,
    pub sidebar_collapsed: Option<bool>,
    pub bottom_panel_height: Option<u16>,
    pub bottom_panel_collapsed: Option<bool>,
}

/// Partial update for [`EditorSettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EditorSettingsPatch {
    pub font_family: Option<String>,
    pub font_size: Option<u16>,
    pub tab_size: Option<u8>,
    pub word_wrap: Option<bool>,
    pub line_numbers: Option<bool>,
    pub ligatures: Option<bool>,
    pub autocomplete: Option<bool>,
    pub uppercase_keywords: Option<bool>,
}

/// Partial update for [`GridSettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GridSettingsPatch {
    pub show_row_numbers: Option<bool>,
    pub auto_count_total: Option<bool>,
    pub count_timeout_s: Option<u32>,
    pub null_display: Option<String>,
    pub date_format: Option<String>,
}

/// Partial update for [`QuerySettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QuerySettingsPatch {
    pub default_row_limit: Option<u32>,
    pub stop_on_error: Option<bool>,
}

/// Partial update for [`OutputSettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OutputSettingsPatch {
    pub pinned: Option<bool>,
}

/// Partial update for [`SecuritySettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SecuritySettingsPatch {
    pub secret_backend: Option<String>,
}

fn is_valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

fn is_valid_theme(value: &str) -> bool {
    matches!(
        value,
        "system"
            | "queryforge-dark"
            | "queryforge-light"
            | "midnight"
            | "solarized-light"
            | "solarized-dark"
            | "high-contrast"
    ) || value.starts_with("custom:")
}

impl Settings {
    /// Applies a partial [`SettingsPatch`] onto a cloned `Settings` and validates the result.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Validation.*`) if any patched value is outside allowed bounds.
    pub fn apply_patch(&self, patch: SettingsPatch) -> Result<Self, AppError> {
        let mut next = self.clone();

        if let Some(ui) = patch.ui {
            if let Some(language) = ui.language {
                next.ui.language = language;
            }
            if let Some(theme) = ui.theme {
                next.ui.theme = theme;
            }
            if let Some(skin) = ui.skin {
                next.ui.skin = skin;
            }
            if let Some(font_family) = ui.font_family {
                next.ui.font_family = font_family;
            }
            if let Some(font_size) = ui.font_size {
                next.ui.font_size = font_size;
            }
            if let Some(density) = ui.density {
                next.ui.density = density;
            }
            if let Some(accent) = ui.accent {
                next.ui.accent = accent;
            }
            if let Some(corner_style) = ui.corner_style {
                next.ui.corner_style = corner_style;
            }
            if let Some(background_preset) = ui.background_preset {
                next.ui.background_preset = background_preset;
            }
            if let Some(background_custom_path) = ui.background_custom_path {
                next.ui.background_custom_path = background_custom_path;
            }
            if let Some(background_opacity) = ui.background_opacity {
                next.ui.background_opacity = background_opacity;
            }
            if let Some(background_blur) = ui.background_blur {
                next.ui.background_blur = background_blur;
            }
            if let Some(background_in_editor) = ui.background_in_editor {
                next.ui.background_in_editor = background_in_editor;
            }
            if let Some(restore_session) = ui.restore_session {
                next.ui.restore_session = restore_session;
            }
            if let Some(sidebar_width) = ui.sidebar_width {
                next.ui.sidebar_width = sidebar_width;
            }
            if let Some(sidebar_collapsed) = ui.sidebar_collapsed {
                next.ui.sidebar_collapsed = sidebar_collapsed;
            }
            if let Some(bottom_panel_height) = ui.bottom_panel_height {
                next.ui.bottom_panel_height = bottom_panel_height;
            }
            if let Some(bottom_panel_collapsed) = ui.bottom_panel_collapsed {
                next.ui.bottom_panel_collapsed = bottom_panel_collapsed;
            }
        }

        if let Some(editor) = patch.editor {
            if let Some(font_family) = editor.font_family {
                next.editor.font_family = font_family;
            }
            if let Some(font_size) = editor.font_size {
                next.editor.font_size = font_size;
            }
            if let Some(tab_size) = editor.tab_size {
                next.editor.tab_size = tab_size;
            }
            if let Some(word_wrap) = editor.word_wrap {
                next.editor.word_wrap = word_wrap;
            }
            if let Some(line_numbers) = editor.line_numbers {
                next.editor.line_numbers = line_numbers;
            }
            if let Some(ligatures) = editor.ligatures {
                next.editor.ligatures = ligatures;
            }
            if let Some(autocomplete) = editor.autocomplete {
                next.editor.autocomplete = autocomplete;
            }
            if let Some(uppercase_keywords) = editor.uppercase_keywords {
                next.editor.uppercase_keywords = uppercase_keywords;
            }
        }

        if let Some(grid) = patch.grid {
            if let Some(show_row_numbers) = grid.show_row_numbers {
                next.grid.show_row_numbers = show_row_numbers;
            }
            if let Some(auto_count_total) = grid.auto_count_total {
                next.grid.auto_count_total = auto_count_total;
            }
            if let Some(count_timeout_s) = grid.count_timeout_s {
                next.grid.count_timeout_s = count_timeout_s;
            }
            if let Some(null_display) = grid.null_display {
                next.grid.null_display = null_display;
            }
            if let Some(date_format) = grid.date_format {
                next.grid.date_format = date_format;
            }
        }

        if let Some(query) = patch.query {
            if let Some(default_row_limit) = query.default_row_limit {
                next.query.default_row_limit = default_row_limit;
            }
            if let Some(stop_on_error) = query.stop_on_error {
                next.query.stop_on_error = stop_on_error;
            }
        }

        if let Some(output) = patch.output {
            if let Some(pinned) = output.pinned {
                next.output.pinned = pinned;
            }
        }

        if let Some(security) = patch.security {
            if let Some(secret_backend) = security.secret_backend {
                next.security.secret_backend = secret_backend;
            }
        }

        next.validate()?;
        Ok(next)
    }

    /// Validates all settings fields against allowed domains and ranges.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Validation.*`) on the first invalid field.
    pub fn validate(&self) -> Result<(), AppError> {
        if !matches!(self.ui.language.as_str(), "en" | "vi") {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "ui.language",
                "language must be 'en' or 'vi'",
            ));
        }
        if !is_valid_theme(&self.ui.theme) {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "ui.theme",
                "ui.theme must be a built-in theme, 'system', or 'custom:*'",
            ));
        }
        if !matches!(
            self.ui.density.as_str(),
            "compact" | "default" | "comfortable"
        ) {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "ui.density",
                "ui.density must be 'compact', 'default', or 'comfortable'",
            ));
        }
        if !is_valid_hex_color(&self.ui.accent) {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "ui.accent",
                "ui.accent must be a #RRGGBB hex color",
            ));
        }
        if !matches!(self.ui.corner_style.as_str(), "sharp" | "rounded") {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "ui.corner_style",
                "ui.corner_style must be 'sharp' or 'rounded'",
            ));
        }
        if !matches!(
            self.ui.background_preset.as_str(),
            "none" | "grid" | "dots" | "waves" | "mesh" | "custom"
        ) {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "ui.background_preset",
                "ui.background_preset must be 'none', 'grid', 'dots', 'waves', 'mesh', or 'custom'",
            ));
        }
        if self.ui.background_opacity > 30 {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "ui.background_opacity",
                "ui.background_opacity must be between 0 and 30",
            ));
        }
        if self.ui.background_blur > 20 {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "ui.background_blur",
                "ui.background_blur must be between 0 and 20",
            ));
        }
        if !(160..=600).contains(&self.ui.sidebar_width) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "ui.sidebar_width",
                "ui.sidebar_width must be between 160 and 600",
            ));
        }
        if !(100..=600).contains(&self.ui.bottom_panel_height) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "ui.bottom_panel_height",
                "ui.bottom_panel_height must be between 100 and 600",
            ));
        }
        if !(11..=16).contains(&self.ui.font_size) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "ui.font_size",
                "ui.font_size must be between 11 and 16",
            ));
        }
        if self.ui.font_family.trim().is_empty() {
            return Err(AppError::validation(
                ErrorCode::ValidationRequired,
                "ui.font_family",
                "ui.font_family cannot be empty",
            ));
        }
        if !(10..=24).contains(&self.editor.font_size) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "editor.font_size",
                "editor.font_size must be between 10 and 24",
            ));
        }
        if !(1..=8).contains(&self.editor.tab_size) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "editor.tab_size",
                "editor.tab_size must be between 1 and 8",
            ));
        }
        if !(1..=300).contains(&self.grid.count_timeout_s) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "grid.count_timeout_s",
                "grid.count_timeout_s must be between 1 and 300",
            ));
        }
        if self.grid.null_display.trim().is_empty() {
            return Err(AppError::validation(
                ErrorCode::ValidationRequired,
                "grid.null_display",
                "grid.null_display cannot be empty",
            ));
        }
        if !matches!(self.grid.date_format.as_str(), "iso" | "locale" | "mysql") {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "grid.date_format",
                "grid.date_format must be 'iso', 'locale', or 'mysql'",
            ));
        }
        if !(1..=1_000_000).contains(&self.query.default_row_limit) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "query.default_row_limit",
                "query.default_row_limit must be between 1 and 1,000,000",
            ));
        }
        if !matches!(
            self.security.secret_backend.as_str(),
            "auto" | "keyring" | "vault"
        ) {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "security.secret_backend",
                "secret_backend must be 'auto', 'keyring', or 'vault'",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_match_spec() {
        let s = Settings::default();
        assert_eq!(s.ui.language, "en");
        assert_eq!(s.ui.theme, "queryforge-dark");
        assert_eq!(s.ui.density, "compact");
        assert_eq!(s.ui.accent, "#3b82f6");
        assert_eq!(s.ui.corner_style, "rounded");
        assert!(s.grid.show_row_numbers);
        assert!(s.grid.auto_count_total);
        assert_eq!(s.grid.count_timeout_s, 10);
        assert_eq!(s.grid.null_display, "NULL");
        assert_eq!(s.grid.date_format, "iso");
        assert_eq!(s.query.default_row_limit, 1000);
        assert!(s.query.stop_on_error);
        assert!(!s.output.pinned);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn partial_patch_updates_only_specified_fields() {
        let base = Settings::default();
        let patch = SettingsPatch {
            ui: Some(UiSettingsPatch {
                language: Some("vi".to_string()),
                font_size: Some(15),
                density: Some("comfortable".to_string()),
                accent: Some("#10b981".to_string()),
                ..Default::default()
            }),
            query: Some(QuerySettingsPatch {
                default_row_limit: Some(500),
                ..Default::default()
            }),
            ..Default::default()
        };

        let updated = base.apply_patch(patch).expect("valid patch");
        assert_eq!(updated.ui.language, "vi");
        assert_eq!(updated.ui.font_size, 15);
        assert_eq!(updated.ui.density, "comfortable");
        assert_eq!(updated.ui.accent, "#10b981");
        assert_eq!(updated.ui.theme, "queryforge-dark");
        assert_eq!(updated.query.default_row_limit, 500);
        assert!(updated.query.stop_on_error);
    }

    #[test]
    fn rejects_invalid_values_with_validation_error() {
        let base = Settings::default();
        let bad_font = SettingsPatch {
            ui: Some(UiSettingsPatch {
                font_size: Some(42),
                ..Default::default()
            }),
            ..Default::default()
        };
        let err = base.apply_patch(bad_font).expect_err("should fail");
        assert_eq!(err.code, ErrorCode::ValidationOutOfRange);

        let bad_lang = SettingsPatch {
            ui: Some(UiSettingsPatch {
                language: Some("fr".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let err = base.apply_patch(bad_lang).expect_err("should fail");
        assert_eq!(err.code, ErrorCode::ValidationInvalidFormat);

        let bad_accent = SettingsPatch {
            ui: Some(UiSettingsPatch {
                accent: Some("red".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let err = base.apply_patch(bad_accent).expect_err("should fail");
        assert_eq!(err.code, ErrorCode::ValidationInvalidFormat);

        let bad_opacity = SettingsPatch {
            ui: Some(UiSettingsPatch {
                background_opacity: Some(50),
                ..Default::default()
            }),
            ..Default::default()
        };
        let err = base.apply_patch(bad_opacity).expect_err("should fail");
        assert_eq!(err.code, ErrorCode::ValidationOutOfRange);
    }
}
