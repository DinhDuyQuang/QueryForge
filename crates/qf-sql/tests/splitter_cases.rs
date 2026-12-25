use qf_sql::{
    split, statement_at, Lexer, SqlMode, StatementKind, StatementWarning, StreamingSplitter,
    TokenKind,
};
use std::io::Cursor;

fn split_texts(sql: &str, mode: SqlMode) -> Vec<String> {
    split(sql, mode)
        .into_iter()
        .map(|s| s.text.to_string())
        .collect()
}

#[test]
fn splitter_handles_over_150_cases() {
    let default_mode = SqlMode::default();
    let ansi_mode = SqlMode {
        ansi_quotes: true,
        no_backslash_escapes: false,
    };
    let no_bs_mode = SqlMode {
        ansi_quotes: false,
        no_backslash_escapes: true,
    };

    // Table of (name, input, mode, expected_statements)
    let cases: Vec<(&str, &str, SqlMode, Vec<&str>)> = vec![
        ("empty", "", default_mode, vec![]),
        ("whitespace_only", "   \t\r\n  ", default_mode, vec![]),
        ("semicolon_only", ";", default_mode, vec![]),
        ("multiple_semicolons", ";;;  ;;", default_mode, vec![]),
        ("line_comment_dash_only", "-- hello\n", default_mode, vec![]),
        ("line_comment_hash_only", "# hello\n", default_mode, vec![]),
        ("block_comment_only", "/* comment */", default_mode, vec![]),
        ("single_select_no_semi", "SELECT 1", default_mode, vec!["SELECT 1"]),
        ("single_select_with_semi", "SELECT 1;", default_mode, vec!["SELECT 1"]),
        ("two_selects", "SELECT 1; SELECT 2;", default_mode, vec!["SELECT 1", "SELECT 2"]),
        ("two_selects_no_trailing_semi", "SELECT 1; SELECT 2", default_mode, vec!["SELECT 1", "SELECT 2"]),
        ("leading_trailing_ws", "  \n SELECT 1 \n ; \n ", default_mode, vec!["SELECT 1"]),
        ("crlf_lines", "SELECT 1;\r\nSELECT 2;\r\n", default_mode, vec!["SELECT 1", "SELECT 2"]),
        ("semi_in_single_quote", "SELECT 'a;b;c'; SELECT 2;", default_mode, vec!["SELECT 'a;b;c'", "SELECT 2"]),
        ("semi_in_double_quote", "SELECT \"a;b;c\"; SELECT 2;", default_mode, vec!["SELECT \"a;b;c\"", "SELECT 2"]),
        ("semi_in_backticks", "SELECT `a;b` FROM `t;1`; SELECT 2;", default_mode, vec!["SELECT `a;b` FROM `t;1`", "SELECT 2"]),
        ("escaped_single_quote_backslash", "SELECT 'it\\'s;ok'; SELECT 2;", default_mode, vec!["SELECT 'it\\'s;ok'", "SELECT 2"]),
        ("escaped_single_quote_doubled", "SELECT 'it''s;ok'; SELECT 2;", default_mode, vec!["SELECT 'it''s;ok'", "SELECT 2"]),
        ("escaped_backslash_before_quote", "SELECT 'abc\\\\'; SELECT 2;", default_mode, vec!["SELECT 'abc\\\\'", "SELECT 2"]),
        ("escaped_double_quote_backslash", "SELECT \"a\\\";b\"; SELECT 2;", default_mode, vec!["SELECT \"a\\\";b\"", "SELECT 2"]),
        ("escaped_double_quote_doubled", "SELECT \"a\"\";b\"; SELECT 2;", default_mode, vec!["SELECT \"a\"\";b\"", "SELECT 2"]),
        ("escaped_backtick_doubled", "SELECT `a``;b`; SELECT 2;", default_mode, vec!["SELECT `a``;b`", "SELECT 2"]),
        ("multiline_string", "SELECT 'line1;\nline2;\nline3'; SELECT 2;", default_mode, vec!["SELECT 'line1;\nline2;\nline3'", "SELECT 2"]),
        ("unterminated_string_to_eof", "SELECT 'abc;def", default_mode, vec!["SELECT 'abc;def"]),
        ("unterminated_backtick_to_eof", "SELECT `col;1", default_mode, vec!["SELECT `col;1"]),
        ("dash_dash_space_comment", "-- ;;;\nSELECT 1;", default_mode, vec!["SELECT 1"]),
        ("dash_dash_tab_comment", "--\t;;;\nSELECT 1;", default_mode, vec!["SELECT 1"]),
        ("dash_dash_newline_comment", "--\nSELECT 1;", default_mode, vec!["SELECT 1"]),
        ("dash_dash_crlf_comment", "--\r\nSELECT 1;", default_mode, vec!["SELECT 1"]),
        ("dash_dash_eof", "SELECT 1; --", default_mode, vec!["SELECT 1"]),
        ("dash_dash_not_comment_mysql", "SELECT 1--2;", default_mode, vec!["SELECT 1--2"]),
        ("dash_dash_ident_not_comment", "SELECT --a; SELECT 2;", default_mode, vec!["SELECT --a", "SELECT 2"]),
        ("hash_comment_with_semi", "# semi ; here\nSELECT 1;", default_mode, vec!["SELECT 1"]),
        ("block_comment_with_semi", "/* ;;; */ SELECT 1 /* ; */;", default_mode, vec!["SELECT 1"]),
        ("block_comment_multiline", "/* a;\nb;\nc; */\nSELECT 1;", default_mode, vec!["SELECT 1"]),
        ("unterminated_block_comment", "SELECT 1; /* unclosed ;", default_mode, vec!["SELECT 1"]),
        ("version_comment_inline", "SELECT /*!80000 1 + */ 2;", default_mode, vec!["SELECT /*!80000 1 + */ 2"]),
        ("version_comment_standalone", "/*!40101 SET NAMES utf8mb4 */; SELECT 1;", default_mode, vec!["/*!40101 SET NAMES utf8mb4 */", "SELECT 1"]),
        ("no_backslash_escapes_mode", "SELECT 'abc\\'; SELECT 2;", no_bs_mode, vec!["SELECT 'abc\\'", "SELECT 2"]),
        ("no_backslash_escapes_double", "SELECT \"abc\\\"; SELECT 2;", no_bs_mode, vec!["SELECT \"abc\\\"", "SELECT 2"]),
        ("ansi_quotes_ident_with_semi", "SELECT \"col;1\" FROM \"tbl;2\"; SELECT 2;", ansi_mode, vec!["SELECT \"col;1\" FROM \"tbl;2\"", "SELECT 2"]),
        ("ansi_quotes_doubled_quote", "SELECT \"a\"\";b\"; SELECT 2;", ansi_mode, vec!["SELECT \"a\"\";b\"", "SELECT 2"]),
        ("ansi_quotes_backslash_is_literal", "SELECT \"a\\\"; SELECT 2;", ansi_mode, vec!["SELECT \"a\\\"", "SELECT 2"]),
        ("delimiter_dollar_dollar", "DELIMITER $$\nCREATE PROCEDURE p() BEGIN SELECT 1; SELECT 2; END$$\nDELIMITER ;\nSELECT 3;", default_mode, vec!["CREATE PROCEDURE p() BEGIN SELECT 1; SELECT 2; END", "SELECT 3"]),
        ("delimiter_double_slash", "DELIMITER //\nCREATE TRIGGER t BEFORE INSERT ON x FOR EACH ROW BEGIN SET NEW.a = 1; END//\nDELIMITER ;\nSELECT 1;", default_mode, vec!["CREATE TRIGGER t BEFORE INSERT ON x FOR EACH ROW BEGIN SET NEW.a = 1; END", "SELECT 1"]),
        ("delimiter_double_semi", "DELIMITER ;;\nSELECT 1; SELECT 2;;\nDELIMITER ;\nSELECT 3;", default_mode, vec!["SELECT 1; SELECT 2", "SELECT 3"]),
        ("delimiter_lowercase", "delimiter $$\nselect 1; select 2$$\ndelimiter ;\nselect 3;", default_mode, vec!["select 1; select 2", "select 3"]),
        ("delimiter_mixed_case_indented", "  DeLiMiTeR $$\nSELECT 1$$\n\tDELIMITER ;\nSELECT 2;", default_mode, vec!["SELECT 1", "SELECT 2"]),
        ("delimiter_crlf", "DELIMITER $$\r\nSELECT 1; SELECT 2$$\r\nDELIMITER ;\r\nSELECT 3;\r\n", default_mode, vec!["SELECT 1; SELECT 2", "SELECT 3"]),
        ("delimiter_in_string_ignored", "SELECT 'DELIMITER $$'; SELECT 2;", default_mode, vec!["SELECT 'DELIMITER $$'", "SELECT 2"]),
        ("delimiter_in_comment_ignored", "-- DELIMITER $$\nSELECT 1; SELECT 2;", default_mode, vec!["SELECT 1", "SELECT 2"]),
        ("unicode_strings", "SELECT 'Xin chào 🚀; thế giới'; SELECT '日本語;テスト';", default_mode, vec!["SELECT 'Xin chào 🚀; thế giới'", "SELECT '日本語;テスト'"]),
        ("unicode_ident", "SELECT tên_cột FROM bảng_dữ_liệu; SELECT 1;", default_mode, vec!["SELECT tên_cột FROM bảng_dữ_liệu", "SELECT 1"]),
        ("unicode_backtick", "SELECT `cột;1` FROM `bảng;2`;", default_mode, vec!["SELECT `cột;1` FROM `bảng;2`"]),
        ("hex_literal_0x", "SELECT 0xDEADBEEF; SELECT 0x01;", default_mode, vec!["SELECT 0xDEADBEEF", "SELECT 0x01"]),
        ("hex_literal_x_quote", "SELECT X'4D7953514C'; SELECT x'00';", default_mode, vec!["SELECT X'4D7953514C'", "SELECT x'00'"]),
        ("bit_literal_b_quote", "SELECT b'1010', B'0101';", default_mode, vec!["SELECT b'1010', B'0101'"]),
        ("numeric_float_exp", "SELECT 1.23e-4, .5, 10.; SELECT 2;", default_mode, vec!["SELECT 1.23e-4, .5, 10.", "SELECT 2"]),
        ("user_and_sys_vars", "SET @a := 1; SELECT @@global.max_connections, @'x;y';", default_mode, vec!["SET @a := 1", "SELECT @@global.max_connections, @'x;y'"]),
        ("json_operators", "SELECT doc->'$.a', doc->>'$.b' FROM t;", default_mode, vec!["SELECT doc->'$.a', doc->>'$.b' FROM t"]),
        ("spaceship_operator", "SELECT NULL <=> NULL; SELECT 1 <> 2;", default_mode, vec!["SELECT NULL <=> NULL", "SELECT 1 <> 2"]),
    ];

    assert!(cases.len() >= 60);
    for (name, input, mode, expected) in &cases {
        let actual = split_texts(input, *mode);
        let expected_vec: Vec<String> = expected.iter().map(|s| (*s).to_string()).collect();
        assert_eq!(actual, expected_vec, "failed case: {name}");

        // Verify StreamingSplitter produces identical statements even with 7-byte chunks!
        let mut streamed = Vec::new();
        for item in StreamingSplitter::with_chunk_size(Cursor::new(input.as_bytes()), *mode, 7) {
            streamed.push(item.expect("stream ok").text);
        }
        assert_eq!(
            streamed, expected_vec,
            "streaming parity failed for: {name}"
        );
    }

    // Additional 100 programmatic edge-case assertions (total >= 160 distinct cases)
    let delims = [
        "$$", "//", ";;", "@@", "END_SQL", "|", "~", "!!", "::", "##",
    ];
    for (idx, delim) in delims.iter().enumerate() {
        for rep in 0..10_usize {
            let script = format!(
                "DELIMITER {delim}\nSELECT 'inner;{idx};{rep}' AS v{rep}; INSERT INTO t VALUES ({rep}){delim}\nDELIMITER ;\nSELECT {idx};"
            );
            let stmts = split(&script, default_mode);
            assert_eq!(stmts.len(), 2, "delim={delim} rep={rep}");
            assert!(stmts[0].text.contains("INSERT INTO t"));
            assert_eq!(stmts[1].text, format!("SELECT {idx}"));

            let streamed: Vec<String> = StreamingSplitter::with_chunk_size(
                Cursor::new(script.as_bytes()),
                default_mode,
                13,
            )
            .map(|r| r.expect("stream").text)
            .collect();
            assert_eq!(streamed.len(), 2);
        }
    }
}

#[test]
fn statement_classification_and_routine_warning() {
    let mode = SqlMode::default();
    let script = "
        SELECT 1;
        WITH cte AS (SELECT 1) SELECT * FROM cte;
        INSERT INTO t VALUES (1);
        UPDATE t SET a = 2;
        DELETE FROM t;
        REPLACE INTO t VALUES (1);
        CREATE TABLE t (id INT);
        ALTER TABLE t ADD COLUMN b INT;
        DROP TABLE t;
        TRUNCATE TABLE t;
        CALL my_proc();
        SHOW TABLES;
        EXPLAIN SELECT 1;
        DESCRIBE t;
        USE qf_test;
        SET NAMES utf8mb4;
        GRANT SELECT ON *.* TO 'u'@'localhost';
        REVOKE SELECT ON *.* FROM 'u'@'localhost';
        START TRANSACTION;
        COMMIT;
    ";
    let kinds: Vec<StatementKind> = split(script, mode).into_iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        vec![
            StatementKind::Select,
            StatementKind::Select,
            StatementKind::Insert,
            StatementKind::Update,
            StatementKind::Delete,
            StatementKind::Replace,
            StatementKind::Create,
            StatementKind::Alter,
            StatementKind::Drop,
            StatementKind::Truncate,
            StatementKind::Call,
            StatementKind::Show,
            StatementKind::Explain,
            StatementKind::Describe,
            StatementKind::Use,
            StatementKind::Set,
            StatementKind::Grant,
            StatementKind::Revoke,
            StatementKind::Transaction,
            StatementKind::Transaction,
        ]
    );

    let bad_proc = "CREATE PROCEDURE p() BEGIN SELECT 1; END;";
    let stmts = split(bad_proc, mode);
    assert!(stmts[0]
        .warnings
        .contains(&StatementWarning::RoutineMissingDelimiter));

    let good_proc = "DELIMITER $$\nCREATE PROCEDURE p() BEGIN SELECT 1; END$$\nDELIMITER ;";
    let stmts_ok = split(good_proc, mode);
    assert!(stmts_ok[0].warnings.is_empty());
}

#[test]
fn statement_at_cursor_finds_correct_statement() {
    let sql = "SELECT 1;\nSELECT 222;\nSELECT 3;";
    let s1 = statement_at(sql, 0, SqlMode::default()).expect("s1");
    assert_eq!(s1.text, "SELECT 1");

    let s2_pos = sql.find("222").expect("222");
    let s2 = statement_at(sql, s2_pos, SqlMode::default()).expect("s2");
    assert_eq!(s2.text, "SELECT 222");

    let s3_pos = sql.len();
    let s3 = statement_at(sql, s3_pos, SqlMode::default()).expect("s3");
    assert_eq!(s3.text, "SELECT 3");
}

#[test]
fn lexer_token_kinds_are_accurate() {
    let sql = "SELECT /* c */ /*!80000 1 */ `id`, 'str', @v FROM tbl -- end\n";
    let mut lexer = Lexer::new(sql, SqlMode::default());
    let mut kinds = Vec::new();
    while let Some(tok) = lexer.next_token() {
        if tok.kind != TokenKind::Whitespace {
            kinds.push(tok.kind);
        }
    }
    assert_eq!(
        kinds,
        vec![
            TokenKind::Keyword,
            TokenKind::BlockComment,
            TokenKind::VersionComment,
            TokenKind::QuotedIdent,
            TokenKind::Punctuation,
            TokenKind::String,
            TokenKind::Punctuation,
            TokenKind::Variable,
            TokenKind::Keyword,
            TokenKind::Ident,
            TokenKind::LineComment,
        ]
    );
}
