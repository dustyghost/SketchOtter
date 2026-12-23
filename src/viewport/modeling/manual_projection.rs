//! Fit only the changed part of a preview. Reference models are read-only.
use super::*;
use crate::sculpt::projection::Surface;

#[derive(Default, Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) struct Projection {
    pub enabled: bool,
    // The default also applies to presets saved before this option existed.
    #[serde(default)]
    pub references_block_selection: bool,
    #[serde(skip)]
    pub brush: crate::sculpt::manual::Brush,
    #[serde(skip)]
    pub radius: u16,
    #[serde(skip)]
    pub strength: u16,
    pub inspect: bool,
    pub xray: bool,
    #[serde(default)]
    pub penetration: bool,
    pub offset: f32,
    pub target: Option<u64>,
}
struct Reference<'a> {
    mesh: &'a Mesh,
    index: std::rc::Rc<Surface<'static>>,
}
// Keep a single drag's lookup data outside the document and undo history.
// The view key distinguishes unrelated scenes with equal revision counters.
struct Cache {
    key: std::sync::Weak<()>,
    revision: u64,
    index: std::rc::Rc<Surface<'static>>,
}
thread_local! {static CACHE:std::cell::RefCell<Vec<Cache>>=const {std::cell::RefCell::new(Vec::new())};}
fn reference_index(
    mesh: &Mesh,
    key: &std::sync::Arc<()>,
    revision: u64,
) -> Result<std::rc::Rc<Surface<'static>>, String> {
    CACHE.with_borrow_mut(|slot| {
        let key = std::sync::Arc::downgrade(key);
        slot.retain(|entry| entry.revision == revision && entry.key.strong_count() > 0);
        if let Some(last) = slot.iter().find(|entry| entry.key.ptr_eq(&key)) {
            return Ok(last.index.clone());
        }

        let geometry = Mesh {
            vertices: mesh.vertices.clone(),
            triangles: mesh.triangles.clone(),
            hidden_faces: (0..mesh.triangles.len())
                .map(|i| !mesh.face_visible(i))
                .collect(),
            ..Default::default()
        };
        let index = std::rc::Rc::new(Surface::from_mesh(
            std::borrow::Cow::Owned(geometry),
            &|| false,
        )?);
        slot.push(Cache {
            key,
            revision,
            index: index.clone(),
        });
        Ok(index)
    })
}
impl Reference<'_> {
    fn normal(&self, face: usize) -> Vec3 {
        let [a, b, c] = self.mesh.triangles[face].map(|v| self.mesh.vertices[v]);
        (b - a).cross(c - a).norm()
    }
}
impl Projection {
    pub(super) fn fit(self, doc: &Document, mesh: &mut Mesh) -> Result<(), String> {
        self.fit_vertices(doc, mesh, &BTreeSet::new())
    }
    fn fit_vertices(
        self,
        doc: &Document,
        mesh: &mut Mesh,
        force: &BTreeSet<usize>,
    ) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        if doc.symmetry().enabled {
            return Err("Turn symmetry off before projecting onto another submodel".into());
        }
        let mut targets = Vec::new();
        for i in 0..doc.model_count() {
            let Some(m) = doc.model(i) else { continue };
            if i == doc.active_model_index()
                || !m.metadata.visible
                || self.target.is_some_and(|id| id != m.metadata.model_id)
                || !(0..m.mesh.triangles.len()).any(|f| m.mesh.face_visible(f))
            {
                continue;
            }
            targets.push(Reference {
                mesh: m.mesh,
                index: reference_index(m.mesh, &m.metadata.view_key, doc.display_revision())?,
            });
        }
        if targets.is_empty() {
            return Err("Show another submodel with visible faces for projection".into());
        }
        fit(doc.mesh(), mesh, &targets, self.offset, force)
    }
}
fn fit(
    source: &Mesh,
    mesh: &mut Mesh,
    targets: &[Reference<'_>],
    offset: f32,
    force: &BTreeSet<usize>,
) -> Result<(), String> {
    let before = mesh.vertices.clone();
    let mut anchors: Vec<_> = (0..before.len())
        .map(|v| source.vertices.get(v).copied())
        .collect();
    if mesh.vertices.len() > source.vertices.len() {
        let mut neighbors = vec![vec![]; anchors.len()];
        for [a, b] in mesh
            .polygon_edges()
            .into_iter()
            .chain(mesh.loose_edges.iter().copied())
        {
            neighbors[a].push(b);
            neighbors[b].push(a);
        }
        let mut queue: std::collections::VecDeque<_> = (0..source.vertices.len()).collect();
        while let Some(i) = queue.pop_front() {
            for &j in &neighbors[i] {
                if anchors[j].is_none() {
                    anchors[j] = anchors[i];
                    queue.push_back(j);
                }
            }
        }
    }
    let mut budget = 20_000_000;
    for (i, p) in mesh.vertices.iter_mut().enumerate() {
        let old = source.vertices.get(i).copied();
        if old == Some(*p) && !force.contains(&i) {
            continue;
        }
        let origin = anchors[i].unwrap_or(*p);
        let mut best = None;
        let mut limit = 1000.;
        for r in targets {
            if let Some((face, _, distance)) = r.index.nearest(origin, limit, None, &mut budget)? {
                best = Some((r, face));
                limit = distance;
            }
        }
        let (r, start) = best.ok_or("No nearby reference surface")?;
        let (face, q, _) = r
            .index
            .nearest(*p, 1000., None, &mut budget)?
            .ok_or("Outside projection range")?;
        let normal = r.normal(face);
        if r.index.components[start] != r.index.components[face]
            || normal.dot(r.normal(start)) <= 0.
        {
            return Err(
                "Projection crossed a fold or disconnected surface. Use a smaller move".into(),
            );
        }
        *p = q + normal * offset;
    }
    for &tri in &mesh.triangles {
        let retained = tri.iter().all(|&v| v < source.vertices.len());
        let original = if retained { &source.vertices } else { &before };
        if tri.iter().all(|&v| original[v] == mesh.vertices[v]) && retained {
            continue;
        }
        let normal = |verts: &[Vec3]| {
            let [a, b, c] = tri.map(|v| verts[v]);
            (b - a).cross(c - a)
        };
        if normal(original).dot(normal(&mesh.vertices)) <= 0. {
            return Err("Projection would collapse or reverse a face".into());
        }
    }
    crate::sculpt::manual::validate(mesh)
}

pub(in crate::viewport) fn overlay(
    mesh: &Mesh,
    scene: &Scene,
    painter: &egui::Painter,
    doc: &Document,
    options: Projection,
) {
    let xray = options.xray;
    let mut edges = BTreeMap::new();
    let mut degree = vec![0; mesh.vertices.len()];
    let mut border = vec![false; mesh.vertices.len()];
    for poly in mesh.polygons().iter().filter(|p| p.visible) {
        for (a, b) in poly.edges() {
            *edges.entry([a.min(b), a.max(b)]).or_insert(0usize) += 1;
        }
        let center = poly
            .vertices
            .iter()
            .fold(Vec3::default(), |s, &v| s + mesh.vertices[v])
            * (1. / poly.vertices.len() as f32);
        if options.penetration
            && scene.visible_depth(center)
            && let Some((hit, n)) = scene.pick_reference(scene.project(center), doc, options.target)
            && (center - hit).dot(n) < -0.0001
            && n.dot(scene.view) > 0.
        {
            painter.circle_stroke(
                scene.project(center),
                4.,
                egui::Stroke::new(1.5_f32, Color32::LIGHT_RED),
            );
        }
        if !scene.visible_depth(center) || (!xray && !front(scene, center)) {
            continue;
        }
        let fill = if poly.vertices.len() == 3 {
            Color32::from_rgba_unmultiplied(250, 65, 143, 105)
        } else {
            Color32::from_rgba_unmultiplied(37, 205, 212, 56)
        };
        painter.add(egui::Shape::convex_polygon(
            poly.vertices
                .iter()
                .map(|&i| scene.project(mesh.vertices[i]))
                .collect(),
            fill,
            egui::Stroke::NONE,
        ));
    }
    for ([a, b], count) in edges {
        for i in [a, b] {
            degree[i] += 1;
            border[i] |= count == 1;
        }
        let mid = (mesh.vertices[a] + mesh.vertices[b]) * 0.5;
        if !xray && !front(scene, mid) {
            continue;
        }
        let color = match count {
            1 => Color32::GOLD,
            2 => Color32::from_rgb(58, 228, 228),
            _ => Color32::RED,
        };
        if let Some(line) = scene.clip_segment([mesh.vertices[a], mesh.vertices[b]]) {
            painter.line_segment(line, egui::Stroke::new(1.6_f32, color));
        }
    }
    for (i, &v) in mesh.vertices.iter().enumerate() {
        if degree[i] > 0 && scene.visible_depth(v) && (xray || front(scene, v)) {
            let pole = !border[i] && degree[i] != 4;
            painter.circle_filled(
                scene.project(v),
                if pole { 4. } else { 2. },
                if pole {
                    Color32::from_rgb(188, 89, 254)
                } else {
                    Color32::WHITE
                },
            );
        }
    }
}
// A straight edge between projected vertices can pass inside a curved
// reference. Restore its wire without modifying the surface or depth buffer.
pub(in crate::viewport) fn reference_edges(
    mesh: &Mesh,
    scene: &Scene,
    painter: &egui::Painter,
    triangles: bool,
) {
    let mut edges = BTreeSet::new();
    for poly in mesh.polygons().iter().filter(|p| p.visible) {
        for (a, b) in poly.edges() {
            edges.insert([a.min(b), a.max(b)]);
        }
        if triangles && let [a, _, c, _] = poly.vertices[..] {
            edges.insert([a.min(c), a.max(c)]);
        }
    }
    edges.extend(mesh.visible_loose_edges());
    for [a, b] in edges {
        let start = mesh.vertices[a];
        let delta = mesh.vertices[b] - start;
        let Some([from, to]) = scene.clip_segment([start, mesh.vertices[b]]) else {
            continue;
        };
        if !scene.rect.intersects(egui::Rect::from_two_pos(from, to)) {
            continue;
        }
        // Match loose-wire visibility sampling, batching adjacent visible pieces.
        let steps = (from.distance(to) / 4.).ceil().clamp(1., 1024.) as usize;
        let mut run = None;
        for i in 0..steps {
            let p = from.lerp(to, (i as f32 + 0.5) / steps as f32);
            let visible = scene.rect.contains(p)
                && scene.pick_model(p).is_some_and(|(owner, hit, _)| {
                    if !scene.is_projection_reference(owner) {
                        return false;
                    }
                    let t = scene
                        .axis_parameter(p, start, delta.norm())
                        .unwrap_or(delta.len() * 0.5)
                        .clamp(0., delta.len());
                    let sample = start + delta.norm() * t;
                    (hit - sample).dot(scene.view) > 0. && scene.point_unoccluded(sample)
                });
            if visible && run.is_none() {
                run = Some(i);
            }
            if (!visible || i + 1 == steps)
                && let Some(first) = run.take()
            {
                let last = if visible { i + 1 } else { i };
                painter.line_segment(
                    [first, last].map(|k| from.lerp(to, k as f32 / steps as f32)),
                    (1.4, Color32::from_rgb(90, 205, 211)),
                );
            }
        }
    }
}

fn front(scene: &Scene, p: Vec3) -> bool {
    scene
        .component_surface(scene.project(p))
        .is_none_or(|(hit, _)| (p - hit).dot(scene.view) >= -1. / scene.scale_at(p).max(1.))
}

impl Projection {
    pub(super) fn dab(
        self,
        doc: &Document,
        face: usize,
        center: Vec3,
        delta: Vec3,
        radius: f32,
        unpin: bool,
    ) -> Result<Mesh, String> {
        use crate::sculpt::manual::Brush;
        if doc.symmetry().enabled {
            return Err("Turn symmetry off for the surface brush".into());
        }
        if doc.mesh_settings().levels() != 1 {
            return Err("Use a single subdivision level for surface brushes".into());
        }
        let source = doc.mesh();
        let mut mesh = source.clone();
        let blocked = source.protected_model_vertices(self.brush != Brush::Pin);
        let mut neighbors = vec![BTreeSet::new(); mesh.vertices.len()];
        for [a, b] in source.polygon_edges() {
            neighbors[a].insert(b);
            neighbors[b].insert(a);
        }
        let mut pending = source
            .triangles
            .get(face)
            .ok_or("Pick a visible face")?
            .to_vec();
        let mut connected = BTreeSet::new();
        while let Some(i) = pending.pop() {
            if (source.vertices[i] - center).len() < radius
                && !blocked.contains(&i)
                && connected.insert(i)
            {
                pending.extend(&neighbors[i]);
            }
        }
        let mut force = BTreeSet::new();
        for (i, &p) in source.vertices.iter().enumerate() {
            let d = p - center;
            if !connected.contains(&i) {
                continue;
            }
            let weight = (1. - d.len() / radius) * self.strength.max(1) as f32 / 100.;
            let movement = match self.brush {
                Brush::Grab => delta,
                Brush::Relax if !neighbors[i].is_empty() => {
                    neighbors[i]
                        .iter()
                        .fold(Vec3::default(), |s, &v| s + source.vertices[v])
                        * (1. / neighbors[i].len() as f32)
                        - p
                }
                Brush::Spread => d,
                Brush::Pinch => d * (-0.9),
                Brush::Straighten if delta.len() > 1e-6 => delta.norm() * delta.norm().dot(d) - d,
                Brush::Pin => {
                    mesh.mask[i] = if unpin { 0. } else { 1. };
                    continue;
                }
                Brush::Reproject => {
                    force.insert(i);
                    continue;
                }
                _ => continue,
            };
            mesh.vertices[i] = p + movement * weight;
        }
        if self.brush != Brush::Pin {
            self.fit_vertices(doc, &mut mesh, &force)?;
            source.check_model_protection(&mesh, true)?;
        }
        Ok(mesh)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manual_projection_changes_only_edited_points() {
        let mesh = Mesh {
            vertices: vec![Vec3(0., 0., 0.), Vec3(1., 0., 0.), Vec3(0., 1., 0.)],
            triangles: vec![[0, 1, 2]],
            mask: vec![0.; 3],
            ..Default::default()
        };
        let mut edit = mesh.clone();
        edit.vertices[1] = Vec3(0.5, 0.25, 0.3);
        let refs = [Reference {
            mesh: &mesh,
            index: reference_index(&mesh, &Default::default(), 0).unwrap(),
        }];
        fit(&mesh, &mut edit, &refs, 0.01, &BTreeSet::new()).unwrap();
        assert_eq!(edit.vertices[0], mesh.vertices[0]);
        assert!((edit.vertices[1] - Vec3(0.5, 0.25, 0.01)).len() < 1e-5);
        edit.vertices[1] = Vec3(0., 0., 0.4);
        assert!(fit(&mesh, &mut edit, &refs, 0., &BTreeSet::new()).is_err());
    }
    #[test]
    fn manual_projection_does_not_switch_sheets_or_pin_the_far_side() {
        use crate::sculpt::{Geometry, manual::Brush};
        let sheet = vec![Vec3(0., 0., 0.), Vec3(1., 0., 0.), Vec3(0., 1., 0.)];
        let mut vertices = sheet.clone();
        vertices.extend(sheet.iter().map(|&p| p + Vec3(0., 0., 0.01)));
        let reference = Mesh {
            vertices,
            triangles: vec![[0, 1, 2], [3, 4, 5]],
            mask: vec![0.; 6],
            ..Default::default()
        };
        let refs = [Reference {
            mesh: &reference,
            index: reference_index(&reference, &Default::default(), 1).unwrap(),
        }];
        let source = Mesh {
            vertices: sheet,
            triangles: vec![[0, 1, 2]],
            mask: vec![0.; 3],
            ..Default::default()
        };
        let mut edit = source.clone();
        edit.vertices.push(Vec3(0.2, 0.2, 0.01));
        edit.mask.push(0.);
        edit.loose_edges.push([0, 3]);
        assert!(
            fit(&source, &mut edit, &refs, 0., &BTreeSet::new())
                .unwrap_err()
                .contains("disconnected")
        );
        let mut edit = source.clone();
        edit.vertices[0] = Vec3(0.9, 0.9, 0.);
        assert!(fit(&source, &mut edit, &refs, 0., &BTreeSet::new()).is_err());
        let mut doc = Document::default();
        doc.replace_geometry(Geometry::new(reference)).unwrap();
        let mut symmetry = doc.symmetry().clone();
        symmetry.enabled = false;
        doc.set_symmetry(symmetry).unwrap();
        let opts = Projection {
            enabled: true,
            brush: Brush::Pin,
            ..Default::default()
        };
        let result = opts
            .dab(&doc, 0, Vec3::default(), Vec3::default(), 0.4, false)
            .unwrap();
        assert_eq!(result.mask, vec![1., 0., 0., 0., 0., 0.]);
    }
}
