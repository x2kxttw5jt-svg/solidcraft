//! A Coordinate System may be saved with `method` `axes`: its `origin` (a reference, as the other
//! methods save it), `axes` (`zx`, `zy` or `xy`: which two axes are given) and `first` and `second`,
//! each a direction by one of the shared vector methods (`method`: axis, components, two_points,
//! along, tangent, normal, normal_at, and `reverse`), as an Extrude's `along` or a Draft's
//! `pull_vector` is saved. The second axis is laid square to the first when the frame is worked out;
//! two parallel ones make the coordinate system fail to evaluate, with a message, as the other
//! methods do. The other methods keep their fields and read as they did, and an older design has
//! no `axes` method. The last release opens a design that has one with a newer-format warning and
//! keeps the coordinate system as a feature it can't read.

#[cfg(test)]
mod tests {
    use crate::construct::GeoRef;
    use crate::csys::{CsysAxes, CsysMethod};
    use crate::{VectorDef, VectorMethod};
    use cad_values::Vec3;

    #[test]
    fn a_coordinate_system_by_two_axes_round_trips() {
        let saved = serde_json::json!({
            "method": "axes",
            "origin": {"type": "point", "p": [1.0, 2.0, 3.0]},
            "axes": "zx",
            "first": {"method": "normal", "face": {"type": "face", "at": [35.0, 15.0, 15.0]}, "reverse": true},
            "second": {"method": "along", "of": {"type": "edge", "at": [30.0, 15.0, 20.0]}},
        });
        let m: CsysMethod = serde_json::from_value(saved.clone()).unwrap();
        let CsysMethod::Axes { origin, axes, first, second } = &m else { panic!("expected the axes method: {m:?}") };
        assert_eq!(*origin, GeoRef::Point { p: Vec3::new(1.0, 2.0, 3.0) });
        assert_eq!(*axes, CsysAxes::ZX);
        assert_eq!(
            **first,
            VectorDef {
                method: VectorMethod::Normal { face: GeoRef::Face { at: Vec3::new(35.0, 15.0, 15.0), name: None, body: None } },
                reverse: true,
            }
        );
        assert!(matches!(second.method, VectorMethod::Along { .. }) && !second.reverse);
        assert_eq!(serde_json::to_value(&m).unwrap(), saved);
        // Its picks are the ones a copy remaps.
        assert_eq!(m.refs().len(), 3);
    }
}
