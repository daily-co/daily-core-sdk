use serde::{Deserialize, Serialize};

/// The network stats of the call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct NetworkStats {
    /// From 0 (worst) to 100 (best).
    pub quality: u32,
    pub threshold: NetworkThreshold,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_threshold: Option<NetworkThreshold>,
    pub stats: NetworkDetailedStats,
}

/// How good the network is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum NetworkThreshold {
    Good,
    Low,
    VeryLow,
    /// A threshold this version doesn't know.
    #[serde(other)]
    Unknown,
}

/// Detailed network stats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct NetworkDetailedStats {
    pub latest: NetworkLatestStats,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worst_video_recv_packet_loss: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worst_video_send_packet_loss: Option<f64>,
}

/// The latest network measurements. Packet loss is a fraction, from 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct NetworkLatestStats {
    /// In milliseconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receive_bits_per_second: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_bits_per_second: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_outgoing_bitrate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_recv_bits_per_second: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_send_bits_per_second: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_recv_packet_loss: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_send_packet_loss: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_recv_packet_loss: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_send_packet_loss: Option<f64>,
}

/// A connection to Daily was established or interrupted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct NetworkConnectionStatus {
    pub connection: NetworkConnection,
    pub event: NetworkConnectionEvent,
}

/// A connection to Daily's servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum NetworkConnection {
    Signalling,
    SendTransport,
    RecvTransport,
    /// A connection this version doesn't know.
    #[serde(other)]
    Unknown,
}

/// What happened to a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum NetworkConnectionEvent {
    Connected,
    Interrupted,
    /// An event this version doesn't know.
    #[serde(other)]
    Unknown,
}
