//! 轻量、确定性的 JSON 输出器（CLI 专用，不引入第三方依赖）。

#[derive(Clone, Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

impl Json {
    pub fn str(s: impl Into<String>) -> Self {
        Self::Str(s.into())
    }

    pub fn opt_str(s: Option<&str>) -> Self {
        match s {
            Some(s) => Self::Str(s.to_owned()),
            None => Self::Null,
        }
    }

    pub fn render(&self, pretty: bool) -> String {
        let mut out = String::new();
        self.write(&mut out, pretty, 0);
        out
    }

    fn write(&self, out: &mut String, pretty: bool, indent: usize) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => write_number(out, *n),
            Json::Str(s) => write_string(out, s),
            Json::Arr(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    if pretty {
                        out.push('\n');
                        push_indent(out, indent + 1);
                    }
                    item.write(out, pretty, indent + 1);
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, indent);
                }
                out.push(']');
            }
            Json::Obj(fields) => {
                if fields.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push('{');
                for (i, (key, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    if pretty {
                        out.push('\n');
                        push_indent(out, indent + 1);
                    }
                    write_string(out, key);
                    out.push(':');
                    if pretty {
                        out.push(' ');
                    }
                    value.write(out, pretty, indent + 1);
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, indent);
                }
                out.push('}');
            }
        }
    }
}

fn push_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push_str("  ");
    }
}

fn write_number(out: &mut String, n: f64) {
    if n.is_nan() {
        write_string(out, "NaN");
    } else if n == f64::INFINITY {
        write_string(out, "Infinity");
    } else if n == f64::NEG_INFINITY {
        write_string(out, "-Infinity");
    } else {
        // Rust 的 Debug f64 使用最短往返表示且可输出科学计数法，均为合法 JSON number。
        let mut s = format!("{n:?}");
        if n.is_finite() && n.abs() <= 9_007_199_254_740_992.0 && s.ends_with(".0") {
            s.truncate(s.len() - 2);
        }
        out.push_str(&s);
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_and_non_finite() {
        let v = Json::Obj(vec![
            ("s", Json::str("a\"b\\c\n\t\u{0001}中文")),
            ("ok", Json::Num(3.0)),
            ("half", Json::Num(0.5)),
            ("nan", Json::Num(f64::NAN)),
            ("inf", Json::Num(f64::INFINITY)),
            ("ninf", Json::Num(f64::NEG_INFINITY)),
        ]);
        let out = v.render(false);
        assert!(out.contains("\"ok\":3"));
        assert!(out.contains("\"half\":0.5"));
        assert!(out.contains("\"nan\":\"NaN\""));
        assert!(out.contains("\"inf\":\"Infinity\""));
        assert!(out.contains("\"ninf\":\"-Infinity\""));
        assert!(out.contains("\\\""));
        assert!(out.contains("\\n"));
        assert!(out.contains("\\u0001"));
        assert!(out.contains("中文"));
    }

    #[test]
    fn pretty_rendering_is_valid_shape() {
        let v = Json::Obj(vec![("items", Json::Arr(vec![Json::Num(1.0), Json::Null]))]);
        let out = v.render(true);
        assert!(out.contains('\n'));
        assert!(out.contains("  \"items\": ["));
        assert!(out.contains("null"));
    }
}
