//! MAD68 HE Studio — Native Rust Linux Configurator (eframe + pure-Linux /dev/hidraw).

mod device;
mod devices;
mod features;
mod hidraw;
mod keycodes;
mod layout;
mod profiles;
mod protocol;
mod ui;
mod worker;

use device::Mad68;
use hidraw::enumerate_hidraw;
use protocol::VENDOR_ID;

fn run_probe() -> i32 {
    println!("=== MAD68 HE Studio v{} (Rust) Donanım Taraması ===", env!("CARGO_PKG_VERSION"));
    let ifaces = enumerate_hidraw(Some(VENDOR_ID));
    if ifaces.is_empty() {
        eprintln!("HATA: VID 0x{VENDOR_ID:04X} için hidraw aygıtı bulunamadı.");
        return 1;
    }

    for d in &ifaces {
        let perm = if d.accessible { "OK (R/W)" } else { "İZİN YOK (udev gerekli)" };
        println!(
            "  {}: VID=0x{:04X} PID=0x{:04X} iface={} usage_page=0x{:04X} usage=0x{:02X} report_id={} [{}] ({})",
            d.path,
            d.vendor_id,
            d.product_id,
            d.interface_number,
            d.usage_page.unwrap_or(0),
            d.usage.unwrap_or(0),
            d.has_report_id,
            perm,
            d.name
        );
    }

    let mut kb = Mad68::new(false);
    if let Err(err) = kb.open(None) {
        eprintln!("\nBAĞLANTI HATASI: {err}");
        return 2;
    }

    let state = kb.read_full_state();
    let pop_count = state.populated.iter().filter(|&&b| b).count();
    let active_rt = state
        .rapid_trigger
        .iter()
        .enumerate()
        .filter(|(i, r)| state.populated.get(*i).copied().unwrap_or(false) && r.enabled)
        .count();
    let min_act = state.actuation.iter().copied().fold(f32::INFINITY, f32::min);
    let max_act = state.actuation.iter().copied().fold(0.0f32, f32::max);

    println!("\nBağlanan Kart : {} ({}) -> {}", state.board, state.product_id, state.path);
    println!(
        "Protokol      : v{} (bilinen v9 eşleşmesi: {})",
        state.protocol_version.unwrap_or(0),
        state.protocol_version_known
    );
    println!(
        "Matris        : {}x{} ({} slot, {} aktif switch), {} katman",
        state.rows, state.cols, state.total_keys, pop_count, state.matrix_layers
    );
    println!("Actuation     : min={min_act:.2} mm, max={max_act:.2} mm");
    println!("Rapid Trigger : {active_rt}/{pop_count} aktif tuşta açık");
    println!("Aydınlatma    : {:?}", state.light);
    println!("Dead Band     : {:?}", state.dead_band);
    println!("Özellikler    : {:?}", state.feature);
    println!("Kabiliyetler  : {:?}", state.capabilities);
    0
}

fn run_dump_json() -> i32 {
    let mut kb = Mad68::new(false);
    if let Err(err) = kb.open(None) {
        eprintln!("HATA: {err}");
        return 1;
    }
    let state = kb.read_full_state();
    match serde_json::to_string_pretty(&state) {
        Ok(json) => {
            println!("{json}");
            0
        }
        Err(e) => {
            eprintln!("JSON hatası: {e}");
            1
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--probe") {
        std::process::exit(run_probe());
    }
    if args.iter().any(|a| a == "--dump-json") {
        std::process::exit(run_dump_json());
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MAD68 HE Studio")
            .with_inner_size([1240.0, 810.0])
            .with_min_inner_size([1020.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "MAD68 HE Studio",
        native_options,
        Box::new(|cc| Ok(Box::new(ui::app::Mad68App::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use crate::device::{group_sparse_rgb_runs, BoardState, Capabilities, Mad68, Mad68Error};
    use crate::features::{
        decode_macro, encode_macro, join_macro_buffer, split_macro_buffer, AdvancedKey, BoxLight,
        DeadBand, Dks, DksAction, KeyboardFeature, LightInfo, MacroStep, RapidTrigger, TapDance,
    };
    use crate::hidraw::{parse_top_level_usage, select_config_interface, HidrawInterface};
    use crate::keycodes::{decode_keymap, label};
    use crate::profiles::{
        capture_from_state, check_profile_compat, parse_profile_json, sanitize_name, AppSettings,
    };
    use crate::protocol::{
        build, build_bulk_read, build_bulk_write, build_vendor, decode_rgb, encode_rgb,
        travel_bytes, travel_from_bytes, Cmd, FlashOp, Vendor, BRIGHTNESS_MAX, BULK_FLASH_OP_AT,
        BULK_OFFSET_AT, BULK_SIZE_AT, BULK_WRITE_DATA_AT, CUSTOM_CHANNEL, DEFAULT_LED_GAIN,
        MAX_BULK_WRITE_DATA, RAW_LED_GAIN,
    };

    #[test]
    fn test_real_mad68_hidraw5_descriptor() {
        let raw = [
            0x06, 0x60, 0xff, 0x09, 0x61, 0xa1, 0x01, 0x09, 0x62, 0x15, 0x00, 0x26, 0xff, 0x00,
            0x95, 0x20, 0x75, 0x08, 0x81, 0x02, 0x09, 0x63, 0x15, 0x00, 0x26, 0xff, 0x00, 0x95,
            0x20, 0x75, 0x08, 0x91, 0x02, 0xc0,
        ];
        assert_eq!(parse_top_level_usage(&raw), (Some(0xFF60), Some(0x61), false));
    }

    #[test]
    fn test_descriptor_with_report_id() {
        let raw = [0x05, 0x01, 0x09, 0x02, 0xa1, 0x01, 0x85, 0x02, 0x09, 0x01, 0xa1, 0x00, 0xc0, 0xc0];
        assert_eq!(parse_top_level_usage(&raw), (Some(0x01), Some(0x02), true));
    }

    #[test]
    fn test_travel_roundtrip() {
        for mm in [0.01f32, 0.15, 0.90, 1.50, 2.00, 3.50] {
            let b = travel_bytes(mm);
            assert!((travel_from_bytes(b[0], b[1]) - mm).abs() < 0.011);
        }
    }

    #[test]
    fn test_rgb_gain_and_limit() {
        let wire = encode_rgb(255, 255, 255, DEFAULT_LED_GAIN);
        assert_eq!(wire[0], 255);
        assert!(wire[1] < 100);
        let back = decode_rgb(wire, DEFAULT_LED_GAIN);
        assert_eq!(back[0], 255);
        assert!(back[1] > 240);
        assert_eq!(BRIGHTNESS_MAX, 210);
    }

    #[test]
    fn test_macro_codec_roundtrip() {
        let steps = vec![
            MacroStep { kind: "text".into(), text: "gg".into(), keycode: 0, delay_ms: 0 },
            MacroStep { kind: "delay".into(), text: String::new(), keycode: 0, delay_ms: 300 },
            MacroStep { kind: "tap".into(), text: String::new(), keycode: 0x0028, delay_ms: 0 },
            MacroStep { kind: "tap".into(), text: String::new(), keycode: 0x5221, delay_ms: 0 },
        ];
        let blob = encode_macro(&steps).unwrap();
        assert_eq!(decode_macro(&blob), steps);

        let buf = join_macro_buffer(&[blob.clone(), b"hi".to_vec()], 64).unwrap();
        let parts = split_macro_buffer(&buf, 4);
        assert_eq!(parts[0], blob);
        assert_eq!(parts[1], b"hi");
        assert!(parts[2].is_empty());
    }

    #[test]
    fn test_keycodes_and_keymap() {
        assert_eq!(label(0x0004), "A");
        assert_eq!(label(0x5221), "MO(1)");
        assert_eq!(label(0x7702), "M2");

        let mut raw = vec![0u8; 4 * 5 * 15 * 2];
        let off = ((0 * 5 + 2) * 15 + 1) * 2;
        raw[off..off + 2].copy_from_slice(&0x0004u16.to_be_bytes());
        let grid = decode_keymap(&raw, 0, 5, 15);
        assert_eq!(grid[2][1], 0x0004);
    }

    #[test]
    fn test_safety_gates() {
        let ro = Mad68::new(false);
        let set_kc = build(Cmd::DynamicKeymapSetKeycode, &[0, 0, 0, 0, 4]).unwrap();
        assert!(matches!(ro.check_packet(&set_kc), Err(Mad68Error::WriteBlocked(_))));

        let td_set = build(
            Cmd::VialPrefix,
            &[Vendor::EntryOpOrBufferTogTh as u8, Vendor::TapDanceSet as u8, 0],
        )
        .unwrap();
        assert!(matches!(ro.check_packet(&td_set), Err(Mad68Error::WriteBlocked(_))));

        let mut rw = Mad68::new(true);
        rw.set_test_protocol_version(Some(9));
        let safe = build_vendor(Cmd::SetKeyboardValue, Vendor::OneTogTh, &[0, 0, 0, 0xC8]).unwrap();
        assert!(rw.check_packet(&safe).is_ok());
        assert!(rw.check_packet(&td_set).is_ok());

        for cmd in [
            Cmd::DynamicKeymapReset,
            Cmd::DynamicKeymapMacroReset,
            Cmd::EepromReset,
            Cmd::BootloaderJump,
        ] {
            let pkt = build(cmd, &[]).unwrap();
            assert!(matches!(rw.check_packet(&pkt), Err(Mad68Error::WriteBlocked(_))));
        }

        for sub in [
            Vendor::Calibrate,
            Vendor::CalibrationStart,
            Vendor::CalibrationFinish,
            Vendor::ResetAll,
            Vendor::Iap,
        ] {
            let pkt = build_vendor(Cmd::GetKeyboardValue, sub, &[]).unwrap();
            assert!(matches!(rw.check_packet(&pkt), Err(Mad68Error::WriteBlocked(_))));
        }

        rw.set_test_protocol_version(Some(99));
        let custom = build(Cmd::CustomSetValue, &[0x41, 0x01]).unwrap();
        assert!(matches!(rw.check_packet(&custom), Err(Mad68Error::WriteBlocked(_))));
        assert!(matches!(rw.check_packet(&td_set), Err(Mad68Error::WriteBlocked(_))));
    }

    #[test]
    fn test_profile_name_sanitization() {
        assert_eq!(sanitize_name("  Valorant 0.15mm  ").unwrap(), "Valorant 0.15mm");
        assert_eq!(sanitize_name("Türkçe_Profil-1").unwrap(), "Türkçe_Profil-1");

        let trav = sanitize_name("../../etc/passwd").unwrap();
        assert!(!trav.contains('/'));
        assert!(!trav.contains(".."));
        assert_eq!(trav, "etcpasswd");

        for bad in ["", "   ", ".", "..", "...", ". . .", ". .. .", "///@@@###"] {
            assert!(sanitize_name(bad).is_err(), "expected err for {bad:?}");
        }

        let long_name = "a".repeat(120);
        assert_eq!(sanitize_name(&long_name).unwrap().chars().count(), 64);
    }

    #[test]
    fn test_profile_json_roundtrip() {
        let state = BoardState {
            board: "MAD68 HE RGB".into(),
            product_id: "0x1058".into(),
            path: "/dev/hidraw5".into(),
            rows: 5,
            cols: 15,
            matrix_layers: 4,
            total_keys: 75,
            form_factor: "65".into(),
            board_verified: true,
            protocol_version: Some(9),
            protocol_version_known: true,
            writes_allowed: true,
            populated: vec![true; 75],
            actuation: vec![0.15; 75],
            rapid_trigger: vec![RapidTrigger {
                row: 2,
                col: 1,
                enabled: true,
                release_mm: 0.10,
                press_mm: 0.12,
            }],
            key_colors: vec![[34, 229, 104]; 75],
            light: Some(LightInfo {
                effect: 5,
                speed: 128,
                r: 34,
                g: 229,
                b: 104,
                brightness: 190,
            }),
            box_light: Some(BoxLight { mode: 1, colorful: 1, brightness: 160, speed: 120 }),
            dead_band: Some(DeadBand { top_mm: 0.05, bottom_mm: 0.10 }),
            feature: Some(KeyboardFeature {
                rgb_area: 0,
                wasd_switch: 0,
                mac_switch: 0,
                win_lock: 1,
                nkro_switch: 0,
            }),
            game_mode: 1,
            bottom_optimize: 1,
            layers: vec![vec![vec![0x0004; 15]; 5]; 4],
            advanced_keys: vec![AdvancedKey::empty(0)],
            dks: vec![Dks { index: 0, actions: [DksAction { status: 0x0005, keycode: 0x0004 }; 4] }],
            tap_dance: vec![TapDance { index: 0, tap: 0x0004, hold: 0x0028, timer_ms: 180 }],
            macros: vec![vec![MacroStep {
                kind: "text".into(),
                text: "glhf".into(),
                keycode: 0,
                delay_ms: 0,
            }]],
            macro_count: 16,
            macro_buffer_size: 512,
            capabilities: all_caps(),
        };

        let doc = capture_from_state("  FPS..0.15  ", &state).unwrap();
        assert_eq!(doc.name, "FPS.0.15");

        let json = serde_json::to_string_pretty(&doc).unwrap();
        let with_bom = format!("\u{feff}{json}");
        let parsed = parse_profile_json(&with_bom).unwrap();

        assert_eq!(parsed.name, "FPS.0.15");
        assert_eq!(parsed.board, "MAD68 HE RGB");
        assert_eq!(parsed.rows, 5);
        assert_eq!(parsed.cols, 15);
        assert_eq!(parsed.actuation.len(), 75);
        assert_eq!(parsed.rapid_trigger, state.rapid_trigger);
        assert_eq!(parsed.light, state.light);
        assert_eq!(parsed.box_light, state.box_light);
        assert_eq!(parsed.dead_band, state.dead_band);
        assert_eq!(parsed.feature, state.feature);
        assert_eq!(parsed.layers.len(), 4);
        assert_eq!(parsed.dks, state.dks);
        assert_eq!(parsed.tap_dance, state.tap_dance);
        assert_eq!(parsed.macros, state.macros);

        let mut settings = AppSettings::default();
        assert_eq!(settings.gain(), RAW_LED_GAIN);
        settings.calibrated_led_gain = true;
        assert_eq!(settings.gain(), DEFAULT_LED_GAIN);
        let s_json = serde_json::to_string(&settings).unwrap();
        let s_back: AppSettings = serde_json::from_str(&s_json).unwrap();
        assert!(s_back.calibrated_led_gain);
        assert!(s_back.telemetry_enabled);
    }

    #[test]
    fn test_flash_op_bulk_packet_framing() {
        let read_pkt = build_bulk_read(Vendor::EntryOpOrBufferTogTh, 0x0018, 12).unwrap();
        assert_eq!(read_pkt[0], Cmd::GetKeyboardValue as u8);
        assert_eq!(read_pkt[1], CUSTOM_CHANNEL);
        assert_eq!(read_pkt[2], Vendor::EntryOpOrBufferTogTh as u8);
        assert_eq!(&read_pkt[BULK_OFFSET_AT..BULK_OFFSET_AT + 2], &[0x00, 0x18]);
        assert_eq!(read_pkt[BULK_SIZE_AT], 12);

        let act_payload = [0x00, 0x0F, 0x00, 0x96]; // 0.15 mm, 1.50 mm
        let mut rw = Mad68::new(true);
        rw.set_test_protocol_version(Some(9));
        let ro = Mad68::new(false);

        for (op, expected_byte) in [
            (FlashOp::Normal, 0x00u8),
            (FlashOp::Erase, 0x01u8),
            (FlashOp::Write, 0x02u8),
            (FlashOp::EraseAndWrite, 0x03u8),
        ] {
            let pkt = build_bulk_write(
                Vendor::EntryOpOrBufferTogTh,
                0x000B,
                2,
                &act_payload,
                op,
            )
            .unwrap();
            assert_eq!(pkt[0], Cmd::SetKeyboardValue as u8);
            assert_eq!(pkt[1], CUSTOM_CHANNEL);
            assert_eq!(pkt[2], Vendor::EntryOpOrBufferTogTh as u8);
            assert_eq!(&pkt[BULK_OFFSET_AT..BULK_OFFSET_AT + 2], &[0x00, 0x0B]);
            assert_eq!(pkt[BULK_SIZE_AT], 2);
            assert_eq!(pkt[BULK_FLASH_OP_AT], expected_byte);
            assert_eq!(&pkt[BULK_WRITE_DATA_AT..BULK_WRITE_DATA_AT + 4], &act_payload);
            assert!(pkt[BULK_WRITE_DATA_AT + 4..].iter().all(|&b| b == 0));
            assert!(rw.check_packet(&pkt).is_ok());
            assert!(matches!(ro.check_packet(&pkt), Err(Mad68Error::WriteBlocked(_))));
        }

        // RT bulk write (4 keys * 5 bytes = 20 bytes) with EraseAndWrite
        let rt_data = [0x01u8; 20];
        let rt_pkt = build_bulk_write(Vendor::BufferRt, 4, 4, &rt_data, FlashOp::EraseAndWrite).unwrap();
        assert_eq!(rt_pkt[2], Vendor::BufferRt as u8);
        assert_eq!(rt_pkt[BULK_SIZE_AT], 4);
        assert_eq!(rt_pkt[BULK_FLASH_OP_AT], FlashOp::EraseAndWrite as u8);
        assert_eq!(&rt_pkt[BULK_WRITE_DATA_AT..BULK_WRITE_DATA_AT + 20], &rt_data);

        // Oversized bulk write must fail cleanly instead of panicking
        let too_big = [0u8; MAX_BULK_WRITE_DATA + 1];
        assert!(build_bulk_write(Vendor::BufferRt, 0, 5, &too_big, FlashOp::Normal).is_err());
    }

    #[test]
    fn test_sparse_rgb_run_grouping() {
        // WASD: (1,2) and contiguous row 2: (2,1), (2,2), (2,3) -> 2 packets total
        let ups = [
            (2u8, 3u8, [10, 20, 30]),
            (1u8, 2u8, [255, 0, 0]),
            (2u8, 1u8, [1, 2, 3]),
            (2u8, 2u8, [4, 5, 6]),
        ];
        let runs = group_sparse_rgb_runs(15, &ups);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0], (1, 2, vec![[255, 0, 0]]));
        assert_eq!(runs[1], (2, 1, vec![[1, 2, 3], [4, 5, 6], [10, 20, 30]]));

        // Long contiguous run > 9 splits into <= 9 LED chunks
        let long: Vec<(u8, u8, [u8; 3])> = (0..12u8).map(|c| (0, c, [c, c, c])).collect();
        let long_runs = group_sparse_rgb_runs(15, &long);
        assert_eq!(long_runs.len(), 2);
        assert_eq!(long_runs[0].0, 0);
        assert_eq!(long_runs[0].1, 0);
        assert_eq!(long_runs[0].2.len(), 9);
        assert_eq!(long_runs[1].0, 0);
        assert_eq!(long_runs[1].1, 9);
        assert_eq!(long_runs[1].2.len(), 3);
    }

    #[test]
    fn test_default_full_power_gain() {
        let s = AppSettings::default();
        assert!(!s.calibrated_led_gain);
        assert_eq!(s.gain(), RAW_LED_GAIN);
        assert_eq!(encode_rgb(255, 255, 255, s.gain()), [255, 255, 255]);
    }

    #[test]
    fn test_brightness_boost_rgb() {
        use crate::protocol::{boost_rgb, BRIGHTNESS_UI_MAX};
        assert_eq!(boost_rgb([10, 20, 30], 0.0), [10, 20, 30]);
        assert_eq!(boost_rgb([10, 20, 30], 210.0), [10, 20, 30]);
        let b = boost_rgb([100, 50, 0], BRIGHTNESS_UI_MAX as f32);
        assert!(b[0] > 200 && b[1] > 100 && b[2] == 0, "{b:?}");
        assert_eq!(boost_rgb([255, 255, 255], 500.0), [255, 255, 255]);
        assert_eq!(boost_rgb([200, 0, 0], 9999.0), boost_rgb([200, 0, 0], 500.0));
    }

    #[test]
    fn test_light_effects_full_catalog() {
        use crate::protocol::LIGHT_EFFECTS;
        assert_eq!(LIGHT_EFFECTS.len(), 21);
        let mut ids: Vec<u8> = LIGHT_EFFECTS.iter().map(|e| e.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 21);
    }

    fn all_caps() -> Capabilities {
        Capabilities {
            actuation: true,
            rapid_trigger: true,
            light: true,
            box_light: true,
            dead_band: true,
            feature: true,
            key_colors: true,
            keymap: true,
            advanced_keys: true,
            dks: true,
            tap_dance: true,
            macros: true,
            game_mode: true,
            bottom_optimize: true,
        }
    }

    fn tap(kc: u16) -> MacroStep {
        MacroStep { kind: "tap".into(), text: String::new(), keycode: kc, delay_ms: 0 }
    }

    #[test]
    fn test_macro_ext_keycode_never_emits_terminator() {
        // Low byte 0x00 used to land a 0x00 terminator inside the macro.
        for kc in [0x5200u16, 0x0100, 0x7F00, 0xFF00, 0x5221, 0x0101] {
            let blob = encode_macro(&[tap(kc), MacroStep {
                kind: "text".into(),
                text: "ok".into(),
                keycode: 0,
                delay_ms: 0,
            }])
            .unwrap();
            assert!(!blob.contains(&0x00), "0x{kc:04X} produced 0x00: {blob:02x?}");
            assert_eq!(decode_macro(&blob)[0], tap(kc));

            let buf = join_macro_buffer(&[blob.clone(), b"m1".to_vec()], 32).unwrap();
            let parts = split_macro_buffer(&buf, 2);
            assert_eq!(parts[0], blob);
            assert_eq!(parts[1], b"m1");
        }
        assert!(encode_macro(&[tap(0)]).is_err(), "KC_NO must be rejected");
        assert!(encode_macro(&[tap(0xFF01)]).is_err(), "> 0xFF00 is not representable");
    }

    fn connected_state(caps: Capabilities) -> BoardState {
        let mut st = BoardState {
            board: "MAD68 HE RGB".into(),
            product_id: "0x1058".into(),
            path: "/dev/hidraw5".into(),
            rows: 5,
            cols: 15,
            matrix_layers: 4,
            total_keys: 75,
            form_factor: "65".into(),
            board_verified: true,
            protocol_version: Some(9),
            protocol_version_known: true,
            writes_allowed: true,
            populated: vec![true; 75],
            actuation: vec![2.0; 75],
            rapid_trigger: Vec::new(),
            key_colors: vec![[40, 45, 55]; 75],
            light: None,
            box_light: None,
            dead_band: None,
            feature: None,
            game_mode: 0,
            bottom_optimize: 0,
            layers: Vec::new(),
            advanced_keys: Vec::new(),
            dks: Vec::new(),
            tap_dance: Vec::new(),
            macros: Vec::new(),
            macro_count: 0,
            macro_buffer_size: 0,
            capabilities: caps,
        };
        st.rapid_trigger = (0..75)
            .map(|i| RapidTrigger {
                row: (i / 15) as u8,
                col: (i % 15) as u8,
                enabled: false,
                release_mm: 0.30,
                press_mm: 0.30,
            })
            .collect();
        st
    }

    #[test]
    fn test_profile_capture_skips_unread_sections() {
        // Every read failed: fallback values must not reach the profile.
        let doc = capture_from_state("x", &connected_state(Capabilities::default())).unwrap();
        assert!(doc.actuation.is_empty());
        assert!(doc.rapid_trigger.is_empty());
        assert!(doc.key_colors.is_empty());
        assert_eq!(doc.game_mode, None);
        assert_eq!(doc.bottom_optimize, None);

        let doc = capture_from_state("x", &connected_state(all_caps())).unwrap();
        assert_eq!(doc.actuation.len(), 75);
        assert_eq!(doc.game_mode, Some(0));

        // Disconnected placeholder state (no device path) cannot be saved at all.
        let mut offline = connected_state(all_caps());
        offline.path.clear();
        assert!(capture_from_state("x", &offline).is_err());
    }

    #[test]
    fn test_profile_compat_and_legacy_json() {
        let mut doc = capture_from_state("x", &connected_state(all_caps())).unwrap();
        assert!(check_profile_compat(&doc, 5, 15).is_ok());
        doc.cols = 14;
        assert!(check_profile_compat(&doc, 5, 15).is_err());

        // v0.2.0 profiles stored plain numbers; they must still load.
        let legacy = r#"{"name":"old","light":null,"box_light":null,"dead_band":null,
            "feature":null,"game_mode":1,"bottom_optimize":0}"#;
        let parsed = parse_profile_json(legacy).unwrap();
        assert_eq!(parsed.game_mode, Some(1));
        assert_eq!(parsed.bottom_optimize, Some(0));
        assert_eq!((parsed.rows, parsed.cols), (5, 15));
    }

    fn iface(pid: u16, path: &str, report_id: bool) -> HidrawInterface {
        HidrawInterface {
            path: path.into(),
            vendor_id: 0x373B,
            product_id: pid,
            name: String::new(),
            interface_number: 1,
            usage_page: Some(0xFF60),
            usage: Some(0x61),
            has_report_id: report_id,
            accessible: true,
        }
    }

    #[test]
    fn test_config_interface_selection() {
        // A second board in bootloader mode must not hide a normal-mode MAD68.
        let mut boot = iface(0x2024, "/dev/hidraw1", false);
        boot.usage_page = None;
        let picked = select_config_interface(
            vec![boot.clone(), iface(0x1058, "/dev/hidraw5", false)],
            None,
            true,
        )
        .unwrap();
        assert_eq!(picked.path, "/dev/hidraw5");

        let err = select_config_interface(vec![boot], None, true).unwrap_err();
        assert!(err.to_string().contains("BOOTLOADER"));

        // Numbered-report interfaces would eat the VIA command byte: refuse them.
        assert!(select_config_interface(vec![iface(0x1058, "/dev/hidraw5", true)], None, true)
            .is_err());
    }
}
