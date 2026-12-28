//! Temporary interaction state. Dropping a session cancels private stroke previews.
use super::*;

pub(super) struct SnakeStroke {
    pub center: Vec3,
    pub normal: Vec3,
    pub mobility: f32,
}
#[derive(Default)]
pub(crate) struct InteractionSession {
    pub(super) modifier_click: Option<modifier_click::Pending>,
    pub(super) resumed_drag: Option<Pos2>,
    pub(super) sculpt: SculptSession,
    pub(crate) visibility_hold: Option<crate::preferences::HoldBinding>,
    pub(crate) guided: guided::GuidedPaths,
    pub(crate) attach_stencil: bool,
    pub(super) stencil_overlay: stencil::Overlay,
    pub(crate) projection_preview: Option<std::sync::Arc<crate::sculpt::Mesh>>,
    pub(crate) projection_mode: bool,
    pub(crate) retopology_guides: Option<crate::sculpt::retopology::GuideCurves>,
    pub(crate) retopology_selection:
        Option<(Vec<u64>, Option<crate::sculpt::retopology::GuidePlane>)>,
    pub(crate) density_paint: Option<(crate::sculpt::retopology::DensityPaint, f32, f32)>,
    pub(super) density_last: Option<Pos2>,
    pub(super) scene_preview: Option<std::sync::Arc<super::gpu::DisplayMesh>>,
    pub(super) tube_weld_preview: Option<std::sync::Arc<super::gpu::DisplayMesh>>,
    pub(crate) join_rims: Vec<super::JoinRim>,
    pub(crate) join_pick: Option<(usize, usize)>,
    pub(crate) show_join_patch: bool,
    pub(crate) show_join_removed: bool,
    pub(crate) join_patch: Vec<[Vec3; 2]>,
    pub(crate) join_removed: Vec<[Vec3; 2]>,
    pub(crate) gesture: Option<Gesture>,
    pub(super) gizmo_dragged: bool,
    pub(super) gizmo_start: Option<Pos2>,
    pub(super) gizmo_snap: Option<(f32, f32)>,
    pub(super) transform: transform::TransformControls,
    pub(super) primitive: primitive::PrimitiveControls,
    pub(super) slice: Option<slice::SliceDrag>,
    pub(super) selection: Option<visibility::SelectionDrag>,
    pub(super) visibility_path: Option<visibility_path::VisibilityPath>,
    pub(crate) visibility_path_action: Option<crate::preferences::Action>,
    pub(super) slice_path: Option<slice::SlicePathDraft>,
}
#[derive(Default)]
pub(super) struct SculptSession {
    pub stroke: bool,
    pub stroke_brush: Option<String>,
    pub decimate_removed: Option<(usize, usize)>,
    pub pending_stroke: Option<stroke::PendingStroke>,
    pub stabilizer: Option<stabilizer::Stabilizer>,
    pub last: Option<Pos2>,
    pub sampler: StrokeSampler,
    pub snake: Option<SnakeStroke>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct StrokeSample {
    pub point: Pos2,
    pub pressure: f32,
    pub seconds: f32,
}
#[derive(Default)]
pub(super) struct StrokeSampler {
    previous: Option<(Pos2, f32, f64)>,
    distance: f32,
    detail_spacing: f32,
    deposited: Option<(Pos2, f32, f64)>,
}
impl StrokeSampler {
    /// Follow the stabilised path, retaining progress towards the next dab across frames.
    pub fn detail(&mut self, point: Pos2, pressure: f32, spacing: f32) -> Vec<StrokeSample> {
        let spacing = spacing.max(1.);
        // Pressure can resize the brush. Carry the fraction of a step already travelled.
        if self.detail_spacing > 0. {
            self.distance *= spacing / self.detail_spacing;
        }
        self.detail_spacing = spacing;
        // At the frame limit, cover the entire segment exactly once. Repeated
        // floating-point additions can miss the endpoint of a diagonal jump.
        const LIMIT: usize = 128;
        if let Some((previous, old_pressure, _)) = self.previous
            && point.distance(previous) + self.distance >= spacing * LIMIT as f32
        {
            self.previous = Some((point, pressure, 0.));
            self.distance = 0.;
            return (1..=LIMIT)
                .map(|i| {
                    let t = i as f32 / LIMIT as f32;
                    StrokeSample {
                        point: previous.lerp(point, t),
                        pressure: egui::lerp(old_pressure..=pressure, t),
                        seconds: 0.,
                    }
                })
                .collect();
        }
        self.sample(point, pressure, 0., spacing, false, false)
    }

    pub fn sample(
        &mut self,
        point: Pos2,
        pressure: f32,
        now: f64,
        spacing: f32,
        continuous: bool,
        finish: bool,
    ) -> Vec<StrokeSample> {
        let spacing = spacing.max(1.);
        let Some((previous, old_pressure, old_time)) =
            self.previous.replace((point, pressure, now))
        else {
            self.deposited = Some((point, pressure, now));
            return vec![StrokeSample {
                point,
                pressure,
                seconds: if continuous { 0.05 } else { 0. },
            }];
        };
        let mut samples = Vec::new();
        if continuous {
            // Fixed time boundaries keep spray seeds and deposition independent of repaint rate.
            let mut deposit = self.deposited.unwrap();
            loop {
                let tick = deposit.2 + 0.05;
                let time = if tick <= now + 1e-9 {
                    tick.min(now)
                } else if finish && now > deposit.2 {
                    now
                } else {
                    break;
                };
                let fraction = if now > old_time {
                    ((time - old_time) / (now - old_time)).clamp(0., 1.) as f32
                } else {
                    1.
                };
                let end = previous + (point - previous) * fraction;
                let end_pressure = old_pressure + (pressure - old_pressure) * fraction;
                let steps = (end.distance(deposit.0) / spacing).ceil().max(1.) as usize;
                for step in 1..=steps {
                    let t = step as f32 / steps as f32;
                    samples.push(StrokeSample {
                        point: deposit.0 + (end - deposit.0) * t,
                        pressure: deposit.1 + (end_pressure - deposit.1) * t,
                        seconds: ((time - deposit.2) / steps as f64) as f32,
                    });
                }
                deposit = (end, end_pressure, time);
                if time >= now {
                    break;
                }
            }
            self.deposited = Some(deposit);
        } else {
            let length = point.distance(previous);
            let mut along = (spacing - self.distance).max(0.);
            while length > 0. && along <= length + 1e-5 {
                let t = (along / length).clamp(0., 1.);
                samples.push(StrokeSample {
                    point: previous + (point - previous) * t,
                    pressure: old_pressure + (pressure - old_pressure) * t,
                    seconds: 0.,
                });
                along += spacing;
            }
            self.distance = if samples.is_empty() {
                self.distance + length
            } else {
                (length - (along - spacing)).max(0.)
            };
        }
        samples
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn cancel_drops_transient_state_without_resetting_persistent_selection() {
        let mut viewport = Viewport {
            edge_selection: vec![[0, 1]],
            edge_revision: 12,
            ..Default::default()
        };
        viewport.paths.active = true;
        viewport.session.gesture = Some(Gesture::Sculpt);
        viewport.session.sculpt.stroke = true;
        viewport.session.sculpt.last = Some(Pos2::new(1., 2.));
        viewport.session.sculpt.stroke_brush = Some("test".into());
        viewport.session.attach_stencil = true;
        let mut document = Document::default();
        document.begin_stroke();
        viewport.cancel(&mut document);
        assert!(viewport.session.gesture.is_none());
        assert!(!viewport.session.sculpt.stroke);
        assert!(viewport.session.sculpt.last.is_none());
        assert!(viewport.session.sculpt.stroke_brush.is_none());
        assert!(!viewport.session.attach_stencil);
        assert!(viewport.paths.active);
        assert_eq!(viewport.edge_selection, vec![[0, 1]]);
        assert_eq!(viewport.edge_revision, 12);
        assert!(!document.edit_in_progress());
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod paint_sampling_tests {
    use super::*;
    fn line(events: usize, continuous: bool) -> Vec<StrokeSample> {
        let mut sampler = StrokeSampler::default();
        let mut samples = Vec::new();
        for i in 0..=events {
            let t = i as f32 / events as f32;
            samples.extend(sampler.sample(
                Pos2::new(t * 100., 0.),
                0.2 + 0.8 * t,
                t as f64,
                10.,
                continuous,
                i == events,
            ));
        }
        samples
    }
    #[test]
    fn detail_carries_distance_around_corners_and_bounds_large_jumps() {
        let mut sampler = StrokeSampler::default();
        sampler.detail(Pos2::ZERO, 0., 10.);
        assert!(sampler.detail(Pos2::new(5., 0.), 0., 10.).is_empty());
        // Half a step remains even when pressure changes the radius.
        let samples = sampler.detail(Pos2::new(5., 4.), 1., 4.);
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].point, Pos2::new(5., 2.));
        assert_eq!(samples[0].pressure, 0.5);
        let end = Pos2::new(517., 516.);
        let jump = sampler.detail(end, 0., 4.);
        assert_eq!(jump[63].pressure, 0.5);
        assert_eq!(jump.len(), 128);
        assert_eq!(jump.last().unwrap().point, end);
        assert!(sampler.detail(end, 1., 4.).is_empty());
        assert_eq!(sampler.detail(end + Vec2::new(4., 0.), 1., 4.).len(), 1);
    }

    #[test]
    fn detail_frame_limit_includes_distance_carried_from_previous_frame() {
        let mut sampler = StrokeSampler::default();
        sampler.detail(Pos2::ZERO, 1., 4.8);
        assert!(sampler.detail(Pos2::new(4.79997, 0.), 1., 4.8).is_empty());
        let end = Pos2::new(619.19995, 0.);
        let samples = sampler.detail(end, 1., 4.8);
        assert_eq!(samples.len(), 128);
        assert_eq!(samples.last().unwrap().point, end);
    }

    #[test]
    fn paint_spacing_and_pressure_do_not_depend_on_event_partition() {
        for events in [1, 8, 100] {
            let samples = line(events, false);
            assert_eq!(samples.len(), 11);
            for (i, sample) in samples.iter().enumerate() {
                assert!((sample.point.x - i as f32 * 10.).abs() < 1e-4);
                assert!((sample.pressure - (0.2 + 0.08 * i as f32)).abs() < 1e-5);
            }
        }
    }
    #[test]
    fn paint_time_substeps_preserve_slow_frames_and_release_remainder() {
        for events in [1, 5, 20, 100] {
            let samples = line(events, true);
            assert!((samples.iter().map(|s| s.seconds).sum::<f32>() - 1.05).abs() < 1e-5);
            assert!(samples.iter().all(|s| s.seconds <= 0.050001));
        }
        let mut sampler = StrokeSampler::default();
        sampler.sample(Pos2::ZERO, 1., 0., 10., true, false);
        assert!(
            sampler
                .sample(Pos2::ZERO, 1., 0.023, 10., true, false)
                .is_empty()
        );
        let final_sample = sampler.sample(Pos2::ZERO, 1., 0.027, 10., true, true);
        assert_eq!(final_sample.len(), 1);
        assert!((final_sample[0].seconds - 0.027).abs() < 1e-6);
    }
}
