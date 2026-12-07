//! Replace the two planar end discs of a single Tube sweep without touching its shaft.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

const ROUNDED_STEPS: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct EndFrame {
    pub centre: Vec3,
    pub outward: Vec3,
}

struct Cap {
    source: weld::End,
    rim: Vec<usize>,
    style: TubeEnd,
    frame: EndFrame,
    extension: f32,
    group: usize,
}

impl Cap {
    fn rows(&self) -> usize {
        if self.style.style == TubeEndStyle::Rounded {
            ROUNDED_STEPS - 1
        } else {
            0
        }
    }

    fn new(
        original: &Mesh,
        section: &Mesh,
        piece: Piece,
        high: bool,
        frame: EndFrame,
        style: TubeEnd,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self, String> {
        let source = weld::End::new(original, piece, high, true, cancel)?;
        if source.caps.is_empty() {
            return Err(
                "Tube ends need a capped section before adding a rounded or pointed tip".into(),
            );
        }
        let next: BTreeMap<_, _> = source.edges.iter().copied().collect();
        let start = source.vertices[0];
        let mut rim = vec![start];
        // Follow the actual shaft winding; a multi-loop end cannot share one tip.
        let mut v = next[&start];
        while v != start && rim.len() <= next.len() {
            rim.push(v);
            v = next[&v];
        }
        if rim.len() != next.len() || v != start {
            return Err("Tube end needs a single closed perimeter".into());
        }
        let radius = rim
            .iter()
            .map(|&v| (section.vertices[v] - frame.centre).len())
            .fold(0., f32::max);
        let extension = radius * style.length;
        if !extension.is_finite() || extension <= 0. || frame.outward.len() < 0.5 {
            return Err("The tube end is too small or has no valid tangent".into());
        }
        let group = section.polygroups.get(source.caps[0]).copied().unwrap_or(0);
        Ok(Self {
            source,
            rim,
            style,
            frame,
            extension,
            group,
        })
    }

    fn append(&self, mesh: &mut Mesh, cancel: &dyn Fn() -> bool) -> Result<(), String> {
        let mut previous = self.rim.clone();
        let risers: BTreeSet<_> = mesh
            .creases
            .iter()
            .filter_map(|&[a, b]| {
                match (
                    self.source.on_plane.get(a).copied().unwrap_or(false),
                    self.source.on_plane.get(b).copied().unwrap_or(false),
                ) {
                    (true, false) => Some(a),
                    (false, true) => Some(b),
                    _ => None,
                }
            })
            .collect();
        for ring in 1..=self.rows() {
            if cancel() {
                return Err("Operation cancelled".into());
            }
            let theta = std::f32::consts::FRAC_PI_2 * ring as f32 / ROUNDED_STEPS as f32;
            let (rise, radius) = theta.sin_cos();
            let centre = self.frame.centre + self.frame.outward * (self.extension * rise);
            let current: Vec<_> = self
                .rim
                .iter()
                .map(|&v| {
                    let point = centre + (mesh.vertices[v] - self.frame.centre) * radius;
                    cloned_vertex(mesh, v, point)
                })
                .collect();
            for i in 0..self.rim.len() {
                let following = (i + 1) % self.rim.len();
                let quad = [
                    previous[following],
                    previous[i],
                    current[i],
                    current[following],
                ];
                append_face(mesh, [quad[0], quad[1], quad[2]], self.group)?;
                append_face(mesh, [quad[0], quad[2], quad[3]], self.group)?;
                mesh.quads.push(quad);
                if risers.contains(&self.rim[i]) {
                    mesh.creases.push([previous[i], current[i]]);
                }
            }
            previous = current;
        }
        let apex = averaged_vertex(
            mesh,
            &self.rim,
            self.frame.centre + self.frame.outward * self.extension,
        );
        for i in 0..self.rim.len() {
            let following = (i + 1) % self.rim.len();
            append_face(mesh, [previous[following], previous[i], apex], self.group)?;
            if risers.contains(&self.rim[i]) {
                mesh.creases.push([previous[i], apex]);
            }
        }
        Ok(())
    }
}

pub(super) fn shape(
    mesh: &mut Mesh,
    original: &Mesh,
    piece: Piece,
    ends: TubeEnds,
    frames: [EndFrame; 2],
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    let caps: Vec<_> = [ends.start, ends.end]
        .into_iter()
        .zip(frames)
        .enumerate()
        .filter(|(_, (end, _))| end.style != TubeEndStyle::Flat)
        .map(|(i, (end, frame))| Cap::new(original, mesh, piece, i == 1, frame, end, cancel))
        .collect::<Result<_, _>>()?;
    let vertices = mesh.vertices.len()
        + caps
            .iter()
            .map(|cap| cap.rows() * cap.rim.len() + 1)
            .sum::<usize>();
    let faces = mesh.triangles.len()
        + caps
            .iter()
            .map(|cap| (2 * cap.rows() + 1) * cap.rim.len())
            .sum::<usize>();
    if vertices > MAX_GENERATED_VERTICES || faces > MAX_GENERATED_TRIANGLES {
        return Err("Shaped tube ends exceed the mesh preview capacity".into());
    }
    let mut removed = vec![false; mesh.triangles.len()];
    for cap in &caps {
        for &face in &cap.source.caps {
            removed[face] = true;
        }
    }
    let retain_faces = |index: &mut usize| {
        let keep = !removed[*index];
        *index += 1;
        keep
    };
    let mut i = 0;
    mesh.triangles.retain(|_| retain_faces(&mut i));
    i = 0;
    mesh.polygroups.retain(|_| retain_faces(&mut i));
    i = 0;
    mesh.hidden_faces.retain(|_| retain_faces(&mut i));
    mesh.quads.retain(|quad| {
        !caps
            .iter()
            .any(|cap| quad.iter().all(|&v| cap.source.on_plane[v]))
    });
    // Like existing welded output, changing section topology clears UVs.
    mesh.uv = Default::default();
    mesh.shading_seams = None;
    for cap in &caps {
        cap.append(mesh, cancel)?;
    }
    mesh.retain_creases();
    mesh.validate()
}

fn cloned_vertex(mesh: &mut Mesh, from: usize, point: Vec3) -> usize {
    let index = mesh.vertices.len();
    mesh.vertices.push(point);
    mesh.mask.push(mesh.mask[from]);
    if !mesh.materials.is_empty() {
        mesh.materials.push(mesh.materials[from].clone());
    }
    for group in &mut mesh.vertex_groups {
        group.weights.push(group.weights[from]);
    }
    index
}

fn averaged_vertex(mesh: &mut Mesh, from: &[usize], point: Vec3) -> usize {
    let index = mesh.vertices.len();
    mesh.vertices.push(point);
    let weight = 1. / from.len() as f32;
    mesh.mask
        .push((from.iter().map(|&i| mesh.mask[i]).sum::<f32>() * weight).clamp(0., 1.));
    if !mesh.materials.is_empty() {
        mesh.materials.push(crate::sculpt::Material::blend(
            from.iter().map(|&i| (mesh.materials[i].clone(), weight)),
        ));
    }
    for group in &mut mesh.vertex_groups {
        group
            .weights
            .push((from.iter().map(|&i| group.weights[i]).sum::<f32>() * weight).clamp(0., 1.));
    }
    index
}

fn append_face(mesh: &mut Mesh, indices: [usize; 3], group: usize) -> Result<(), String> {
    let [a, b, c] = indices.map(|i| mesh.vertices[i]);
    let area = (b - a).cross(c - a).len();
    if !area.is_finite() || area <= 0. {
        return Err("The shaped end would collapse a tube face".into());
    }
    mesh.triangles.push(indices);
    if !mesh.polygroups.is_empty() {
        mesh.polygroups.push(group);
    }
    if !mesh.hidden_faces.is_empty() {
        mesh.hidden_faces.push(false);
    }
    Ok(())
}
