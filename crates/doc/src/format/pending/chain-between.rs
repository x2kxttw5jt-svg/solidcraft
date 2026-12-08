//! Fillet, chamfer, shell, draft and offset face may store `edge_chain_between` / `face_chain_between` segments:
//! each segment keeps start and end pick positions, the rule active when it was taken, and
//! `side.alt_path` on closed loops. Older releases refuse designs that carry these fields until
//! they are updated.
