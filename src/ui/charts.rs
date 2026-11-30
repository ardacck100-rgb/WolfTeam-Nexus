//! Chart helpers. Line and bar charts use `egui_plot`; pie and radar charts
//! (not provided by `egui_plot`) are painted directly.

use std::f32::consts::{PI, TAU};

use egui::{Color32, Pos2, RichText, Sense, Shape, Stroke, Ui, Vec2};
use egui_plot::{Bar, BarChart, Legend, Line, Plot, PlotPoints, uniform_grid_spacer};

use crate::theme::Palette;

/// One named series of `(x, y)` points.
pub struct Series<'a> {
    pub name: &'a str,
    pub points: Vec<[f64; 2]>,
}

/// A static (non zoomable) line chart. `x_labels` maps integer x values to
/// labels (e.g. dates).
pub fn line_chart(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    height: f32,
    series: Vec<Series<'_>>,
    x_labels: &[String],
) {
    let labels = x_labels.to_vec();
    let last_x = series
        .iter()
        .flat_map(|s| s.points.iter().map(|p| p[0]))
        .fold(1.0_f64, f64::max);
    Plot::new(id)
        .include_x(0.0)
        .include_x(last_x)
        .x_grid_spacer(integer_spacer())
        .height(height)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_background(false)
        .include_y(0.0)
        .legend(Legend::default())
        .x_axis_formatter(move |mark, _| {
            let v = mark.value;
            if (v - v.round()).abs() > f64::EPSILON || v < 0.0 {
                return String::new();
            }
            labels.get(v as usize).cloned().unwrap_or_default()
        })
        .show(ui, |plot| {
            for (i, s) in series.into_iter().enumerate() {
                let color = palette.series[i % palette.series.len()];
                plot.line(
                    Line::new(s.name, PlotPoints::from(s.points))
                        .color(color)
                        .width(2.0),
                );
            }
        });
}

/// Grid lines only on whole numbers (category / bucket indices).
fn integer_spacer() -> impl Fn(egui_plot::GridInput) -> Vec<egui_plot::GridMark> {
    uniform_grid_spacer(|input| {
        let span = input.bounds.1 - input.bounds.0;
        let base = if span > 40.0 { 5.0 } else { 1.0 };
        [base, base * 5.0, base * 10.0]
    })
}

/// A labelled vertical bar chart.
pub fn bar_chart(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    height: f32,
    name: &str,
    values: &[(String, f64)],
) {
    let labels: Vec<String> = values.iter().map(|(l, _)| l.clone()).collect();
    let bars = values
        .iter()
        .enumerate()
        .map(|(i, (label, v))| {
            Bar::new(i as f64, *v)
                .name(label)
                .fill(palette.series[i % palette.series.len()])
                .width(0.6)
        })
        .collect();
    Plot::new(id)
        .x_grid_spacer(integer_spacer())
        .height(height)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_background(false)
        .include_y(0.0)
        .x_axis_formatter(move |mark, _| {
            let v = mark.value;
            if (v - v.round()).abs() > f64::EPSILON || v < 0.0 {
                return String::new();
            }
            labels.get(v as usize).cloned().unwrap_or_default()
        })
        .show(ui, |plot| {
            plot.bar_chart(BarChart::new(name, bars).color(palette.accent));
        });
}

/// A donut chart with a legend on the right.
pub fn pie_chart(ui: &mut Ui, palette: &Palette, slices: &[(String, f64)], diameter: f32) {
    let total: f64 = slices.iter().map(|(_, v)| v.max(0.0)).sum();
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
        let painter = ui.painter_at(rect);
        let center = rect.center();
        let radius = diameter / 2.0 - 2.0;
        if total <= 0.0 {
            painter.circle_stroke(center, radius, Stroke::new(2.0, palette.border));
        } else {
            let mut start = -PI / 2.0;
            for (i, (_, v)) in slices.iter().enumerate() {
                let sweep = (v.max(0.0) / total) as f32 * TAU;
                if sweep <= 0.0 {
                    continue;
                }
                let color = palette.series[i % palette.series.len()];
                painter.add(Shape::convex_polygon(
                    arc_points(center, radius, start, sweep),
                    color,
                    Stroke::new(1.5, palette.surface),
                ));
                start += sweep;
            }
            painter.circle_filled(center, radius * 0.55, palette.surface);
        }
        ui.vertical(|ui| {
            for (i, (label, v)) in slices.iter().enumerate() {
                let pct = if total > 0.0 { v / total } else { 0.0 };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter()
                        .rect_filled(r, 2.0, palette.series[i % palette.series.len()]);
                    ui.label(
                        RichText::new(format!(
                            "{label}  {}",
                            crate::utils::format::percent_int(pct)
                        ))
                        .color(palette.text),
                    );
                });
            }
        });
    });
}

/// Points of a pie slice: centre followed by the arc.
fn arc_points(center: Pos2, radius: f32, start: f32, sweep: f32) -> Vec<Pos2> {
    let steps = ((sweep / TAU) * 64.0).ceil().max(2.0) as usize;
    let mut points = Vec::with_capacity(steps + 2);
    points.push(center);
    for s in 0..=steps {
        let a = start + sweep * (s as f32 / steps as f32);
        points.push(center + radius * Vec2::angled(a));
    }
    points
}

/// A radar (spider) chart. Values are normalised to `0..=1`.
pub fn radar_chart(ui: &mut Ui, palette: &Palette, axes: &[(String, f32)], size: f32) {
    if axes.len() < 3 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = size / 2.0 - 34.0;
    let n = axes.len();
    let angle = |i: usize| -PI / 2.0 + TAU * i as f32 / n as f32;

    for ring in 1..=4 {
        let r = radius * ring as f32 / 4.0;
        let ring_pts: Vec<Pos2> = (0..n)
            .map(|i| center + r * Vec2::angled(angle(i)))
            .collect();
        painter.add(Shape::closed_line(
            ring_pts,
            Stroke::new(1.0, palette.border),
        ));
    }
    for (i, (label, _)) in axes.iter().enumerate() {
        let dir = Vec2::angled(angle(i));
        painter.line_segment(
            [center, center + radius * dir],
            Stroke::new(1.0, palette.border),
        );
        let anchor = if dir.x > 0.3 {
            egui::Align2::LEFT_CENTER
        } else if dir.x < -0.3 {
            egui::Align2::RIGHT_CENTER
        } else {
            egui::Align2::CENTER_CENTER
        };
        painter.text(
            center + (radius + 10.0) * dir,
            anchor,
            label,
            egui::FontId::proportional(11.0),
            palette.text_weak,
        );
    }
    let pts: Vec<Pos2> = axes
        .iter()
        .enumerate()
        .map(|(i, (_, v))| center + radius * v.clamp(0.0, 1.0) * Vec2::angled(angle(i)))
        .collect();
    // The polygon may be concave, so fill it as a fan of triangles.
    let fill: Color32 = palette.accent.gamma_multiply(0.25);
    for i in 0..n {
        painter.add(Shape::convex_polygon(
            vec![center, pts[i], pts[(i + 1) % n]],
            fill,
            Stroke::NONE,
        ));
    }
    painter.add(Shape::closed_line(
        pts.clone(),
        Stroke::new(2.0, palette.accent),
    ));
    for p in pts {
        painter.circle_filled(p, 3.0, palette.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn arc_has_center_and_endpoints() {
        let pts = arc_points(pos2(0.0, 0.0), 10.0, 0.0, PI);
        assert_eq!(pts[0], pos2(0.0, 0.0));
        assert!((pts[1].x - 10.0).abs() < 1e-3);
        assert!((pts.last().unwrap().x + 10.0).abs() < 1e-3);
    }
}
