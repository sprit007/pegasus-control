//! Stage 1 protocol core. Only captured polling transactions are exposed for
//! hardware writes in the CLI. Other encoders are offline previews until
//! validated on the physical mouse.
pub mod protocol;
pub mod settings;
pub mod macros;
mod fixtures;
#[cfg(windows)]
pub mod transport;

pub mod buttons;
pub mod monitor;
pub mod editor;

pub mod recording;

pub mod profiles;

pub mod research;

#[cfg(windows)]
pub mod raw_input;

pub mod chords;
pub mod macro_files;

pub mod bluetooth;

pub mod dashboard;
