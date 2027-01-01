//! The push daemon: it hears the gateway's outbound hooks, applies the rules of when the phone
//! rings and sends encrypted Web Push to the relay. `docs/push.md` is its contract.

pub mod daemon;
pub mod fake_relay;
pub mod home;
pub mod hooks;
pub mod http;
pub mod rules;
pub mod sender;
pub mod webpush;
