//! The push daemon: it hears the gateway's outbound hooks, applies the rules of when the phone
//! rings and sends encrypted Web Push to the relay. `docs/push.md` is its contract.

pub mod home;
pub mod hooks;
pub mod rules;
pub mod webpush;
