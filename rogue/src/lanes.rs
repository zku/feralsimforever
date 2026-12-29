//! The cat plays sixteen fights at a time; the rogue plays them one by one, so there is nothing to prepare here.
use crate::apl::{Action, Range};
#[derive(Clone, Debug)]
pub struct LaneProgram;
impl LaneProgram { pub fn new(_: &[(Action, Range)]) -> LaneProgram { LaneProgram } }
