use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use serde::Serialize;
use tauri::Emitter;

/// Snapshot of current traffic statistics.
#[derive(Debug, Clone, Serialize)]
pub struct TrafficSnapshot {
    pub bytes_per_sec_up: u64,
    pub bytes_per_sec_down: u64,
    pub total_bytes_up: u64,
    pub total_bytes_down: u64,
    pub session_bytes_up: u64,
    pub session_bytes_down: u64,
    pub active_connections: u32,
}

/// Atomic traffic counter that tracks upload/download bytes and active connections.
/// Uses atomic operations for lock-free concurrent access.
#[derive(Debug)]
pub struct TrafficCounter {
    bytes_up: AtomicU64,
    bytes_down: AtomicU64,
    session_bytes_up: AtomicU64,
    session_bytes_down: AtomicU64,
    active_connections: AtomicU32,
    last_sample_time: parking_lot::Mutex<Instant>,
    last_sample_bytes_up: parking_lot::Mutex<u64>,
    last_sample_bytes_down: parking_lot::Mutex<u64>,
    current_speed_up: parking_lot::Mutex<u64>,
    current_speed_down: parking_lot::Mutex<u64>,
}

impl TrafficCounter {
    /// Create a new TrafficCounter initialized to zero.
    pub fn new() -> Self {
        Self {
            bytes_up: AtomicU64::new(0),
            bytes_down: AtomicU64::new(0),
            session_bytes_up: AtomicU64::new(0),
            session_bytes_down: AtomicU64::new(0),
            active_connections: AtomicU32::new(0),
            last_sample_time: parking_lot::Mutex::new(Instant::now()),
            last_sample_bytes_up: parking_lot::Mutex::new(0),
            last_sample_bytes_down: parking_lot::Mutex::new(0),
            current_speed_up: parking_lot::Mutex::new(0),
            current_speed_down: parking_lot::Mutex::new(0),
        }
    }

    /// Record uploaded bytes.
    pub fn record_upload(&self, n: u64) {
        self.bytes_up.fetch_add(n, Ordering::Relaxed);
        self.session_bytes_up.fetch_add(n, Ordering::Relaxed);
    }

    /// Record downloaded bytes.
    pub fn record_download(&self, n: u64) {
        self.bytes_down.fetch_add(n, Ordering::Relaxed);
        self.session_bytes_down.fetch_add(n, Ordering::Relaxed);
    }

    /// Record a new connection opened.
    pub fn connection_opened(&self) {
        self.active_connections.fetch_add(1, Ordering::Relaxed);
    }

    /// Record a connection closed.
    pub fn connection_closed(&self) {
        self.active_connections.fetch_sub(1, Ordering::Relaxed);
    }

    /// Check if there has been recent traffic activity.
    /// Returns true if there are active connections or bytes transferred since last check.
    pub fn has_active_traffic(&self) -> bool {
        self.active_connections.load(Ordering::Relaxed) > 0
            || self.session_bytes_up.load(Ordering::Relaxed) > 0
            || self.session_bytes_down.load(Ordering::Relaxed) > 0
    }

    /// Take a snapshot of the current traffic statistics.
    /// Also updates the speed calculation using a simple difference approach.
    pub fn snapshot(&self) -> TrafficSnapshot {
        let current_bytes_up = self.bytes_up.load(Ordering::Relaxed);
        let current_bytes_down = self.bytes_down.load(Ordering::Relaxed);

        // Calculate speed based on time elapsed since last sample
        let (speed_up, speed_down) = {
            let mut last_time = self.last_sample_time.lock();
            let mut last_up = self.last_sample_bytes_up.lock();
            let mut last_down = self.last_sample_bytes_down.lock();

            let elapsed = last_time.elapsed();
            let elapsed_secs = elapsed.as_secs_f64();

            let (s_up, s_down) = if elapsed_secs > 0.0 {
                let delta_up = current_bytes_up.saturating_sub(*last_up);
                let delta_down = current_bytes_down.saturating_sub(*last_down);
                let speed_up = (delta_up as f64 / elapsed_secs) as u64;
                let speed_down = (delta_down as f64 / elapsed_secs) as u64;
                (speed_up, speed_down)
            } else {
                (0, 0)
            };

            *last_time = Instant::now();
            *last_up = current_bytes_up;
            *last_down = current_bytes_down;

            (s_up, s_down)
        };

        // Update stored speed values (exponential moving average for smoothing)
        {
            let mut stored_up = self.current_speed_up.lock();
            let mut stored_down = self.current_speed_down.lock();
            // EMA with alpha=0.5
            *stored_up = (*stored_up / 2) + (speed_up / 2);
            *stored_down = (*stored_down / 2) + (speed_down / 2);
        }

        let smoothed_up = *self.current_speed_up.lock();
        let smoothed_down = *self.current_speed_down.lock();

        TrafficSnapshot {
            bytes_per_sec_up: smoothed_up,
            bytes_per_sec_down: smoothed_down,
            total_bytes_up: current_bytes_up,
            total_bytes_down: current_bytes_down,
            session_bytes_up: self.session_bytes_up.load(Ordering::Relaxed),
            session_bytes_down: self.session_bytes_down.load(Ordering::Relaxed),
            active_connections: self.active_connections.load(Ordering::Relaxed),
        }
    }

    /// Reset session counters (called after reconnection).
    pub fn reset_session(&self) {
        self.session_bytes_up.store(0, Ordering::Relaxed);
        self.session_bytes_down.store(0, Ordering::Relaxed);
        self.active_connections.store(0, Ordering::Relaxed);
        *self.current_speed_up.lock() = 0;
        *self.current_speed_down.lock() = 0;
        *self.last_sample_time.lock() = Instant::now();
        *self.last_sample_bytes_up.lock() = self.bytes_up.load(Ordering::Relaxed);
        *self.last_sample_bytes_down.lock() = self.bytes_down.load(Ordering::Relaxed);
    }
}

impl Clone for TrafficCounter {
    fn clone(&self) -> Self {
        Self {
            bytes_up: AtomicU64::new(self.bytes_up.load(Ordering::Relaxed)),
            bytes_down: AtomicU64::new(self.bytes_down.load(Ordering::Relaxed)),
            session_bytes_up: AtomicU64::new(self.session_bytes_up.load(Ordering::Relaxed)),
            session_bytes_down: AtomicU64::new(self.session_bytes_down.load(Ordering::Relaxed)),
            active_connections: AtomicU32::new(self.active_connections.load(Ordering::Relaxed)),
            last_sample_time: parking_lot::Mutex::new(*self.last_sample_time.lock()),
            last_sample_bytes_up: parking_lot::Mutex::new(*self.last_sample_bytes_up.lock()),
            last_sample_bytes_down: parking_lot::Mutex::new(*self.last_sample_bytes_down.lock()),
            current_speed_up: parking_lot::Mutex::new(*self.current_speed_up.lock()),
            current_speed_down: parking_lot::Mutex::new(*self.current_speed_down.lock()),
        }
    }
}

/// Traffic statistics service for the application.
/// Manages traffic counters per server and emits traffic events to the frontend.
pub struct TrafficStatsService {
    app_handle: tauri::AppHandle,
}

impl TrafficStatsService {
    /// Create a new TrafficStatsService.
    pub fn new(app_handle: tauri::AppHandle) -> Self {
        Self { app_handle }
    }

    /// Emit a traffic snapshot event for a specific server.
    pub fn emit_traffic(&self, server_id: u64, snapshot: &TrafficSnapshot) {
        let payload = serde_json::json!({
            "server_id": server_id,
            "snapshot": snapshot,
        });
        let _ = self.app_handle.emit("proxy:traffic", payload);
    }
}
