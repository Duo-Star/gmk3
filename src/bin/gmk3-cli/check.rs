//! `gmk3-cli check`：解析/语义诊断检查。

use gmk3::document::Document;
use gmk3::lang::Lang;

use crate::diag::{diagnostic_json, error_envelope, generic_diagnostic, text_diagnostic};
use crate::json::Json;
use crate::util::{read_input, stdout_line};

pub struct CheckOptions {
    pub files: Vec<String>,
    pub json: bool,
    pub lang: Lang,
}

pub fn run(opts: CheckOptions) -> i32 {
    if opts.files.is_empty() {
        eprintln!("gmk3-cli check: missing input file");
        return 2;
    }
    let mut diagnostics_json = Vec::new();
    let mut text_errors = Vec::new();
    let mut content_failed = false;
    let mut io_failed = false;

    for file in &opts.files {
        let display = if file == "-" {
            "<stdin>"
        } else {
            file.as_str()
        };
        let text = match read_input(file) {
            Ok(t) => t,
            Err(err) => {
                io_failed = true;
                if opts.json {
                    diagnostics_json.push(generic_diagnostic(
                        display,
                        "io_error",
                        &err.to_string(),
                        Json::Obj(Vec::new()),
                    ));
                } else {
                    eprintln!("gmk3-cli check: {display}: {err}");
                }
                continue;
            }
        };
        match Document::from_dsl(&text) {
            Ok(_) => {}
            Err(diags) => {
                content_failed = true;
                for d in diags {
                    if opts.json {
                        diagnostics_json.push(diagnostic_json(display, &d, opts.lang));
                    } else {
                        text_errors.push(text_diagnostic(display, &d, opts.lang));
                    }
                }
            }
        }
    }

    if opts.json {
        if diagnostics_json.is_empty() {
            let out = Json::Obj(vec![
                ("schema", Json::str("gmk3.check.v1")),
                ("diagnostics", Json::Arr(Vec::new())),
            ]);
            stdout_line(&out.render(false));
            return 0;
        }
        stdout_line(&error_envelope(diagnostics_json).render(false));
        return if content_failed {
            1
        } else if io_failed {
            2
        } else {
            0
        };
    }

    for line in text_errors {
        eprintln!("{line}");
    }
    if content_failed {
        1
    } else if io_failed {
        2
    } else {
        0
    }
}
