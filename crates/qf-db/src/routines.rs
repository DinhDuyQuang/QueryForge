//! Stored Procedure & Function parameter metadata, EN/VI formatting & examples,
//! and safe SQL invocation builder (`P7-T01`, `P7-T02`, `P7-T04`).

use crate::meta::{query_show_create, row_opt_str, row_opt_u64, row_str, ObjectKind};
use crate::mysql::map_mysql_async_error;
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Row};
use qf_core::error::AppError;
use qf_sql::ddl::{quote_ident, quote_qualified, quote_string};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

/// Metadata for a single stored routine parameter (`P7-T01`, `P7-T02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineParamInfo {
    pub ordinal_position: u32,
    pub mode: String,
    pub name: String,
    pub data_type: String,
    pub dtd_identifier: String,
    pub char_max_length: Option<u64>,
    pub numeric_precision: Option<u64>,
    pub numeric_scale: Option<u64>,
    pub datetime_precision: Option<u64>,
    pub enum_values: Vec<String>,
    pub description_en: String,
    pub description_vi: String,
    pub format_hint_en: String,
    pub format_hint_vi: String,
    pub example: String,
}

/// Full routine metadata returned to the parameter input dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineMetadata {
    pub schema: String,
    pub name: String,
    pub routine_type: String,
    pub comment: String,
    pub params: Vec<RoutineParamInfo>,
    pub return_type: Option<String>,
}

/// User-supplied argument value for executing a stored procedure or function.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineArgInput {
    pub name: String,
    pub mode: String,
    pub value: Option<String>,
    pub is_null: bool,
    pub data_type: String,
}

/// Queries `information_schema.PARAMETERS`, `ROUTINES`, and `SHOW CREATE` for routine parameter metadata.
///
/// # Errors
/// Returns [`AppError`] on MySQL query failure.
pub async fn query_routine_metadata(
    conn: &mut Conn,
    schema: &str,
    name: &str,
    routine_type: &str,
) -> Result<RoutineMetadata, AppError> {
    let rtype_upper = routine_type.to_ascii_uppercase();
    let comment_rows: Vec<Row> = conn
        .exec(
            "SELECT ROUTINE_COMMENT
             FROM information_schema.ROUTINES
             WHERE ROUTINE_SCHEMA = ? AND ROUTINE_NAME = ? AND ROUTINE_TYPE = ?",
            (schema, name, &rtype_upper),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;
    let comment = comment_rows
        .first()
        .and_then(|r| row_opt_str(r, 0))
        .unwrap_or_default();

    let kind = if rtype_upper == "FUNCTION" {
        ObjectKind::Function
    } else {
        ObjectKind::Procedure
    };
    let ddl = query_show_create(conn, kind, schema, name)
        .await
        .unwrap_or_default();

    let (param_docs, param_examples) = parse_doc_annotations(&comment, &ddl);

    let param_rows: Vec<Row> = conn
        .exec(
            "SELECT ORDINAL_POSITION, PARAMETER_MODE, PARAMETER_NAME, DATA_TYPE, DTD_IDENTIFIER,
                    CHARACTER_MAXIMUM_LENGTH, NUMERIC_PRECISION, NUMERIC_SCALE, DATETIME_PRECISION
             FROM information_schema.PARAMETERS
             WHERE SPECIFIC_SCHEMA = ? AND SPECIFIC_NAME = ? AND ROUTINE_TYPE = ?
             ORDER BY ORDINAL_POSITION ASC",
            (schema, name, &rtype_upper),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut return_type: Option<String> = None;
    let mut params = Vec::new();

    for row in param_rows {
        let ordinal = row_opt_u64(&row, 0).unwrap_or(0);
        let ordinal_u32 = u32::try_from(ordinal).unwrap_or(0);
        let mode = row_opt_str(&row, 1).unwrap_or_else(|| "IN".to_string());
        let p_name = row_opt_str(&row, 2).unwrap_or_default();
        let data_type = row_str(&row, 3).to_ascii_lowercase();
        let dtd = row_str(&row, 4);
        let char_max = row_opt_u64(&row, 5);
        let num_prec = row_opt_u64(&row, 6);
        let num_scale = row_opt_u64(&row, 7);
        let dt_prec = row_opt_u64(&row, 8);

        if ordinal_u32 == 0 {
            return_type = Some(dtd);
            continue;
        }

        let enum_values = extract_enum_set_values(&dtd);
        let (auto_en, auto_vi, fmt_en, fmt_vi, auto_ex) = describe_mysql_type(
            &mode,
            &data_type,
            &dtd,
            char_max,
            num_prec,
            num_scale,
            dt_prec,
            &enum_values,
        );

        let doc_override = param_docs.get(&p_name.to_ascii_lowercase());
        let ex_override = param_examples.get(&p_name.to_ascii_lowercase());

        params.push(RoutineParamInfo {
            ordinal_position: ordinal_u32,
            mode,
            name: p_name,
            data_type,
            dtd_identifier: dtd,
            char_max_length: char_max,
            numeric_precision: num_prec,
            numeric_scale: num_scale,
            datetime_precision: dt_prec,
            enum_values,
            description_en: doc_override.cloned().unwrap_or(auto_en),
            description_vi: doc_override.cloned().unwrap_or(auto_vi),
            format_hint_en: fmt_en,
            format_hint_vi: fmt_vi,
            example: ex_override.cloned().unwrap_or(auto_ex),
        });
    }

    Ok(RoutineMetadata {
        schema: schema.to_string(),
        name: name.to_string(),
        routine_type: rtype_upper,
        comment,
        params,
        return_type,
    })
}

/// Parses `@param <name> <desc>` and `@example <name> <val>` from routine comments & body.
#[must_use]
pub fn parse_doc_annotations(
    comment: &str,
    ddl: &str,
) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut docs = HashMap::new();
    let mut examples = HashMap::new();

    for source in [comment, ddl] {
        for line in source.lines() {
            let trimmed = line
                .trim()
                .trim_start_matches("/*")
                .trim_start_matches('*')
                .trim_start_matches("--")
                .trim_end_matches("*/")
                .trim();

            if let Some(rest) = trimmed.strip_prefix("@param") {
                let mut parts = rest.trim().splitn(2, char::is_whitespace);
                if let (Some(name), Some(desc)) = (parts.next(), parts.next()) {
                    let key = name.trim_start_matches('@').to_ascii_lowercase();
                    docs.entry(key).or_insert_with(|| desc.trim().to_string());
                }
            } else if let Some(rest) = trimmed.strip_prefix("@example") {
                let mut parts = rest.trim().splitn(2, char::is_whitespace);
                if let (Some(name), Some(ex)) = (parts.next(), parts.next()) {
                    let key = name.trim_start_matches('@').to_ascii_lowercase();
                    examples.entry(key).or_insert_with(|| ex.trim().to_string());
                }
            }
        }
    }

    (docs, examples)
}

/// Extracts allowed values from `enum('a','b')` or `set('x','y')`.
#[must_use]
pub fn extract_enum_set_values(dtd: &str) -> Vec<String> {
    let lower = dtd.to_ascii_lowercase();
    if !(lower.starts_with("enum(") || lower.starts_with("set(")) {
        return Vec::new();
    }
    let Some(open) = dtd.find('(') else {
        return Vec::new();
    };
    let Some(close) = dtd.rfind(')') else {
        return Vec::new();
    };
    if close <= open {
        return Vec::new();
    }
    let inner = &dtd[open + 1..close];
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quote = false;
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if in_quote && chars.peek() == Some(&'\'') {
                current.push('\'');
                chars.next();
            } else {
                in_quote = !in_quote;
            }
        } else if c == ',' && !in_quote {
            out.push(current.clone());
            current.clear();
        } else if in_quote {
            current.push(c);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Generates EN/VI description, format hint, and default example for any MySQL 8 data type (`P7-T02`).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn describe_mysql_type(
    mode: &str,
    data_type: &str,
    dtd: &str,
    char_max: Option<u64>,
    num_prec: Option<u64>,
    num_scale: Option<u64>,
    dt_prec: Option<u64>,
    enum_values: &[String],
) -> (String, String, String, String, String) {
    let unsigned = dtd.to_ascii_lowercase().contains("unsigned");
    let mode_en = match mode {
        "OUT" => "Output parameter",
        "INOUT" => "Input/Output parameter",
        _ => "Input parameter",
    };
    let mode_vi = match mode {
        "OUT" => "Tham số đầu ra",
        "INOUT" => "Tham số vào/ra",
        _ => "Tham số đầu vào",
    };

    let (type_en, type_vi, fmt_en, fmt_vi, ex) = match data_type {
        "tinyint" if dtd.eq_ignore_ascii_case("tinyint(1)") => (
            "boolean (0 or 1)",
            "boolean (0 hoặc 1)",
            "0 or 1".to_string(),
            "0 hoặc 1".to_string(),
            "1".to_string(),
        ),
        "tinyint" | "smallint" | "mediumint" | "int" | "integer" | "bigint" => {
            let (min_s, max_s) = int_range_str(data_type, unsigned);
            let u_en = if unsigned { "unsigned " } else { "" };
            let u_vi = if unsigned { " không dấu" } else { "" };
            (
                if unsigned {
                    "unsigned integer"
                } else {
                    "integer"
                },
                if unsigned {
                    "số nguyên không dấu"
                } else {
                    "số nguyên"
                },
                format!("{u_en}{data_type}: {min_s} .. {max_s}"),
                format!("Số nguyên{u_vi}: {min_s} .. {max_s}"),
                "42".to_string(),
            )
        }
        "decimal" | "numeric" => {
            let p = num_prec.unwrap_or(10);
            let s = num_scale.unwrap_or(2);
            (
                "fixed-point decimal",
                "số thập phân chính xác",
                format!("Up to {p} digits, {s} decimal places"),
                format!("Tối đa {p} chữ số, {s} chữ số thập phân"),
                "1234.56".to_string(),
            )
        }
        "float" | "double" | "real" => (
            "floating-point number",
            "số thực dấu phẩy động",
            "Decimal number (e.g. 3.14)".to_string(),
            "Số thực (ví dụ 3.14)".to_string(),
            "3.14".to_string(),
        ),
        "char" | "varchar" => {
            let max_c = char_max.unwrap_or(255);
            (
                "text string",
                "chuỗi ký tự",
                format!("Up to {max_c} characters"),
                format!("Tối đa {max_c} ký tự"),
                "abc".to_string(),
            )
        }
        "tinytext" | "text" | "mediumtext" | "longtext" => (
            "long text",
            "văn bản dài",
            "UTF-8 text".to_string(),
            "Văn bản UTF-8".to_string(),
            "sample text".to_string(),
        ),
        "date" => (
            "date",
            "ngày",
            "YYYY-MM-DD".to_string(),
            "YYYY-MM-DD".to_string(),
            "2026-12-25".to_string(),
        ),
        "datetime" | "timestamp" => {
            let fsp = dt_prec.unwrap_or(0);
            let fmt = if fsp > 0 {
                format!("YYYY-MM-DD hh:mm:ss.{}", "f".repeat(fsp as usize))
            } else {
                "YYYY-MM-DD hh:mm:ss".to_string()
            };
            (
                "date and time",
                "ngày giờ",
                fmt.clone(),
                fmt,
                "2026-12-25 12:00:00".to_string(),
            )
        }
        "time" => (
            "time of day",
            "thời gian",
            "hh:mm:ss".to_string(),
            "hh:mm:ss".to_string(),
            "12:30:00".to_string(),
        ),
        "year" => (
            "4-digit year",
            "năm 4 chữ số",
            "1901 .. 2155".to_string(),
            "1901 .. 2155".to_string(),
            "2026".to_string(),
        ),
        "enum" | "set" => {
            let list = enum_values.join(", ");
            (
                if data_type == "enum" {
                    "enum value"
                } else {
                    "set values"
                },
                if data_type == "enum" {
                    "giá trị enum"
                } else {
                    "tập giá trị set"
                },
                format!("Allowed: {list}"),
                format!("Giá trị hợp lệ: {list}"),
                enum_values.first().cloned().unwrap_or_default(),
            )
        }
        "json" => (
            "JSON document",
            "tài liệu JSON",
            "Valid JSON object or array".to_string(),
            "Chuỗi JSON hợp lệ".to_string(),
            "{\"key\": \"value\"}".to_string(),
        ),
        "bit" => (
            "bit field",
            "trường bit",
            "Binary or integer value".to_string(),
            "Giá trị bit hoặc số nguyên".to_string(),
            "1".to_string(),
        ),
        "binary" | "varbinary" | "tinyblob" | "blob" | "mediumblob" | "longblob" => (
            "binary bytes (hex)",
            "dữ liệu nhị phân (hex)",
            "Hex literal 0x...".to_string(),
            "Chuỗi hex 0x...".to_string(),
            "0x48656C6C6F".to_string(),
        ),
        _ => (
            data_type,
            data_type,
            dtd.to_string(),
            dtd.to_string(),
            String::new(),
        ),
    };

    (
        format!("{mode_en} ({type_en})"),
        format!("{mode_vi} ({type_vi})"),
        fmt_en,
        fmt_vi,
        ex,
    )
}

fn int_range_str(data_type: &str, unsigned: bool) -> (&'static str, &'static str) {
    match (data_type, unsigned) {
        ("tinyint", false) => ("-128", "127"),
        ("tinyint", true) => ("0", "255"),
        ("smallint", false) => ("-32768", "32767"),
        ("smallint", true) => ("0", "65535"),
        ("mediumint", false) => ("-8388608", "8388607"),
        ("mediumint", true) => ("0", "16777215"),
        ("bigint", false) => ("-9223372036854775808", "9223372036854775807"),
        ("bigint", true) => ("0", "18446744073709551615"),
        (_, true) => ("0", "4294967295"),
        (_, false) => ("-2147483648", "2147483647"),
    }
}

/// Formats a safe SQL argument literal for a routine parameter.
#[must_use]
pub fn format_routine_arg_literal(arg: &RoutineArgInput) -> String {
    if arg.is_null {
        return "NULL".to_string();
    }
    let val = arg.value.as_deref().unwrap_or("");
    let dt = arg.data_type.to_ascii_lowercase();
    if matches!(
        dt.as_str(),
        "tinyint"
            | "smallint"
            | "mediumint"
            | "int"
            | "integer"
            | "bigint"
            | "decimal"
            | "numeric"
            | "float"
            | "double"
            | "real"
            | "year"
            | "bit"
    ) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if matches!(
        dt.as_str(),
        "binary" | "varbinary" | "tinyblob" | "blob" | "mediumblob" | "longblob"
    ) {
        let hex = val
            .trim()
            .strip_prefix("0x")
            .or_else(|| val.trim().strip_prefix("0X"));
        if let Some(h) = hex {
            return format!("X'{h}'");
        }
    }
    quote_string(val)
}

/// Builds the full executable SQL script for invoking a stored procedure or function (`P7-T04`).
#[must_use]
pub fn build_routine_invocation_sql(
    schema: &str,
    name: &str,
    routine_type: &str,
    args: &[RoutineArgInput],
) -> String {
    let target = quote_qualified(schema, name);
    if routine_type.eq_ignore_ascii_case("FUNCTION") {
        let arg_sql: Vec<String> = args.iter().map(format_routine_arg_literal).collect();
        return format!("SELECT {target}({}) AS `result`;", arg_sql.join(", "));
    }

    let mut script = String::new();
    let mut call_args = Vec::with_capacity(args.len());
    let mut out_selects = Vec::new();

    for (idx, arg) in args.iter().enumerate() {
        let mode = arg.mode.to_ascii_uppercase();
        if mode == "OUT" {
            let var = format!("@qf_out_{idx}");
            call_args.push(var.clone());
            out_selects.push(format!("{var} AS {}", quote_ident(&arg.name)));
        } else if mode == "INOUT" {
            let var = format!("@qf_out_{idx}");
            let lit = format_routine_arg_literal(arg);
            script.push_str(&format!("SET {var} = {lit};\n"));
            call_args.push(var.clone());
            out_selects.push(format!("{var} AS {}", quote_ident(&arg.name)));
        } else {
            call_args.push(format_routine_arg_literal(arg));
        }
    }

    script.push_str(&format!("CALL {target}({});", call_args.join(", ")));
    if !out_selects.is_empty() {
        script.push_str(&format!("\nSELECT {};", out_selects.join(", ")));
    }
    script
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_all_mysql8_types_and_parses_doc_annotations() {
        let (docs, ex) = parse_doc_annotations(
            "@param customer_id ID khách hàng",
            "/* @example customer_id 42 */",
        );
        assert_eq!(
            docs.get("customer_id").map(String::as_str),
            Some("ID khách hàng")
        );
        assert_eq!(ex.get("customer_id").map(String::as_str), Some("42"));

        assert_eq!(
            extract_enum_set_values("enum('pending','paid','don''t')"),
            vec!["pending", "paid", "don't"]
        );

        for (dt, dtd) in [
            ("tinyint", "tinyint(1)"),
            ("bigint", "bigint unsigned"),
            ("decimal", "decimal(10,2)"),
            ("varchar", "varchar(120)"),
            ("date", "date"),
            ("datetime", "datetime(6)"),
            ("time", "time"),
            ("year", "year"),
            ("enum", "enum('a','b')"),
            ("json", "json"),
            ("blob", "blob"),
        ] {
            let (en, vi, _, _, example) = describe_mysql_type(
                "IN",
                dt,
                dtd,
                Some(120),
                Some(10),
                Some(2),
                Some(6),
                &["a".into(), "b".into()],
            );
            assert!(!en.is_empty() && !vi.is_empty());
            assert!(!example.is_empty(), "missing example for {dt}");
        }
    }

    #[test]
    fn builds_safe_procedure_and_function_invocation_sql() {
        let proc_sql = build_routine_invocation_sql(
            "qf_test",
            "sp_customer_orders",
            "PROCEDURE",
            &[
                RoutineArgInput {
                    name: "p_customer_id".into(),
                    mode: "IN".into(),
                    value: Some("1".into()),
                    is_null: false,
                    data_type: "bigint".into(),
                },
                RoutineArgInput {
                    name: "p_order_count".into(),
                    mode: "OUT".into(),
                    value: None,
                    is_null: true,
                    data_type: "int".into(),
                },
                RoutineArgInput {
                    name: "p_min_total".into(),
                    mode: "INOUT".into(),
                    value: Some("10.50".into()),
                    is_null: false,
                    data_type: "decimal".into(),
                },
            ],
        );
        assert!(proc_sql.contains("SET @qf_out_2 = 10.50;"));
        assert!(proc_sql.contains("CALL `qf_test`.`sp_customer_orders`(1, @qf_out_1, @qf_out_2);"));
        assert!(
            proc_sql.contains("SELECT @qf_out_1 AS `p_order_count`, @qf_out_2 AS `p_min_total`;")
        );

        let fn_sql = build_routine_invocation_sql(
            "qf_test",
            "fn_calc",
            "FUNCTION",
            &[RoutineArgInput {
                name: "x".into(),
                mode: "IN".into(),
                value: Some("O'Reilly".into()),
                is_null: false,
                data_type: "varchar".into(),
            }],
        );
        assert_eq!(
            fn_sql,
            "SELECT `qf_test`.`fn_calc`('O\\'Reilly') AS `result`;"
        );
    }
}
