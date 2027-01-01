//! Router (docs/router.md): opens a file in the right app, in whichever
//! system on this PC has it, and shows each system's files here. What it can
//! be asked is in `order.rs`.

mod carry;
mod choice;
mod copy;
mod entry;
mod exec;
mod folders;
mod link;
mod lock;
mod mount;
mod notice;
mod order;
mod parcel;
mod places;
mod router;
mod stamp;
mod system;
mod types;

use std::process::ExitCode;

use crate::order::Order;

fn main() -> ExitCode {
    losos_words::Words::speak_environment();
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let Some(order) = Order::parse(&words) else {
        eprintln!(
            "usage: losos-router open [--with APP] [--always] FILE... | apps FILE \
             | default TYPE APP | systems | files KEY | close SYSTEM | busy SYSTEM | in SYSTEM APP [FILE] \
             | put SYSTEM PATH"
        );
        return ExitCode::from(2);
    };
    order.obey()
}
