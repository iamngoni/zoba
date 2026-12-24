//
//  Zoba
//  left.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The panel on the left: pages, layers, and the agents at work.

mod agents;
mod layers;
mod pages;

pub use self::{
    agents::{Agents, Wish as AgentsWish},
    layers::{Layers, Leave as LayersLeave},
    pages::{Leave as PagesLeave, Pages},
};
