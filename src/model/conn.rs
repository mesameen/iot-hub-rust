#[derive(Debug, Clone)]
pub enum ConnectionAction {
    Connected,
    Disconnected,
    Active,
}

impl Default for ConnectionAction {
    fn default() -> Self {
        ConnectionAction::Active
    }
}

// Complete client info presents after disconnects
#[derive(Debug, Clone, Default)]
pub struct ClientInfo {
    pub imei: String,
    pub connected_at: u64,
    pub disconnected_at: u64,
    pub duration: u32,
    pub addr: String,
    pub sent: u32,
    pub recv: u32,
    pub reason: String,
    pub listener: String,
}

#[derive(Debug, Clone, Default)]
pub struct ConnectionEvent {
    pub imei: String,
    pub addr: String,
    pub action: ConnectionAction,
    pub time: i64,
    pub client_info: Option<ClientInfo>,
}
