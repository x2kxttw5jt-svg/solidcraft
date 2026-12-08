//! Where a curve meets one face of a body: the points the curve crosses or touches the face
//! (the kernel's [`solidcore::intersect::api_intersectors::intersect_curve_face`], its hits
//! kept where the face's boundary holds them). Ops checks the inputs, keeps the points on the
//! asked part of the curve and converts.

use solidcore::curve::from_parameters::from_parameters;
use solidcore::error::intersect::IntersectFailure;
use solidcore::intersect::api_intersectors;
use solidcore::SolidError;
use solidcore_record::brep::{check_curve, Budget, Curve};

use crate::session::with_body;
use crate::{order, Body, Error, Order, Result};

/// The points where `curve` over `interval` (of the record's parameter, an edge's interval on
/// its curve) meets face `face` (in `order`) of `body`, in the order the kernel finds them. A
/// part of the curve lying on the face gives no point. A point is kept when the curve's part
/// over `interval` passes within `tolerance` of it, so a full circle or an unbounded line asked
/// over a piece of itself gives that piece's points only.
///
/// # Errors
/// [`Error::Argument`] for a face past the body's, an interval not finite and increasing, a
/// tolerance not finite and positive, or a curve the record or the kernel's constructors refuse;
/// the kernel's errors otherwise.
pub fn curve_face_points(
    body: &Body,
    order: &Order,
    face: usize,
    curve: &Curve,
    interval: [f64; 2],
    tolerance: f64,
) -> Result<Vec<[f64; 3]>> {
    let f = order::face(order, face)?;
    let [lo, hi] = interval;
    if !(tolerance.is_finite() && tolerance > 0.0 && lo.is_finite() && hi.is_finite() && lo < hi) {
        return Err(Error::Argument);
    }
    if check_curve(curve, &mut Budget::input()).is_err() {
        return Err(Error::Argument);
    }
    let record = solidcore_convert::curve(curve).map_err(|_| Error::Argument)?;
    let found: Vec<[f64; 3]> = with_body("curve_face::curve_face_points", body, |k, b| {
        let made = match from_parameters(k, &record, interval) {
            Ok(made) => made,
            Err(SolidError::InvalidInput { .. }) => return Ok(Err(Error::Argument)),
            Err(e) => return Err(e),
        };
        let hits = match api_intersectors::intersect_curve_face(k, &made.curve, b, f) {
            Ok(hits) => hits,
            Err(e)
                if matches!(
                    e.intersect_failure(),
                    Some(IntersectFailure::NoIntersection)
                ) =>
            {
                return Ok(Ok(Vec::new()));
            }
            Err(SolidError::InvalidInput { .. }) => return Ok(Err(Error::Argument)),
            Err(e) => return Err(e),
        };
        Ok(Ok(hits.points.iter().map(|p| [p.x, p.y, p.z]).collect()))
    })??;
    // The kernel solves over the made curve's natural interval, which for a circle or a line is
    // more than the piece asked for: keep the points on the piece.
    let mut out = Vec::new();
    for p in found {
        if let Some(on) = crate::curve::closest_point_over(curve, interval, p, tolerance)? {
            if within(on.point, p, tolerance) {
                out.push(p);
            }
        }
    }
    Ok(out)
}

/// Whether `a` and `b` lie within `tolerance` of each other.
#[allow(
    clippy::float_arithmetic,
    reason = "a distance test against the caller's tolerance, not geometry made"
)]
fn within(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
    let d2: f64 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
    d2 <= tolerance * tolerance
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcore_record::brep::Curve;

    fn unit_box() -> (Body, Order) {
        crate::session::set_thread_fixes(solidcore::kernel::UpstreamFixes::NAMES.iter().copied())
            .expect("fixes");
        let body = crate::make_box([0.0; 3], [10.0, 10.0, 10.0]).expect("box");
        let (_, order) = body.to_record().expect("record");
        (body, order)
    }

    #[test]
    fn a_line_through_a_box_meets_its_top_face_once() {
        let (body, order) = unit_box();
        let line = Curve::Line {
            start: [5.0, 5.0, -5.0],
            end: [5.0, 5.0, 15.0],
        };
        let mut met = Vec::new();
        for face in 0..order.faces.len() {
            met.extend(
                curve_face_points(&body, &order, face, &line, [0.0, 1.0], 1e-6).expect("points"),
            );
        }
        assert_eq!(met.len(), 2, "{met:?}");
        assert!(
            met.iter().any(|p| (p[2] - 10.0).abs() < 1e-6) && met.iter().any(|p| p[2].abs() < 1e-6)
        );
    }

    #[test]
    fn a_line_short_of_the_box_meets_nothing() {
        let (body, order) = unit_box();
        let line = Curve::Line {
            start: [5.0, 5.0, 12.0],
            end: [5.0, 5.0, 20.0],
        };
        for face in 0..order.faces.len() {
            assert!(
                curve_face_points(&body, &order, face, &line, [0.0, 1.0], 1e-6)
                    .expect("points")
                    .is_empty()
            );
        }
    }

    #[test]
    fn bad_inputs_are_refused() {
        let (body, order) = unit_box();
        let line = Curve::Line {
            start: [0.0; 3],
            end: [1.0, 0.0, 0.0],
        };
        assert!(curve_face_points(&body, &order, 99, &line, [0.0, 1.0], 1e-6).is_err());
        assert!(curve_face_points(&body, &order, 0, &line, [1.0, 0.0], 1e-6).is_err());
        assert!(curve_face_points(&body, &order, 0, &line, [0.0, 1.0], f64::NAN).is_err());
    }
}
