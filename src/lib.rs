//! Cartonization: choose cartons for orders with a simple 3D layer heuristic.
//! The heuristic is not optimal. All geometry uses integer millimetres and grams.

pub mod csv;
pub mod layer;
pub mod mix;
pub mod model;
pub mod orient;
pub mod report;
pub mod select;
pub mod verify;
