//! No frame of the window makes a peer connection: it would reach the network past every content
//! policy. The app has no use for one, and a bot's page in a frame of its own, or a frame that the
//! page makes, gets this before any script of its own runs.

use tauri::Runtime;
use tauri::plugin::{self, TauriPlugin};

/// Runs in every frame before its page: what makes a peer connection is gone, for good.
pub const NO_PEERS: &str = r#"(() => {
  for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCIceTransport",
      "RTCDtlsTransport", "RTCSctpTransport", "RTCRtpSender", "RTCRtpReceiver",
      "RTCRtpTransceiver", "RTCDataChannel", "RTCSessionDescription", "RTCIceCandidate"]) {
    try { Object.defineProperty(window, name, { value: undefined, configurable: false, writable: false }); } catch (_) {}
  }
})();"#;

pub fn none<R: Runtime>() -> TauriPlugin<R> {
    plugin::Builder::new("peers")
        .js_init_script_on_all_frames(NO_PEERS)
        .build()
}
