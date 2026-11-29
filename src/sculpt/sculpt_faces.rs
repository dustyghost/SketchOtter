//! Geometry-only logical faces for brush normals, smoothing and safety checks.
//!
//! Loaded/generated sculpt meshes are validated before editing. If every render
//! triangle belongs to a quad, the quad list already supplies the complete logical
//! topology, regardless of render diagonal or triangle order. Triangle-only meshes
//! likewise need no reconstruction. Mixed meshes retain the general face lookup.
use super::{Mesh, Vec3};

#[derive(Clone, Copy)]
pub(super) enum SculptFace {
    Triangle([usize; 3]),
    Quad([usize; 4]),
}

impl SculptFace {
    pub(super) fn vertices(&self) -> &[usize] {
        match self {
            Self::Triangle(v) => v,
            Self::Quad(v) => v,
        }
    }

    pub(super) fn area_vector(&self, vertices: &[Vec3]) -> Vec3 {
        area_vector(self.vertices(), vertices)
    }

    pub(super) fn symmetric_triangles(&self) -> impl Iterator<Item = ([usize; 3], f64)> {
        symmetric_triangles(self.vertices())
    }
}

fn area_vector(face: &[usize], vertices: &[Vec3]) -> Vec3 {
    let origin = vertices[face[0]];
    face.iter()
        .copied()
        .zip(face.iter().copied().cycle().skip(1))
        .fold(Vec3::default(), |sum, (a, b)| {
            sum + (vertices[a] - origin).cross(vertices[b] - origin)
        })
}

/// Average both quad diagonals; triangle faces retain their full weight.
fn symmetric_triangles(v: &[usize]) -> impl Iterator<Item = ([usize; 3], f64)> {
    let mut triangles = [([v[0], v[1], v[2]], 1.); 4];
    let count = if v.len() == 4 {
        triangles = [
            ([v[0], v[1], v[2]], 0.5),
            ([v[0], v[2], v[3]], 0.5),
            ([v[0], v[1], v[3]], 0.5),
            ([v[1], v[2], v[3]], 0.5),
        ];
        4
    } else {
        1
    };
    triangles.into_iter().take(count)
}

impl Mesh {
    pub(super) fn sculpt_faces(&self) -> impl Iterator<Item = SculptFace> + '_ {
        #[cfg(test)]
        let reconstruct = RECONSTRUCT.get();
        #[cfg(not(test))]
        let reconstruct = false;
        let (quads, triangles, mixed) = if !reconstruct && self.quads.is_empty() {
            (&[][..], self.triangles.as_slice(), None)
        } else if !reconstruct && self.quads.len() * 2 == self.triangles.len() {
            (self.quads.as_slice(), &[][..], None)
        } else {
            (&[][..], &[][..], Some(self.polygons()))
        };
        quads
            .iter()
            .copied()
            .map(SculptFace::Quad)
            .chain(triangles.iter().copied().map(SculptFace::Triangle))
            .chain(mixed.into_iter().flatten().map(|p| {
                let v = p.vertices;
                if v.len() == 4 {
                    SculptFace::Quad([v[0], v[1], v[2], v[3]])
                } else {
                    SculptFace::Triangle([v[0], v[1], v[2]])
                }
            }))
    }
}

#[cfg(test)]
thread_local! { static RECONSTRUCT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;
