//! A coordinate system's own Origin folder (its O point, X/Y/Z axes and XY/XZ/YZ planes) is
//! hidden by default, as a component's is. The ones shown are saved in the design's visibility
//! as `shown_frames`: a list of `[placement path, coordinate system feature id]` pairs (the path
//! is empty for a coordinate system of the design itself). One item hidden on its own is saved
//! in `hidden_origin` by its datum key (`cs:<feature id>/XY`, or `o:<ids>/cs:<feature id>/XY`),
//! as an origin item is. Older designs have neither: every coordinate system's items stay
//! hidden, and they round-trip as they are. The last release warns about the newer format
//! number, opens what it can read and keeps the rest (it ignores `shown_frames`, so the items
//! stay hidden there).
