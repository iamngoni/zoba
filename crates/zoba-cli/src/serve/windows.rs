//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What tells a Zoba without a window to stop on Windows: Ctrl and C, closing
//! the command line it runs in, and logging off.

pub(super) use zoba_windows::when_told_to_stop as when_told;
