//! [`TrimCurves`] may store a `chain` of [`CurveRef`] entries (model curves and cross-sketch
//! curves), not only legacy `curves` ids of one sketch. Loading still accepts `{sketch, curves}`.

use solidcraft_doc::{CurveRef, PathEntry, SketchId, TrimCurves};

#[test]
fn legacy_trim_curves_json() {
    let c: TrimCurves = serde_json::from_str(r#"{"sketch":1,"curves":["a","b"]}"#).unwrap();
    assert_eq!(
        c.entries(),
        vec![PathEntry::OfPathSketch("a".into()), PathEntry::OfPathSketch("b".into())]
    );
    assert_eq!(c.sketch, SketchId(1));
}

#[test]
fn chain_trim_curves_json() {
    let c: TrimCurves = serde_json::from_str(
        r#"{"sketch":1,"chain":[{"model_curve":4},{"sketch":0,"curve":"x"}]}"#,
    )
    .unwrap();
    assert_eq!(c.entries().len(), 2);
    assert!(matches!(c.entries()[0], CurveRef::OfModelCurve { model_curve: 4 }));
}