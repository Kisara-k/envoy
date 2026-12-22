//! Requests to Envoy's Assistant, independent of any window. [`Assist`] is the saved queue: what
//! was asked, how far it got, what it needs and which recorded changes it made. A [`Worker`] carries
//! a request out; the queue itself calls no model and changes nothing in Envoy.
//!
//! [`Assistant`] is the worker that does.
//!
//! Request texts and transcripts are kept in `requests.db` in the data folder and are never logged.

mod assistant;
mod guard;
mod requests;
mod tools;

pub use assistant::Assistant;
pub use requests::*;
