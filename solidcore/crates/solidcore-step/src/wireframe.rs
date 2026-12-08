//! Free wireframe curves in STEP (GEOMETRIC_CURVE_SET in a geometrically bounded wireframe shape
//! representation).

use std::sync::Arc;

use solidcore::math::det;

use crate::geom::{BSplineCurve, Curve, CurveForm, KnotSpec, Logical, P3, Placement, Trim, TrimPreference};
use crate::p21::{Entity, Exchange, Param};
use crate::read::Units;
use crate::read::{R, Reader};
use crate::write::{GeomWriter, Writer};

const MAX_SET_CURVES: usize = 10_000;
const MAX_POLYLINE_POINTS: usize = 65_536;

/// Geometry of one standalone curve.
#[derive(Clone, Debug, PartialEq)]
pub enum WireShape {
    Line {
        start: P3,
        end: P3,
    },
    Arc {
        start: P3,
        through: P3,
        end: P3,
    },
    Spline {
        fit: Vec<P3>,
    },
    /// A B-spline curve with explicit knots (for example a fitted helix).
    Bspline(BSplineCurve),
    Polyline(Vec<P3>),
}

/// ISO draughting pre-defined curve fonts in STEP presentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepCurveFont {
    #[default]
    Continuous,
    Dashed,
    Dotted,
    Chain,
    ChainDoubleDash,
}

impl StepCurveFont {
    /// The string written in `DRAUGHTING_PRE_DEFINED_CURVE_FONT`.
    pub fn step_name(self) -> &'static str {
        match self {
            Self::Continuous => "continuous",
            Self::Dashed => "dashed",
            Self::Dotted => "dotted",
            Self::Chain => "chain",
            Self::ChainDoubleDash => "chain double dash",
        }
    }

    /// Reads a font name from a file; unknown values map to [`Continuous`] and `true` means a warning.
    pub fn from_step_name(name: &str) -> (Self, bool) {
        let n = name.trim();
        if n.eq_ignore_ascii_case("continuous") {
            (Self::Continuous, false)
        } else if n.eq_ignore_ascii_case("dashed") {
            (Self::Dashed, false)
        } else if n.eq_ignore_ascii_case("dotted") {
            (Self::Dotted, false)
        } else if n.eq_ignore_ascii_case("chain") {
            (Self::Chain, false)
        } else if n.eq_ignore_ascii_case("chain double dash") {
            (Self::ChainDoubleDash, false)
        } else if n.is_empty() {
            (Self::Continuous, false)
        } else {
            (Self::Continuous, true)
        }
    }
}

/// Curve colour, line type and width from `CURVE_STYLE` / `STYLED_ITEM`.
#[derive(Clone, Debug, PartialEq)]
pub struct WireCurvePresentation {
    pub color: Option<[f32; 3]>,
    pub font: StepCurveFont,
    /// Width in millimetres (the file's length unit when not mm).
    pub width_mm: f64,
}

impl Default for WireCurvePresentation {
    fn default() -> Self {
        Self { color: None, font: StepCurveFont::Continuous, width_mm: 0.25 }
    }
}

/// A wire curve read from a file or built for export.
#[derive(Clone, Debug, PartialEq)]
pub struct WireCurve {
    pub name: String,
    pub shape: WireShape,
    pub presentation: WireCurvePresentation,
}

/// One curve entity and its geometry when reading a wire set.
#[derive(Clone, Debug, PartialEq)]
pub struct WireCurveEntry {
    pub entity_id: u64,
    pub curve: WireCurve,
}

/// Items that are wireframe geometry in a shape representation.
pub fn is_wireframe_item(name: &str) -> bool {
    matches!(name, "GEOMETRIC_CURVE_SET" | "LINE" | "CIRCLE" | "ELLIPSE" | "POLYLINE" | "TRIMMED_CURVE") || name.contains("B_SPLINE_CURVE")
}

fn entity(ex: &Exchange, id: u64) -> R<&Entity> {
    ex.get(id).ok_or_else(|| format!("#{id}: missing entity"))
}

fn part_name(ex: &Exchange, id: u64) -> String {
    ex.get(id).and_then(|e| e.params().first()).and_then(Param::as_str).unwrap_or("").trim().to_string()
}

/// Reads wire curves from a GEOMETRIC_CURVE_SET or a single curve entity.
pub fn read_wire_item(ex: &Exchange, item: u64, units: Units) -> R<Vec<WireCurve>> {
    read_wire_entries(ex, item, units).map(|v| v.into_iter().map(|e| e.curve).collect())
}

/// Like [`read_wire_item`], with each curve's STEP entity id (for `STYLED_ITEM` lookup).
pub fn read_wire_entries(ex: &Exchange, item: u64, units: Units) -> R<Vec<WireCurveEntry>> {
    let e = entity(ex, item)?;
    if e.name() == "GEOMETRIC_CURVE_SET" {
        let curves = e.params().get(1).and_then(Param::as_list).ok_or("GEOMETRIC_CURVE_SET without elements")?;
        if curves.len() > MAX_SET_CURVES {
            return Err(format!("GEOMETRIC_CURVE_SET with {} curves", curves.len()));
        }
        let mut reader = Reader::new(ex, units);
        let mut out = Vec::new();
        for c in curves {
            let id = c.as_ref_id().ok_or("curve set element")?;
            // A curve that can't be read is left out; the set's other curves still come in.
            if let Ok(Some(w)) = read_single(&mut reader, ex, id) {
                out.push(WireCurveEntry { entity_id: id, curve: w });
            }
        }
        return Ok(out);
    }
    if is_wireframe_item(e.name()) {
        let mut reader = Reader::new(ex, units);
        return read_single(&mut reader, ex, item).map(|o| o.into_iter().map(|curve| WireCurveEntry { entity_id: item, curve }).collect());
    }
    Err(format!("not a wireframe item: {}", e.name()))
}

fn read_single(reader: &mut Reader, ex: &Exchange, id: u64) -> R<Option<WireCurve>> {
    let curve = reader.curve(id)?;
    let name = part_name(ex, id);
    let shape = resolve_curve(&curve).ok_or_else(|| format!("curve #{id}: unsupported wire geometry"))?;
    Ok(Some(WireCurve { name, shape, presentation: WireCurvePresentation::default() }))
}

/// Parses `CURVE_STYLE` presentation referenced from a `STYLED_ITEM` style list.
pub fn read_curve_presentation(ex: &Exchange, styles: Option<&Param>, length_to_mm: f64) -> R<Option<(WireCurvePresentation, bool)>> {
    let mut queue: Vec<u64> = match styles {
        Some(Param::List(v)) => v.iter().filter_map(Param::as_ref_id).collect(),
        Some(Param::Ref(r)) => vec![*r],
        _ => return Ok(None),
    };
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = queue.pop() {
        if seen.len() > 64 || !seen.insert(id) {
            continue;
        }
        let e = entity(ex, id)?;
        if e.name() == "PRESENTATION_STYLE_ASSIGNMENT" || e.name() == "PRESENTATION_STYLE_BY_CONTEXT" {
            if let Some(list) = e.params().first().and_then(Param::as_list) {
                queue.extend(list.iter().filter_map(Param::as_ref_id));
            }
            continue;
        }
        if e.name() == "CURVE_STYLE" {
            let p = e.params();
            let (font, unknown_font) = p
                .get(1)
                .and_then(Param::as_ref_id)
                .and_then(|fid| ex.get(fid))
                .map(|fe| {
                    let name = fe.params().first().and_then(Param::as_str).unwrap_or("");
                    StepCurveFont::from_step_name(name)
                })
                .unwrap_or((StepCurveFont::Continuous, false));
            let width_mm = positive_length_measure(p.get(2), length_to_mm).unwrap_or(0.25);
            let color = p.get(3).and_then(Param::as_ref_id).and_then(|cid| colour_rgb(ex, cid));
            return Ok(Some((WireCurvePresentation { color, font, width_mm }, unknown_font)));
        }
        for r in &e.records {
            for p in &r.params {
                walk_param_refs(p, &mut queue, 0);
            }
        }
    }
    Ok(None)
}

fn walk_param_refs(p: &Param, queue: &mut Vec<u64>, depth: usize) {
    match p {
        Param::Ref(r) => queue.push(*r),
        Param::List(v) | Param::Typed(_, v) if depth < 4 => v.iter().for_each(|x| walk_param_refs(x, queue, depth + 1)),
        _ => {}
    }
}

fn positive_length_measure(p: Option<&Param>, length_to_mm: f64) -> Option<f64> {
    let scale = if length_to_mm.is_finite() && length_to_mm > 0.0 { length_to_mm } else { 1.0 };
    match p {
        Some(Param::Typed(name, v)) if name == "POSITIVE_LENGTH_MEASURE" => {
            v.first().and_then(Param::as_f64).filter(|x| x.is_finite() && *x > 0.0).map(|x| x * scale)
        }
        Some(Param::Real(x)) if x.is_finite() && *x > 0.0 => Some(*x * scale),
        _ => None,
    }
}

fn colour_rgb(ex: &Exchange, id: u64) -> Option<[f32; 3]> {
    let e = ex.get(id)?;
    let p = e.params();
    match e.name() {
        "COLOUR_RGB" => {
            let c = |i: usize| p.get(i).and_then(Param::as_f64).map(|x| x.clamp(0.0, 1.0) as f32);
            Some([c(1)?, c(2)?, c(3)?])
        }
        "DRAUGHTING_PRE_DEFINED_COLOUR" => {
            let named = p.first().and_then(Param::as_str).unwrap_or("");
            Some(match named {
                "red" => [1.0, 0.0, 0.0],
                "green" => [0.0, 1.0, 0.0],
                "blue" => [0.0, 0.0, 1.0],
                "yellow" => [1.0, 1.0, 0.0],
                "magenta" => [1.0, 0.0, 1.0],
                "cyan" => [0.0, 1.0, 1.0],
                "black" => [0.0, 0.0, 0.0],
                _ => [1.0, 1.0, 1.0],
            })
        }
        _ => None,
    }
}

/// Writes a `STYLED_ITEM` with `CURVE_STYLE` (font, width, colour) on `item`.
pub fn write_curve_styled_item(w: &mut Writer, item: u64, presentation: &WireCurvePresentation, colour_name: &str) -> u64 {
    let s = |t: &str| Param::Str(t.to_string());
    let r = |id: u64| Param::Ref(id);
    let WireCurvePresentation { color, font, width_mm } = presentation;
    let rgb = color.unwrap_or([0.25, 0.35, 0.85]);
    let rgb = [rgb[0].clamp(0.0, 1.0) as f64, rgb[1].clamp(0.0, 1.0) as f64, rgb[2].clamp(0.0, 1.0) as f64];
    let width_mm = if width_mm.is_finite() && *width_mm > 0.0 { *width_mm } else { 0.25 };
    let colour = w.add_distinct("COLOUR_RGB", &[s(colour_name), Param::Real(rgb[0]), Param::Real(rgb[1]), Param::Real(rgb[2])]);
    let font_ent = w.add_distinct("DRAUGHTING_PRE_DEFINED_CURVE_FONT", &[s(font.step_name())]);
    let curve_style =
        w.add_distinct("CURVE_STYLE", &[s(""), r(font_ent), Param::Typed("POSITIVE_LENGTH_MEASURE".into(), vec![Param::Real(width_mm)]), r(colour)]);
    let psa = w.add_distinct("PRESENTATION_STYLE_ASSIGNMENT", &[Param::List(vec![Param::Ref(curve_style)])]);
    w.add_distinct("STYLED_ITEM", &[s("curve"), Param::List(vec![Param::Ref(psa)]), r(item)])
}

/// Maps a STEP curve to a wire shape when possible.
pub fn resolve_curve(curve: &Curve) -> Option<WireShape> {
    match curve {
        Curve::Trimmed { basis, trim_1, trim_2, sense, .. } => {
            let (a, b) = trim_endpoints(basis.as_ref(), trim_1, trim_2, *sense)?;
            if let Curve::Line { .. } = basis.as_ref() {
                return Some(WireShape::Line { start: a, end: b });
            }
            if let Curve::Circle { position, radius } = basis.as_ref()
                && let Some(mid) = arc_midpoint(*position, *radius, a, b)
            {
                return Some(WireShape::Arc { start: a, through: mid, end: b });
            }
            Some(WireShape::Line { start: a, end: b })
        }
        Curve::Line { origin, direction, magnitude } => {
            let end = add3(*origin, scale_vec(*direction, *magnitude));
            Some(WireShape::Line { start: *origin, end })
        }
        Curve::Polyline(pts) if pts.len() >= 2 => Some(WireShape::Polyline(pts.clone())),
        Curve::BSpline(b) => bspline_to_spline(b),
        _ => None,
    }
}

fn trim_endpoints(basis: &Curve, t1: &[Trim], t2: &[Trim], sense: bool) -> Option<(P3, P3)> {
    let a = trim_point(basis, t1)?;
    let b = trim_point(basis, t2)?;
    Some(if sense { (a, b) } else { (b, a) })
}

fn trim_point(basis: &Curve, trims: &[Trim]) -> Option<P3> {
    // The first trim names the end, whether as a point or as a parameter on the basis.
    match trims.first()? {
        Trim::Point(p) => Some(*p),
        Trim::Parameter(u) => basis.point(*u),
    }
}

fn arc_midpoint(position: Placement, radius: f64, a: P3, b: P3) -> Option<P3> {
    if !(radius.is_finite() && radius > 0.0) {
        return None;
    }
    let o = position.origin;
    let x = position.ref_direction;
    let y = position.y();
    let au = angle_on_plane(sub3(a, o), x, y);
    let bu = angle_on_plane(sub3(b, o), x, y);
    let mid = au + 0.5 * angle_delta(au, bu);
    Some(position.at(radius * det::cos(mid), radius * det::sin(mid), 0.0))
}

fn angle_on_plane(v: P3, x: P3, y: P3) -> f64 {
    det::atan2(dot3(v, y), dot3(v, x))
}

fn angle_delta(a: f64, b: f64) -> f64 {
    let mut d = b - a;
    while d <= -std::f64::consts::PI {
        d += std::f64::consts::TAU;
    }
    while d > std::f64::consts::PI {
        d -= std::f64::consts::TAU;
    }
    d
}

fn bspline_to_spline(b: &BSplineCurve) -> Option<WireShape> {
    // Cubic spans end to end (every inner knot of multiplicity three, as `bezier_spans_bspline`
    // writes a spline): the points at the knots are the spline's own fit points, so the curve
    // comes back as it was written.
    let inner = b.multiplicities.get(1..b.multiplicities.len().saturating_sub(1)).unwrap_or_default();
    if b.degree == 3 && b.weights.is_none() && (3..=MAX_POLYLINE_POINTS).contains(&b.knots.len()) && inner.iter().all(|m| *m == 3) {
        let fit = b.knots.iter().map(|t| b.point(*t)).collect::<Option<Vec<_>>>()?;
        return Some(WireShape::Spline { fit });
    }
    let (lo, hi) = b.domain()?;
    let n = b.points.len().clamp(3, 64);
    let mut fit = Vec::with_capacity(n);
    for i in 0..n {
        let t = lo + (hi - lo) * (i as f64) / ((n - 1).max(1) as f64);
        fit.push(b.point(t)?);
    }
    Some(WireShape::Spline { fit })
}

fn add3(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub3(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn scale_vec(v: P3, s: f64) -> P3 {
    [v[0] * s, v[1] * s, v[2] * s]
}

fn cross3(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalize(v: P3) -> Option<P3> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 { Some(scale_vec(v, 1.0 / l)) } else { None }
}

/// Writes curves as a wireframe shape representation linked to `parent_srep`.
pub fn write_wireframe(w: &mut Writer, ctx: u64, parent_srep: u64, product_name: &str, curves: &[WireCurve], styled: &mut Vec<u64>) -> R<()> {
    if curves.is_empty() {
        return Ok(());
    }
    let (ids, paint) = {
        let mut gw = GeomWriter::new(w);
        let mut ids = Vec::new();
        let mut paint = Vec::new();
        for c in curves {
            let id = write_shape(&mut gw, &c.shape)?;
            ids.push(id);
            paint.push((id, c.presentation.clone(), c.name.clone()));
        }
        (ids, paint)
    };
    let s = |t: &str| Param::Str(t.to_string());
    let set = w.add_distinct("GEOMETRIC_CURVE_SET", &[s(product_name), Param::List(ids.iter().map(|i| Param::Ref(*i)).collect())]);
    let rep = w.add_distinct(
        "GEOMETRICALLY_BOUNDED_WIREFRAME_SHAPE_REPRESENTATION",
        &[s(product_name), Param::List(vec![Param::Ref(set)]), Param::Ref(ctx)],
    );
    w.add_distinct("SHAPE_REPRESENTATION_RELATIONSHIP", &[s(""), s(""), Param::Ref(parent_srep), Param::Ref(rep)]);
    for (id, presentation, name) in paint {
        let label = if name.trim().is_empty() { "curve".to_string() } else { name };
        styled.push(write_curve_styled_item(w, id, &presentation, &label));
    }
    Ok(())
}

/// Writes one curve entity for a [`WireShape`].
pub fn write_shape(gw: &mut GeomWriter, shape: &WireShape) -> R<u64> {
    Ok(gw.curve(&shape_to_curve(shape)?))
}

fn shape_to_curve(shape: &WireShape) -> R<Curve> {
    Ok(match shape {
        WireShape::Line { start, end } => trimmed_line(*start, *end),
        WireShape::Arc { start, through, end } => trimmed_arc(*start, *through, *end)?,
        WireShape::Spline { fit } => Curve::BSpline(Box::new(spline_to_bspline(fit)?)),
        WireShape::Bspline(b) => Curve::BSpline(Box::new(b.clone())),
        WireShape::Polyline(pts) => {
            if pts.len() < 2 || pts.len() > MAX_POLYLINE_POINTS {
                return Err("polyline points".into());
            }
            Curve::Polyline(pts.clone())
        }
    })
}

fn trimmed_line(start: P3, end: P3) -> Curve {
    let d = sub3(end, start);
    let mag = (dot3(d, d)).sqrt();
    let direction = if mag > 0.0 { scale_vec(d, 1.0 / mag) } else { [1.0, 0.0, 0.0] };
    let basis = Curve::Line { origin: start, direction, magnitude: mag.max(1e-12) };
    Curve::Trimmed {
        basis: Arc::new(basis),
        trim_1: vec![Trim::Point(start)],
        trim_2: vec![Trim::Point(end)],
        sense: true,
        preference: TrimPreference::Cartesian,
    }
}

fn trimmed_arc(start: P3, through: P3, end: P3) -> R<Curve> {
    let (position, radius, t0, t1) = circle_through_three(start, through, end)?;
    let basis = Curve::Circle { position, radius };
    Ok(Curve::Trimmed {
        basis: Arc::new(basis),
        trim_1: vec![Trim::Parameter(t0)],
        trim_2: vec![Trim::Parameter(t1)],
        sense: true,
        preference: TrimPreference::Parameter,
    })
}

fn circle_through_three(a: P3, b: P3, c: P3) -> R<(Placement, f64, f64, f64)> {
    let center = circumcenter(a, b, c).ok_or("arc points are collinear")?;
    let ab = sub3(b, a);
    let ac = sub3(c, a);
    let z = normalize(cross3(ab, ac)).ok_or("arc normal")?;
    let x = normalize(sub3(a, center)).ok_or("arc axis")?;
    let position = Placement { origin: center, axis: z, ref_direction: x };
    let y = position.y();
    let ra = sub3(a, center);
    let radius = (ra[0] * ra[0] + ra[1] * ra[1] + ra[2] * ra[2]).sqrt().max(1e-9);
    let t0 = angle_on_plane(sub3(a, center), x, y);
    let tm = angle_on_plane(sub3(b, center), x, y);
    let t1 = angle_on_plane(sub3(c, center), x, y);
    let (t0, t1) = ordered_arc_params(t0, tm, t1);
    Ok((position, radius, t0, t1))
}

fn ordered_arc_params(a: f64, mid: f64, b: f64) -> (f64, f64) {
    if (mid - a).rem_euclid(std::f64::consts::TAU) <= (b - a).rem_euclid(std::f64::consts::TAU) { (a, b) } else { (b, a) }
}

fn circumcenter(a: P3, b: P3, c: P3) -> Option<P3> {
    let ab = sub3(b, a);
    let ac = sub3(c, a);
    let abxac = cross3(ab, ac);
    let denom = 2.0 * dot3(abxac, abxac);
    if denom.abs() <= 1e-18 {
        return None;
    }
    let ab2 = dot3(ab, ab);
    let ac2 = dot3(ac, ac);
    let cx = cross3(abxac, ab);
    let cy = cross3(ac, abxac);
    let center = add3(add3(a, scale_vec(cx, ac2 / denom)), scale_vec(cy, ab2 / denom));
    center.iter().all(|x| x.is_finite()).then_some(center)
}

fn spline_to_bspline(fit: &[P3]) -> R<BSplineCurve> {
    let n = fit.len();
    if n < 3 {
        return Err("spline needs at least three points".into());
    }
    let degree = 3.min(n - 1);
    let (knots, multiplicities) = clamped_knots(n, degree);
    Ok(BSplineCurve {
        degree,
        points: fit.to_vec(),
        weights: None,
        knots,
        multiplicities,
        form: CurveForm::Unspecified,
        closed: Logical::False,
        self_intersect: Logical::Unknown,
        knot_spec: KnotSpec::Unspecified,
    })
}

/// Cubic Bezier spans laid end to end as one B-spline that is exactly those spans: each joint
/// between two spans a knot of multiplicity three, the spans one knot step each.
pub fn bezier_spans_bspline(spans: &[[P3; 4]]) -> R<BSplineCurve> {
    let Some(first) = spans.first() else {
        return Err("a spline needs at least one span".into());
    };
    if !spans.iter().flatten().flatten().all(|c| c.is_finite()) {
        return Err("a spline's spans must be finite".into());
    }
    let mut points = first.to_vec();
    for [_, b, c, d] in spans.iter().skip(1) {
        points.extend([*b, *c, *d]);
    }
    let knots = (0..=spans.len()).map(|i| i as f64).collect();
    let mut multiplicities = vec![4];
    multiplicities.extend(std::iter::repeat_n(3, spans.len().saturating_sub(1)));
    multiplicities.push(4);
    Ok(BSplineCurve {
        degree: 3,
        points,
        weights: None,
        knots,
        multiplicities,
        form: CurveForm::Unspecified,
        closed: Logical::False,
        self_intersect: Logical::Unknown,
        knot_spec: KnotSpec::Unspecified,
    })
}

fn clamped_knots(n: usize, degree: usize) -> (Vec<f64>, Vec<usize>) {
    let interior = n.saturating_sub(degree).saturating_sub(1);
    let mut knots = vec![0.0];
    knots.extend((1..=interior).map(|i| i as f64 / (interior + 1) as f64));
    knots.push(1.0);
    let mut multiplicities = vec![degree + 1];
    multiplicities.extend(std::iter::repeat_n(1, interior));
    multiplicities.push(degree + 1);
    (knots, multiplicities)
}
