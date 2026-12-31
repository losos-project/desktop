//! What an opened app came to, in the words that every platform's results
//! have (docs/app-trial.md).

pub mod app;
pub mod result;
pub mod seen;
pub mod way;

use std::error::Error;

/// Every failure here ends the job, and only has to be read.
pub type Failure = Box<dyn Error + Send + Sync>;
