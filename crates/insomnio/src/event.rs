//def what an event contains
// so there's 3 ways of recording an event, 
// 1) explicit, 2) scoped, 3) and procedural macros

use std::time::Instant;

#[derive(Debug)]
pub struct Event {
    pub(crate) name: &'static str, //lifetimes are hard :< 
    pub(crate) timestamp: Instant, 
    pub(crate) kind: EventKind, 
    // the stats its taking, ram or sum
}

#[derive(Debug)]
pub enum EventKind { Instant (std::time::Instant), Duration (std::time::Duration), Counter (u32) }