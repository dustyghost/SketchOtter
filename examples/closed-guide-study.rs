//! Independent adapter to the existing app validator. No solver settings relaxed.
use clay_retopology::{Diagnostics, Layout, Options, Surface, Vec3, validate_layout};
use serde_json::Value;
use std::{env, io};

fn positions(a: &Value) -> Vec<Vec3> {
    serde_json::from_value::<Vec<[f32; 3]>>(a.clone())
        .unwrap()
        .into_iter()
        .map(|v| Vec3::from_array(v.map(f64::from)))
        .collect()
}

fn main() {
    let cancel = env::args().any(|arg| arg == "--cancel");
    let request: Value = serde_json::from_reader(io::stdin()).unwrap();
    let source = Surface {
        positions: positions(&request["source"]["vertices"]),
        triangles: serde_json::from_value(request["source"]["triangles"].clone()).unwrap(),
    };
    let options = Options {
        target_quads: request["target"].as_u64().unwrap() as usize,
        detail: serde_json::from_value(request["detail"].clone()).unwrap(),
        preserve_sharp: false,
        ..Default::default()
    };
    let mut layout = Layout {
        positions: positions(&request["vertices"]),
        quads: serde_json::from_value(request["quads"].clone()).unwrap(),
        triangles: vec![],
        diagnostics: Diagnostics::default(),
    };
    if request["paths"].is_array() {
        let paths = request["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(positions)
            .collect();
        layout = clay_retopology::rings::reconstruct(
            &source,
            &options,
            &layout,
            paths,
            request["mirror"].as_bool().unwrap(),
            &|| cancel,
        )
        .unwrap_or_else(|message| {
            eprintln!("{message}");
            std::process::exit(1)
        });
        println!(
            "{}",
            serde_json::json!({"vertices":layout.positions.iter().map(|p|p.to_array()).collect::<Vec<_>>(),"quads":layout.quads,"triangles":layout.triangles,"error":layout.diagnostics.max_surface_error})
        );
        return;
    }
    match validate_layout(&source, &options, &mut layout, &|| cancel) {
        Ok(()) => println!(
            "{}",
            serde_json::json!({"triangles":layout.triangles,"error":layout.diagnostics.max_surface_error})
        ),
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    }
}
