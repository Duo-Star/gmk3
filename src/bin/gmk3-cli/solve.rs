//! `gmk3-cli solve`：输出结构化几何解算数据（gmk3.solve.v1）。

use std::path::PathBuf;

use gmk3::document::Document;
use gmk3::lang::Lang;
use gmk3::monkey::gmk::GMK_VERSION;
use gmk3::monkey::{Arg, GeoKind, GeoObject, Monkey};
use gmk3::pakoo_forest::calc::Complex;
use gmk3::pakoo_forest::geo::Conic;

use crate::diag::{diagnostic_json, error_envelope, generic_diagnostic};
use crate::json::Json;
use crate::util::{read_input, stdout_text, write_output};

pub struct SolveOptions {
    pub input: String,
    pub geometry: Option<String>,
    pub pretty: bool,
    pub output: Option<PathBuf>,
    pub lang: Lang,
}

pub fn run(opts: SolveOptions) -> i32 {
    let display = if opts.input == "-" {
        "<stdin>"
    } else {
        opts.input.as_str()
    };
    let text = match read_input(&opts.input) {
        Ok(t) => t,
        Err(err) => {
            let out = error_envelope(vec![generic_diagnostic(
                display,
                "io_error",
                &err.to_string(),
                Json::Obj(Vec::new()),
            )]);
            stdout_text(&format!("{}\n", out.render(false)));
            return 2;
        }
    };
    let doc = match Document::from_dsl(&text) {
        Ok(d) => d,
        Err(diags) => {
            let items = diags
                .iter()
                .map(|d| diagnostic_json(display, d, opts.lang))
                .collect();
            println!("{}", error_envelope(items).render(false));
            return 1;
        }
    };

    let geometries: Vec<_> = if let Some(ref want) = opts.geometry {
        match doc.geometry(want) {
            Some(g) => vec![g],
            None => {
                let out = error_envelope(vec![generic_diagnostic(
                    display,
                    "unknown_geometry",
                    &format!("geometry \"{want}\" not found"),
                    Json::Obj(vec![("name", Json::str(want))]),
                )]);
                stdout_text(&format!("{}\n", out.render(false)));
                return 1;
            }
        }
    } else {
        doc.geometries().iter().collect()
    };

    let active_name = doc.active_geometry_name();
    let geo_values: Vec<Json> = geometries
        .iter()
        .map(|g| {
            let mut monkey = g.monkey.clone();
            monkey.solve();
            Json::Obj(vec![
                ("name", Json::str(&g.name)),
                ("active", Json::Bool(g.name == active_name)),
                ("objects", Json::Arr(objects_json(&monkey))),
                ("views", Json::Arr(views_json(g))),
            ])
        })
        .collect();

    let out = Json::Obj(vec![
        ("schema", Json::str("gmk3.solve.v1")),
        (
            "generator",
            Json::Obj(vec![
                ("name", Json::str("gmk3")),
                ("version", Json::str(env!("CARGO_PKG_VERSION"))),
                ("dsl_version", Json::str(GMK_VERSION)),
            ]),
        ),
        ("source", Json::Obj(vec![("path", Json::str(display))])),
        (
            "document",
            Json::Obj(vec![
                ("title", Json::str(&doc.title)),
                ("subtitle", Json::str(&doc.subtitle)),
                ("content", Json::str(&doc.content)),
                ("active_geometry", Json::str(active_name)),
            ]),
        ),
        ("geometries", Json::Arr(geo_values)),
    ]);

    let mut text = out.render(opts.pretty);
    text.push('\n');
    if let Some(path) = &opts.output {
        if let Err(err) = write_output(path, text.as_bytes()) {
            eprintln!("gmk3-cli solve: {err}");
            return 2;
        }
    } else {
        let _ = stdout_text(&text);
    }
    0
}

fn objects_json(monkey: &Monkey) -> Vec<Json> {
    let mut out = Vec::with_capacity(monkey.len());
    for stmt in monkey.stmts() {
        let def = stmt.method.def();
        let out_kind = def.outs[stmt.out_index as usize];
        let args = stmt
            .args
            .iter()
            .map(|arg| match arg {
                Arg::Lit(x) => {
                    Json::Obj(vec![("kind", Json::str("lit")), ("value", Json::Num(*x))])
                }
                Arg::Id(id) => Json::Obj(vec![
                    ("kind", Json::str("ref")),
                    ("name", Json::str(monkey.name_of(*id))),
                ]),
                Arg::Time => Json::Obj(vec![("kind", Json::str("time"))]),
            })
            .collect();
        let deps: Vec<Json> = monkey
            .dependencies_of(stmt.id)
            .into_iter()
            .map(|id| Json::str(monkey.name_of(id)))
            .collect();
        let style = &stmt.style;
        let notes = stmt.notes.as_deref();
        let value = monkey
            .value_of(stmt.id)
            .map(value_json)
            .unwrap_or(Json::Null);
        out.push(Json::Obj(vec![
            ("name", Json::str(&stmt.name)),
            ("kind", Json::str(kind_name(out_kind))),
            ("type_code", Json::str(out_kind.code())),
            ("method", Json::str(def.name)),
            ("output_index", Json::Num(stmt.out_index as f64)),
            ("args", Json::Arr(args)),
            ("dependencies", Json::Arr(deps)),
            (
                "style",
                Json::Obj(vec![
                    ("color", Json::str(style.color.token())),
                    ("width", Json::Num(f64::from(style.width))),
                    ("shape", Json::str(style.shape.token())),
                    ("visible", Json::Bool(style.visible)),
                    ("label_visible", Json::Bool(style.label_visible)),
                    (
                        "draggable",
                        match style.draggable {
                            Some(b) => Json::Bool(b),
                            None => Json::Null,
                        },
                    ),
                ]),
            ),
            (
                "notes",
                Json::Obj(vec![
                    (
                        "above",
                        Json::opt_str(notes.and_then(|n| n.above.as_deref())),
                    ),
                    (
                        "inline",
                        Json::opt_str(notes.and_then(|n| n.inline.as_deref())),
                    ),
                ]),
            ),
            ("value", value),
        ]));
    }
    out
}

fn views_json(g: &gmk3::document::Geometry) -> Vec<Json> {
    g.views
        .views
        .iter()
        .enumerate()
        .map(|(i, view)| {
            let kind = match view.kind {
                gmk3::view::model::ViewKind::Projective => "projective",
                gmk3::view::model::ViewKind::Compact => "compact",
                gmk3::view::model::ViewKind::Complex => "complex",
                gmk3::view::model::ViewKind::ComplexInfiniteA => "complex_infinite_a",
            };
            let export = Json::Obj(vec![
                (
                    "canvas",
                    match view.export.canvas {
                        Some(c) => Json::Obj(vec![
                            ("width_px", Json::Num(c.width_px as f64)),
                            ("height_px", Json::Num(c.height_px as f64)),
                            ("scale", Json::Num(f64::from(c.pixels_per_point))),
                        ]),
                        None => Json::Null,
                    },
                ),
                (
                    "theme",
                    match view.export.theme {
                        Some(t) => Json::str(t.dsl_name()),
                        None => Json::Null,
                    },
                ),
            ]);
            Json::Obj(vec![
                ("index", Json::Num(i as f64)),
                ("kind", Json::str(kind)),
                ("name", Json::opt_str(view.name.as_deref())),
                ("active", Json::Bool(g.views.active == Some(i))),
                ("export", export),
            ])
        })
        .collect()
}

pub fn kind_name(kind: GeoKind) -> &'static str {
    match kind {
        GeoKind::Dot => "Dot",
        GeoKind::Line => "Line",
        GeoKind::Conic => "Conic",
        GeoKind::Ddot => "Ddot",
        GeoKind::Qdot => "Qdot",
        GeoKind::XLine => "XLine",
        GeoKind::DXLine => "DXLine",
        GeoKind::Tdot => "Tdot",
        GeoKind::TLine => "TLine",
        GeoKind::Tcir => "Tcir",
        GeoKind::Bool => "Bool",
        GeoKind::Float => "Float",
    }
}

fn complex_json(c: Complex) -> Json {
    Json::Arr(vec![Json::Num(c.re), Json::Num(c.im)])
}

fn vec3_json(v: [Complex; 3]) -> Json {
    Json::Arr(v.into_iter().map(complex_json).collect())
}

fn line_coeffs_json(l: gmk3::pakoo_forest::geo::Line) -> Json {
    vec3_json(l.to_array())
}

fn conic_matrix_json(c: Conic) -> Json {
    Json::Arr(
        c.q.m
            .iter()
            .map(|row| Json::Arr(row.iter().map(|x| complex_json(*x)).collect()))
            .collect(),
    )
}

fn finite_complexes(xs: impl IntoIterator<Item = Complex>) -> bool {
    xs.into_iter().all(|c| c.is_finite())
}

fn dots_finite(dots: &[gmk3::pakoo_forest::geo::Dot]) -> bool {
    dots.iter().all(|d| finite_complexes(d.p.v))
}

fn lines_finite(lines: &[gmk3::pakoo_forest::geo::Line]) -> bool {
    lines.iter().all(|l| finite_complexes(l.to_array()))
}

fn conics_finite(conics: &[Conic]) -> bool {
    conics
        .iter()
        .all(|c| finite_complexes(c.q.m.iter().flatten().copied()))
}

fn value_json(obj: &GeoObject) -> Json {
    let kind = kind_name(obj.kind());
    let zero = obj.is_zero();
    let real = obj.is_real();
    let mut fields: Vec<(&'static str, Json)> = vec![
        ("kind", Json::str(kind)),
        ("real", Json::Bool(real)),
        ("zero", Json::Bool(zero)),
    ];
    let finite;
    match obj {
        GeoObject::Dot(d) => {
            finite = finite_complexes(d.p.v);
            fields.push(("homogeneous", vec3_json(d.p.v)));
            fields.push((
                "affine",
                match d.to_affine_f64() {
                    Some((x, y)) => Json::Arr(vec![Json::Num(x), Json::Num(y)]),
                    None => Json::Null,
                },
            ));
        }
        GeoObject::Line(l) => {
            finite = finite_complexes(l.to_array());
            fields.push(("coefficients", line_coeffs_json(*l)));
        }
        GeoObject::Conic(c) => {
            finite = finite_complexes(c.q.m.iter().flatten().copied());
            fields.push(("matrix", conic_matrix_json(*c)));
        }
        GeoObject::Ddot(dd) => {
            let p = dd.p();
            let q = dd.q();
            finite = dots_finite(&[p, q]);
            fields.push((
                "points",
                Json::Arr(vec![vec3_json(p.p.v), vec3_json(q.p.v)]),
            ));
        }
        GeoObject::XLine(xl) => {
            let (a, b) = xl.dissoc();
            finite = lines_finite(&[a, b]);
            fields.push((
                "lines",
                Json::Arr(vec![line_coeffs_json(a), line_coeffs_json(b)]),
            ));
        }
        GeoObject::Qdot(q) => {
            let d1 = q.ddot_1();
            let d2 = q.ddot_2();
            finite = dots_finite(&[d1.p(), d1.q(), d2.p(), d2.q()]);
            fields.push((
                "ddots",
                Json::Arr(vec![
                    Json::Arr(vec![vec3_json(d1.p().p.v), vec3_json(d1.q().p.v)]),
                    Json::Arr(vec![vec3_json(d2.p().p.v), vec3_json(d2.q().p.v)]),
                ]),
            ));
        }
        GeoObject::DXLine(dxl) => {
            let a = dxl.xlm();
            let b = dxl.xln();
            let (a1, a2) = a.dissoc();
            let (b1, b2) = b.dissoc();
            finite = lines_finite(&[a1, a2, b1, b2]);
            fields.push((
                "xlines",
                Json::Arr(vec![
                    Json::Arr(vec![line_coeffs_json(a1), line_coeffs_json(a2)]),
                    Json::Arr(vec![line_coeffs_json(b1), line_coeffs_json(b2)]),
                ]),
            ));
        }
        GeoObject::Tdot(t) => {
            let dots = t.dots();
            finite = dots_finite(&dots);
            fields.push((
                "points",
                Json::Arr(dots.iter().map(|d| vec3_json(d.p.v)).collect()),
            ));
        }
        GeoObject::TLine(t) => {
            let lines = t.lines();
            finite = lines_finite(&lines);
            fields.push((
                "lines",
                Json::Arr(lines.iter().map(|l| line_coeffs_json(*l)).collect()),
            ));
        }
        GeoObject::Tcir(t) => {
            let conics = t.circles();
            finite = conics_finite(&conics);
            fields.push((
                "conics",
                Json::Arr(conics.iter().map(|c| conic_matrix_json(*c)).collect()),
            ));
        }
        GeoObject::Bool(value) => {
            finite = true;
            fields.push(("value", Json::Bool(*value)));
        }
        GeoObject::Float(value) => {
            finite = value.is_finite();
            fields.push(("value", Json::Num(*value)));
        }
    }
    fields.push(("finite", Json::Bool(finite)));
    Json::Obj(fields)
}
