//! 结构化诊断与 JSON 错误协议。

use gmk3::i18n::diagnostic_message;
use gmk3::lang::Lang;
use gmk3::monkey::GeoKind;
use gmk3::monkey::gmk::{DiagKind, Diagnostic, HeaderError};

use crate::json::Json;

pub fn diag_code_params(kind: &DiagKind) -> (&'static str, Json) {
    let none = || Json::Obj(Vec::new());
    let s = |k: &'static str, v: &str| Json::Obj(vec![(k, Json::Str(v.to_owned()))]);
    match kind {
        DiagKind::MissingColon => ("missing_colon", none()),
        DiagKind::UnknownMethod(name) => ("unknown_method", s("name", name)),
        DiagKind::OutputNameCount { method, outs, got } => (
            "output_name_count",
            Json::Obj(vec![
                ("method", Json::str(method)),
                ("expected", Json::Num(*outs as f64)),
                ("got", Json::Num(*got as f64)),
            ]),
        ),
        DiagKind::IllegalName(name) => ("illegal_name", s("name", name)),
        DiagKind::ReservedName(name) => ("reserved_name", s("name", name)),
        DiagKind::DuplicateDef(name) => ("duplicate_def", s("name", name)),
        DiagKind::DuplicateName(name) => ("duplicate_name", s("name", name)),
        DiagKind::ArgCount { method, need, got } => (
            "arg_count",
            Json::Obj(vec![
                ("method", Json::str(method)),
                ("expected", Json::Num(*need as f64)),
                ("got", Json::Num(*got as f64)),
            ]),
        ),
        DiagKind::NeedReal(token) => ("need_real", s("token", token)),
        DiagKind::TypeMismatch {
            method,
            need,
            arg,
            got,
        } => (
            "type_mismatch",
            Json::Obj(vec![
                ("method", Json::str(method)),
                ("expected", Json::str(kind_code(*need))),
                ("arg", Json::str(arg)),
                ("got", Json::str(kind_code(*got))),
            ]),
        ),
        DiagKind::UnknownName(name) => ("unknown_name", s("name", name)),
        DiagKind::UnterminatedBlockComment => ("unterminated_block_comment", none()),
        DiagKind::MalformedSectionHeader(err) => (
            "malformed_section_header",
            match err {
                HeaderError::Unclosed => Json::Obj(vec![("detail", Json::str("unclosed"))]),
                HeaderError::GeometryArguments => {
                    Json::Obj(vec![("detail", Json::str("geometry_arguments"))])
                }
                HeaderError::ViewsArguments => {
                    Json::Obj(vec![("detail", Json::str("views_arguments"))])
                }
                HeaderError::DocumentArguments => {
                    Json::Obj(vec![("detail", Json::str("document_arguments"))])
                }
                HeaderError::Unknown(name) => Json::Obj(vec![
                    ("detail", Json::str("unknown_section")),
                    ("name", Json::str(name)),
                ]),
            },
        ),
        DiagKind::DocumentAfterGeometry => ("document_after_geometry", none()),
        DiagKind::DuplicateDocument => ("duplicate_document", none()),
        DiagKind::DuplicateViewsSection => ("duplicate_views_section", none()),
        DiagKind::ViewsBeforeGeometry => ("views_before_geometry", none()),
        DiagKind::CodeOutsideGeometry => ("code_outside_geometry", none()),
        DiagKind::MissingGeometrySection => ("missing_geometry_section", none()),
        DiagKind::IllegalGeometryName(name) => ("illegal_geometry_name", s("name", name)),
        DiagKind::DuplicateGeometry(name) => ("duplicate_geometry", s("name", name)),
        DiagKind::UnknownGeometry(name) => ("unknown_geometry", s("name", name)),
        DiagKind::InvalidViewMode(value) => ("invalid_view_mode", s("value", value)),
        DiagKind::InvalidActiveView(value) => ("invalid_active_view", s("value", value)),
        DiagKind::InvalidExportSetting(value) => ("invalid_export_setting", s("value", value)),
    }
}

pub fn kind_code(kind: GeoKind) -> &'static str {
    kind.code()
}

pub fn diagnostic_json(file: &str, d: &Diagnostic, lang: Lang) -> Json {
    let (code, params) = diag_code_params(&d.kind);
    Json::Obj(vec![
        ("file", Json::str(file)),
        ("line", Json::Num(d.line as f64)),
        ("column", Json::Num(d.col as f64)),
        ("severity", Json::str("error")),
        ("code", Json::str(code)),
        ("message", Json::str(diagnostic_message(lang, d))),
        ("params", params),
    ])
}

pub fn error_envelope(diagnostics: Vec<Json>) -> Json {
    Json::Obj(vec![
        ("schema", Json::str("gmk3.error.v1")),
        ("diagnostics", Json::Arr(diagnostics)),
    ])
}

pub fn generic_diagnostic(file: &str, code: &str, message: &str, params: Json) -> Json {
    Json::Obj(vec![
        ("file", Json::str(file)),
        ("line", Json::Num(0.0)),
        ("column", Json::Num(0.0)),
        ("severity", Json::str("error")),
        ("code", Json::str(code)),
        ("message", Json::str(message)),
        ("params", params),
    ])
}

pub fn text_diagnostic(file: &str, d: &Diagnostic, lang: Lang) -> String {
    let (code, _) = diag_code_params(&d.kind);
    format!(
        "{file}:{}:{}: error: {} [{code}]",
        d.line,
        d.col,
        diagnostic_message(lang, d)
    )
}
