//! # rust-drills
//!
//! Failing tests for *The rgctl Field Course*. Every function below is a `todo!()`.
//! Your job: replace the `todo!()` with an implementation, then make the test pass.
//!
//! ```bash
//! cd learning/exercises/rust-drills
//! cargo test                # everything (all fail at first — that's correct)
//! cargo test s01            # just stage 1
//! cargo test s03_1          # just one drill
//! ```
//!
//! Rules of the game:
//!
//! 1. **Don't change the test assertions.** They encode the contract. If you think a test is wrong,
//!    that instinct is valuable — write down why, then check against `../SOLUTIONS.md` and the real
//!    rgctl code it's modelled on.
//! 2. **Don't add dependencies.** Everything here is `std` only, on purpose.
//! 3. Read the doc comment on each drill: it names the rgctl file the pattern comes from.
//! 4. Stuck for 20 minutes? Look at `../SOLUTIONS.md` — but then delete your copy and retype it from
//!    memory. Retyping is where the learning happens, not reading.
//!
//! Module map: `s` = Rust track stages, `kg` = knowledge-graph track stages.

pub mod kg01_degree;
pub mod kg02_schema;
pub mod kg03_reachability;
pub mod kg04_resolution;
pub mod kg05_storage;
pub mod kg06_cfg;
pub mod s01_ownership;
pub mod s02_enums;
pub mod s03_traits;
pub mod s04_iterators;
pub mod s05_concurrency;
pub mod s06_perf;
