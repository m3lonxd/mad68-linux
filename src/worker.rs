//! Single-owner background device thread for serialized HID traffic and live telemetry.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::device::{BoardState, Mad68};
use crate::devices;
use crate::features::{
    AdvancedKey, BoxLight, DeadBand, Dks, KeyboardFeature, LightInfo, MacroStep, RapidTrigger,
    TapDance,
};
use crate::hidraw::find_config_interface;
use crate::profiles::{apply_profile_to_device, ProfileDoc};
use crate::protocol::{travel_to_mm, FlashOp};

const MAX_COALESCED_FOCUS_SAMPLES: usize = 16;

#[derive(Debug, Clone)]
pub struct ConnectionInfo {
    pub connected: bool,
    pub permission_denied: bool,
    pub bootloader: bool,
    pub board: String,
    pub product_id: String,
    pub path: String,
    pub protocol_version: Option<u16>,
    pub writes_allowed: bool,
    pub message: String,
}

impl ConnectionInfo {
    fn same_status(&self, other: &Self) -> bool {
        self.connected == other.connected
            && self.permission_denied == other.permission_denied
            && self.bootloader == other.bootloader
            && self.board == other.board
            && self.product_id == other.product_id
            && self.path == other.path
            && self.protocol_version == other.protocol_version
            && self.writes_allowed == other.writes_allowed
            && self.message == other.message
    }
}

impl Default for ConnectionInfo {
    fn default() -> Self {
        Self {
            connected: false,
            permission_denied: false,
            bootloader: false,
            board: "MAD68 HE RGB".into(),
            product_id: "0x1058".into(),
            path: String::new(),
            protocol_version: None,
            writes_allowed: false,
            message: "Bağlantı bekleniyor...".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TelemetryPacket {
    pub trips_mm: Vec<f32>,
    pub focus_key: Option<(usize, usize)>,
    pub focus_samples: Vec<f32>,
    pub sweep_ms: f32,
    pub sample_hz: f32,
}

#[derive(Debug)]
pub enum WorkerCmd {
    ReloadState,
    SetTelemetryEnabled(bool),
    SetFocusedKey(Option<(usize, usize)>),
    SetLedGain {
        gain: [f32; 3],
        reapply_light: Option<LightInfo>,
        reapply_colors: Option<Vec<[u8; 3]>>,
    },
    SetActuation { keys: Vec<(usize, usize)>, mm: f32 },
    SetRapidTrigger { keys: Vec<(usize, usize)>, enabled: bool, press_mm: f32, release_mm: f32 },
    SetDeadBand(DeadBand),
    SetLightInfo(LightInfo),
    SetKeyColors(Vec<[u8; 3]>),
    SetKeyColorsSparse { updates: Vec<(u8, u8, [u8; 3])> },
    SaveLighting,
    SetBoxLight(BoxLight),
    SetKeycode { layer: u8, keys: Vec<(usize, usize)>, keycode: u16 },
    SetAdvancedKey(AdvancedKey),
    SetTapDance(TapDance),
    SetDks(Dks),
    SetMacroSlot { slot: usize, steps: Vec<MacroStep> },
    SetFeature(KeyboardFeature),
    SetGameMode(u8),
    SetBottomOptimize(u8),
    ApplyProfile { doc: ProfileDoc, commit_flash: bool },
    CommitFlash,
    Shutdown,
}

#[derive(Debug)]
pub enum WorkerEvent {
    ConnectionChanged(ConnectionInfo),
    StateLoaded(Box<BoardState>),
    Telemetry(TelemetryPacket),
    CommandOk(String),
    CommandError(String),
}

pub struct DeviceHandle {
    tx: Sender<WorkerCmd>,
    rx: Receiver<WorkerEvent>,
    latest_telemetry: Arc<Mutex<Option<TelemetryPacket>>>,
    repaint_ctx: Arc<Mutex<Option<egui::Context>>>,
    join: Option<JoinHandle<()>>,
}

impl DeviceHandle {
    pub fn spawn(initial_gain: [f32; 3], initial_telemetry: bool) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (ev_tx, ev_rx) = mpsc::channel::<WorkerEvent>();
        let latest_telemetry: Arc<Mutex<Option<TelemetryPacket>>> = Arc::new(Mutex::new(None));
        let telemetry_clone = Arc::clone(&latest_telemetry);
        let repaint_ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
        let repaint_clone = Arc::clone(&repaint_ctx);

        let join = thread::Builder::new()
            .name("mad68-hid-worker".into())
            .spawn(move || {
                run_worker_loop(
                    cmd_rx,
                    ev_tx,
                    telemetry_clone,
                    repaint_clone,
                    initial_gain,
                    initial_telemetry,
                );
            })
            .expect("worker thread spawn");

        Self {
            tx: cmd_tx,
            rx: ev_rx,
            latest_telemetry,
            repaint_ctx,
            join: Some(join),
        }
    }

    pub fn set_egui_ctx(&self, ctx: &egui::Context) {
        if let Ok(mut guard) = self.repaint_ctx.lock() {
            if guard.is_none() {
                *guard = Some(ctx.clone());
            }
        }
    }

    pub fn send(&self, cmd: WorkerCmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn drain_events(&self) -> Vec<WorkerEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        if let Ok(mut slot) = self.latest_telemetry.lock() {
            if let Some(pkt) = slot.take() {
                out.push(WorkerEvent::Telemetry(pkt));
            }
        }
        out
    }
}

impl Drop for DeviceHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerCmd::Shutdown);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn request_repaint(ctx_arc: &Arc<Mutex<Option<egui::Context>>>) {
    if let Ok(guard) = ctx_arc.lock() {
        if let Some(ref ctx) = *guard {
            ctx.request_repaint();
        }
    }
}

fn emit(ev_tx: &Sender<WorkerEvent>, ctx_arc: &Arc<Mutex<Option<egui::Context>>>, ev: WorkerEvent) {
    let _ = ev_tx.send(ev);
    request_repaint(ctx_arc);
}

fn emit_connection(
    ev_tx: &Sender<WorkerEvent>,
    ctx_arc: &Arc<Mutex<Option<egui::Context>>>,
    last_conn: &mut Option<ConnectionInfo>,
    info: ConnectionInfo,
) {
    if last_conn.as_ref().is_some_and(|prev| prev.same_status(&info)) {
        return;
    }
    *last_conn = Some(info.clone());
    emit(ev_tx, ctx_arc, WorkerEvent::ConnectionChanged(info));
}

fn is_disconnect_error(msg: &str) -> bool {
    msg.contains("yazma hatası")
        || msg.contains("okuma hatası")
        || msg.contains("zaman aşımı")
        || msg.contains("bağlantısı kesildi")
        || msg.contains("bağlantısı kapandı")
}

fn try_connect(
    led_gain: [f32; 3],
    ev_tx: &Sender<WorkerEvent>,
    ctx_arc: &Arc<Mutex<Option<egui::Context>>>,
    last_conn: &mut Option<ConnectionInfo>,
) -> Option<Mad68> {
    let iface = match find_config_interface(None, false) {
        Ok(i) => i,
        Err(err) => {
            let msg = err.to_string();
            let is_boot = msg.contains("BOOTLOADER");
            emit_connection(
                ev_tx,
                ctx_arc,
                last_conn,
                ConnectionInfo {
                    connected: false,
                    permission_denied: false,
                    bootloader: is_boot,
                    message: msg,
                    ..Default::default()
                },
            );
            return None;
        }
    };

    if !iface.accessible {
        let spec = devices::describe(iface.product_id);
        emit_connection(
            ev_tx,
            ctx_arc,
            last_conn,
            ConnectionInfo {
                connected: false,
                permission_denied: true,
                bootloader: false,
                board: spec.name.into(),
                product_id: format!("0x{:04x}", spec.product_id),
                path: iface.path.clone(),
                message: format!("{} için udev okuma/yazma izni gerekli.", iface.path),
                ..Default::default()
            },
        );
        return None;
    }

    let mut kb = Mad68::new(true);
    kb.led_gain = led_gain;
    match kb.open(None) {
        Ok(()) => {
            emit_connection(
                ev_tx,
                ctx_arc,
                last_conn,
                ConnectionInfo {
                    connected: true,
                    permission_denied: false,
                    bootloader: false,
                    board: kb.spec.name.into(),
                    product_id: format!("0x{:04x}", kb.spec.product_id),
                    path: kb.iface.as_ref().map(|i| i.path.clone()).unwrap_or_default(),
                    protocol_version: kb.firmware_version(),
                    writes_allowed: kb.writes_allowed(),
                    message: format!("{} bağlandı", kb.spec.name),
                },
            );
            let state = kb.read_full_state();
            emit(ev_tx, ctx_arc, WorkerEvent::StateLoaded(Box::new(state)));
            Some(kb)
        }
        Err(err) => {
            let perm = matches!(err, crate::device::Mad68Error::PermissionDenied(_));
            emit_connection(
                ev_tx,
                ctx_arc,
                last_conn,
                ConnectionInfo {
                    connected: false,
                    permission_denied: perm,
                    message: err.to_string(),
                    ..Default::default()
                },
            );
            None
        }
    }
}

fn handle_cmd(
    kb: &mut Mad68,
    cmd: WorkerCmd,
    telemetry_enabled: &mut bool,
    focused_key: &mut Option<(usize, usize)>,
    led_gain: &mut [f32; 3],
    ev_tx: &Sender<WorkerEvent>,
    ctx_arc: &Arc<Mutex<Option<egui::Context>>>,
) -> Result<(), String> {
    match cmd {
        WorkerCmd::Shutdown => return Ok(()),
        WorkerCmd::ReloadState => {
            let st = kb.read_full_state();
            emit(ev_tx, ctx_arc, WorkerEvent::StateLoaded(Box::new(st)));
        }
        WorkerCmd::SetTelemetryEnabled(en) => *telemetry_enabled = en,
        WorkerCmd::SetFocusedKey(k) => *focused_key = k,
        WorkerCmd::SetLedGain {
            gain,
            reapply_light,
            reapply_colors,
        } => {
            *led_gain = gain;
            kb.led_gain = gain;
            if let Some(li) = reapply_light {
                kb.write_light_info(li).map_err(|e| e.to_string())?;
                if li.effect == 1 {
                    if let Some(cols) = reapply_colors {
                        kb.write_all_key_colors(&cols).map_err(|e| e.to_string())?;
                    }
                }
            }
            let mode_name = if gain[1] > 0.9 { "Tam Güç" } else { "Doğal Beyaz" };
            emit(
                ev_tx,
                ctx_arc,
                WorkerEvent::CommandOk(format!("LED modu: {mode_name}")),
            );
        }
        WorkerCmd::SetActuation { keys, mm } => {
            if keys.is_empty() {
                return Ok(());
            }
            if keys.len() == 1 {
                let (r, c) = keys[0];
                kb.write_actuation_mm(r as u8, c as u8, mm).map_err(|e| e.to_string())?;
            } else {
                let mut cur = kb.read_actuation_bulk().map_err(|e| e.to_string())?;
                for &(r, c) in &keys {
                    let idx = kb.key_index(r, c);
                    if idx < cur.len() {
                        cur[idx] = mm;
                    }
                }
                kb.write_actuation_bulk(&cur, FlashOp::Normal).map_err(|e| e.to_string())?;
            }
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("Tetikleme {mm:.2} mm")));
        }
        WorkerCmd::SetRapidTrigger { keys, enabled, press_mm, release_mm } => {
            if keys.is_empty() {
                return Ok(());
            }
            if keys.len() == 1 {
                let (r, c) = keys[0];
                kb.write_rapid_trigger(RapidTrigger {
                    row: r as u8,
                    col: c as u8,
                    enabled,
                    release_mm,
                    press_mm,
                })
                .map_err(|e| e.to_string())?;
            } else {
                let mut cur = kb.read_rapid_trigger_bulk().map_err(|e| e.to_string())?;
                for &(r, c) in &keys {
                    let idx = kb.key_index(r, c);
                    if idx < cur.len() {
                        cur[idx] = RapidTrigger {
                            row: r as u8,
                            col: c as u8,
                            enabled,
                            release_mm,
                            press_mm,
                        };
                    }
                }
                kb.write_rapid_trigger_bulk(&cur, FlashOp::Normal).map_err(|e| e.to_string())?;
            }
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("Rapid Trigger güncellendi".into()));
        }
        WorkerCmd::SetDeadBand(db) => {
            kb.write_dead_band(db).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("Dead Band güncellendi".into()));
        }
        WorkerCmd::SetLightInfo(li) => {
            kb.write_light_info(li).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("RGB Efekti uygulandı".into()));
        }
        WorkerCmd::SetKeyColors(cols) => {
            kb.write_all_key_colors(&cols).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("Tuş renkleri güncellendi".into()));
        }
        WorkerCmd::SetKeyColorsSparse { updates } => {
            let cnt = updates.len();
            kb.write_key_colors_sparse(&updates).map_err(|e| e.to_string())?;
            emit(
                ev_tx,
                ctx_arc,
                WorkerEvent::CommandOk(format!("{cnt} tuş RGB güncellendi")),
            );
        }
        WorkerCmd::SaveLighting => {
            kb.save_lighting().map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("RGB kalıcı kaydedildi".into()));
        }
        WorkerCmd::SetBoxLight(bl) => {
            kb.write_box_light(bl).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("Kasa ışığı güncellendi".into()));
        }
        WorkerCmd::SetKeycode { layer, keys, keycode } => {
            if keys.is_empty() {
                return Ok(());
            }
            for &(r, c) in &keys {
                kb.write_keycode(layer, r as u8, c as u8, keycode)
                    .map_err(|e| e.to_string())?;
            }
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("Tuş atandı (0x{keycode:04X})")));
        }
        WorkerCmd::SetAdvancedKey(ak) => {
            kb.write_advanced_key(&ak).map_err(|e| e.to_string())?;
            let st = kb.read_full_state();
            emit(ev_tx, ctx_arc, WorkerEvent::StateLoaded(Box::new(st)));
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("SOCD/RS Slot #{} kaydedildi", ak.index)));
        }
        WorkerCmd::SetTapDance(td) => {
            kb.write_tap_dance(td).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("Tap Dance #{} kaydedildi", td.index)));
        }
        WorkerCmd::SetDks(dks) => {
            kb.write_dks(&dks).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("DKS #{} kaydedildi", dks.index)));
        }
        WorkerCmd::SetMacroSlot { slot, steps } => {
            kb.write_macro_slot(slot, &steps).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("Makro M{slot} kaydedildi")));
        }
        WorkerCmd::SetFeature(f) => {
            kb.write_feature(f).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("Donanım bayrakları güncellendi".into()));
        }
        WorkerCmd::SetGameMode(m) => {
            kb.write_game_mode(m).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("Oyun Modu: {m}")));
        }
        WorkerCmd::SetBottomOptimize(v) => {
            kb.write_bottom_optimize(v).map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("Alt optimizasyon güncellendi".into()));
        }
        WorkerCmd::ApplyProfile { doc, commit_flash } => {
            let name = doc.name.clone();
            let failed =
                apply_profile_to_device(kb, &doc, commit_flash).map_err(|e| e.to_string())?;
            let joined = failed.join("; ");
            if is_disconnect_error(&joined) {
                return Err(format!("Profil kısmen uygulandı ({name}): {joined}"));
            }
            let st = kb.read_full_state();
            emit(ev_tx, ctx_arc, WorkerEvent::StateLoaded(Box::new(st)));
            if failed.is_empty() {
                emit(ev_tx, ctx_arc, WorkerEvent::CommandOk(format!("Profil uygulandı: {name}")));
            } else {
                emit(
                    ev_tx,
                    ctx_arc,
                    WorkerEvent::CommandError(format!("Profil kısmen uygulandı ({name}): {joined}")),
                );
            }
        }
        WorkerCmd::CommitFlash => {
            kb.commit_to_flash().map_err(|e| e.to_string())?;
            emit(ev_tx, ctx_arc, WorkerEvent::CommandOk("Tüm ayarlar flash belleğe kalıcı yazıldı".into()));
        }
    }
    Ok(())
}

fn run_worker_loop(
    cmd_rx: Receiver<WorkerCmd>,
    ev_tx: Sender<WorkerEvent>,
    latest_telemetry: Arc<Mutex<Option<TelemetryPacket>>>,
    ctx_arc: Arc<Mutex<Option<egui::Context>>>,
    mut led_gain: [f32; 3],
    mut telemetry_enabled: bool,
) {
    let mut kb_opt: Option<Mad68> = None;
    let mut last_conn: Option<ConnectionInfo> = None;
    let mut focused_key: Option<(usize, usize)> = Some((2, 1)); // 'A'
    let mut queued_cmd: Option<WorkerCmd> = None;
    let mut last_probe = Instant::now() - Duration::from_secs(5);
    let mut sample_count = 0u32;
    let mut hz_window = Instant::now();
    let mut current_hz = 0.0f32;
    let mut unread_telemetry_ticks = 0u32;

    // Reusable per-tick telemetry buffers (no per-tick Vec reallocations).
    let mut raw_trips_buf: Vec<u16> = Vec::with_capacity(75);
    let mut focus_samples_buf: Vec<f32> = Vec::with_capacity(4);

    loop {
        if kb_opt.is_none() {
            let mut next_cmd = queued_cmd.take().or_else(|| cmd_rx.try_recv().ok());
            while let Some(cmd) = next_cmd {
                match cmd {
                    WorkerCmd::Shutdown => return,
                    WorkerCmd::SetTelemetryEnabled(en) => telemetry_enabled = en,
                    WorkerCmd::SetFocusedKey(k) => focused_key = k,
                    WorkerCmd::SetLedGain { gain, .. } => led_gain = gain,
                    _ => emit(&ev_tx, &ctx_arc, WorkerEvent::CommandError("Klavye bağlı değil.".into())),
                }
                next_cmd = cmd_rx.try_recv().ok();
            }

            let probe_interval = Duration::from_millis(1400);
            if last_probe.elapsed() >= probe_interval {
                last_probe = Instant::now();
                kb_opt = try_connect(led_gain, &ev_tx, &ctx_arc, &mut last_conn);
                if kb_opt.is_some() {
                    unread_telemetry_ticks = 0;
                    continue;
                }
            }

            let wait = probe_interval.saturating_sub(last_probe.elapsed());
            match cmd_rx.recv_timeout(wait) {
                Ok(cmd) => queued_cmd = Some(cmd),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            continue;
        }

        let kb = kb_opt.as_mut().unwrap();
        let mut disconnected = false;

        let mut batch: Vec<WorkerCmd> = Vec::new();
        if let Some(first) = queued_cmd.take().or_else(|| cmd_rx.try_recv().ok()) {
            batch.push(first);
            while let Ok(c) = cmd_rx.try_recv() {
                batch.push(c);
            }
        }
        // Coalesce burst slider updates: keep only the latest SetLightInfo in the batch.
        let last_light_idx = batch.iter().rposition(|c| matches!(c, WorkerCmd::SetLightInfo(_)));
        let mut idx_in_batch = 0usize;
        for cmd in batch {
            let cur_i = idx_in_batch;
            idx_in_batch += 1;
            if matches!(cmd, WorkerCmd::SetLightInfo(_)) && last_light_idx != Some(cur_i) {
                continue;
            }
            if matches!(cmd, WorkerCmd::Shutdown) {
                kb.close();
                return;
            }
            let focus_changed = matches!(cmd, WorkerCmd::SetFocusedKey(_));
            if let Err(msg) = handle_cmd(
                kb,
                cmd,
                &mut telemetry_enabled,
                &mut focused_key,
                &mut led_gain,
                &ev_tx,
                &ctx_arc,
            ) {
                let lost = is_disconnect_error(&msg);
                emit(&ev_tx, &ctx_arc, WorkerEvent::CommandError(msg));
                if lost {
                    disconnected = true;
                    break;
                }
            } else if focus_changed {
                if let Ok(mut slot) = latest_telemetry.lock() {
                    if let Some(ref mut pkt) = *slot {
                        pkt.focus_key = focused_key;
                        pkt.focus_samples.clear();
                    }
                }
            }
        }

        if disconnected {
            kb.close();
            kb_opt = None;
            if let Ok(mut slot) = latest_telemetry.lock() {
                *slot = None;
            }
            last_probe = Instant::now();
            emit_connection(
                &ev_tx,
                &ctx_arc,
                &mut last_conn,
                ConnectionInfo {
                    connected: false,
                    message: "Klavye bağlantısı kesildi".into(),
                    ..Default::default()
                },
            );
            continue;
        }

        if !telemetry_enabled {
            match cmd_rx.recv_timeout(Duration::from_millis(1000)) {
                Ok(cmd) => queued_cmd = Some(cmd),
                Err(RecvTimeoutError::Timeout) => {
                    // No traffic while telemetry is off: notice an unplug via the
                    // hidraw node disappearing instead of waiting for the next command.
                    let node_gone = kb
                        .iface
                        .as_ref()
                        .is_some_and(|i| !std::path::Path::new(&i.path).exists());
                    if node_gone {
                        kb.close();
                        kb_opt = None;
                        last_probe = Instant::now();
                        emit_connection(
                            &ev_tx,
                            &ctx_arc,
                            &mut last_conn,
                            ConnectionInfo {
                                connected: false,
                                message: "Klavye bağlantısı kesildi".into(),
                                ..Default::default()
                            },
                        );
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    kb.close();
                    return;
                }
            }
            continue;
        }

        // Fast telemetry sweep using reusable buffers
        let t0 = Instant::now();
        match kb.read_trip_raw_into(&mut raw_trips_buf) {
            Ok(()) => {
                focus_samples_buf.clear();
                if let Some((fr, fc)) = focused_key {
                    for _ in 0..4 {
                        if let Ok(mm) = kb.read_trip_mm(fr as u8, fc as u8) {
                            focus_samples_buf.push(mm);
                        } else {
                            break;
                        }
                    }
                }
                let sweep_ms = t0.elapsed().as_secs_f32() * 1000.0;
                sample_count += 1;
                let elapsed = hz_window.elapsed().as_secs_f32();
                if elapsed >= 1.0 {
                    current_hz = sample_count as f32 / elapsed;
                    sample_count = 0;
                    hz_window = Instant::now();
                }

                let mut should_repaint = false;
                if let Ok(mut slot) = latest_telemetry.lock() {
                    if let Some(ref mut existing) = *slot {
                        existing.trips_mm.clear();
                        existing
                            .trips_mm
                            .extend(raw_trips_buf.iter().map(|&v| travel_to_mm(v)));
                        if existing.focus_key != focused_key {
                            existing.focus_samples.clear();
                            existing.focus_key = focused_key;
                        }
                        let combined = existing.focus_samples.len() + focus_samples_buf.len();
                        if combined > MAX_COALESCED_FOCUS_SAMPLES {
                            let drop_n = combined - MAX_COALESCED_FOCUS_SAMPLES;
                            let drain_n = drop_n.min(existing.focus_samples.len());
                            existing.focus_samples.drain(0..drain_n);
                        }
                        existing.focus_samples.extend_from_slice(&focus_samples_buf);
                        existing.sweep_ms = sweep_ms;
                        existing.sample_hz = current_hz;
                        unread_telemetry_ticks = unread_telemetry_ticks.saturating_add(1);
                    } else {
                        let trips_mm: Vec<f32> =
                            raw_trips_buf.iter().map(|&v| travel_to_mm(v)).collect();
                        let mut focus_samples = Vec::with_capacity(MAX_COALESCED_FOCUS_SAMPLES);
                        focus_samples.extend_from_slice(&focus_samples_buf);
                        *slot = Some(TelemetryPacket {
                            trips_mm,
                            focus_key: focused_key,
                            focus_samples,
                            sweep_ms,
                            sample_hz: current_hz,
                        });
                        unread_telemetry_ticks = 0;
                        should_repaint = true;
                    }
                }
                if should_repaint {
                    request_repaint(&ctx_arc);
                }
            }
            Err(err) => {
                kb.close();
                kb_opt = None;
                if let Ok(mut slot) = latest_telemetry.lock() {
                    *slot = None;
                }
                last_probe = Instant::now();
                emit_connection(
                    &ev_tx,
                    &ctx_arc,
                    &mut last_conn,
                    ConnectionInfo {
                        connected: false,
                        message: format!("Telemetri koptu: {err}"),
                        ..Default::default()
                    },
                );
                continue;
            }
        }

        // Throttle polling gently when UI is occluded/not draining frames; wake immediately on commands.
        let sleep_dur = if unread_telemetry_ticks >= 5 {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(8)
        };
        match cmd_rx.recv_timeout(sleep_dur) {
            Ok(cmd) => queued_cmd = Some(cmd),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                kb.close();
                return;
            }
        }
    }
}
