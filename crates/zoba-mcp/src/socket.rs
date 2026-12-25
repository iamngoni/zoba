//
//  Zoba
//  socket.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The private way between Zoba and the agents' sides, which only the person using
//! this computer can come through. Each system has its own kind.

#[cfg_attr(unix, path = "socket/unix.rs")]
#[cfg_attr(windows, path = "socket/windows.rs")]
mod system;

pub(crate) use self::system::{Listener, Stream, clear, open, way_in};

/// A number for some bytes, the same in every Zoba there will be.
fn short(bytes: &[u8]) -> u64 {
    // FNV-1a.
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
