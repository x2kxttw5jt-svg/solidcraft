//! Coordinate system methods: `FeatureKind::CoordinateSystem` saves a `method` tag and that
//! method's fields beside `color`. The methods and their fields: `inferred` (`selection`, a list
//! of references), `origin_x_point_y_point` (`origin`, `x_point`, `y_point`),
//! `x_axis_y_axis_origin` (`origin`, `x_axis`, `y_axis`, `x_flip`, `y_flip`),
//! `z_axis_x_axis_origin` (`origin`, `z`, `z_dir`, `z_flip`, `x`, `x_dir`, `x_flip`),
//! `z_axis_y_axis_origin` (`origin`, `z`, `z_dir`, `z_flip`, `y`, `y_dir`, `y_flip`),
//! `plane_vector` (`plane`, `vector`, `origin`, `vector_flip`), `three_planes` (`x_plane`,
//! `y_plane`, `z_plane`), `object_csys` (`object`), `absolute` (no fields), and `dynamic` and
//! `offset_csys` (`reference`, a coordinate system's name, and `translate` and `rotate`, three
//! expressions each: lengths along the reference's axes and turns about its X, then Y, then Z).
//! Flips and absent options are left out. A coordinate system saved without `method` is read as
//! `z_axis_x_axis_origin`, so older designs open as they are. The last release warns about the
//! newer format number and keeps a coordinate system with a `method` as a feature it can't read,
//! opening what it can read and keeping the rest.
