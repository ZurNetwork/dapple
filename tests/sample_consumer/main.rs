//! The sample consumer: an invented application, a kennel's pedigree cards, that runs every row
//! of one written sample through dapple's public surface and nothing else.
//!
//! It lives outside `src/`, so it compiles against the public API only: no `pub(crate)` item and
//! no test hook of the library is within its reach. Each row of the sample is its own test, so a
//! failure names the row.

mod hydration;
mod kennel;
mod limits;
mod objectives;
mod rules;
mod search;
mod taxonomy;
