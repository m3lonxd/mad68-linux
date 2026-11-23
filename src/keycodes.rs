//! QMK 16-bit keycode labels, categorized picker catalog, and matrix decoder.

pub fn label(keycode: u16) -> String {
    match keycode {
        0x0000 => "----".into(),
        0x0001 => "XXXX".into(),
        0x0004..=0x001D => {
            let ch = (b'A' + (keycode as u8 - 0x04)) as char;
            ch.to_string()
        }
        0x001E..=0x0027 => {
            let digits = b"1234567890";
            (digits[(keycode - 0x001E) as usize] as char).to_string()
        }
        0x0028 => "Enter".into(),
        0x0029 => "Esc".into(),
        0x002A => "Bspc".into(),
        0x002B => "Tab".into(),
        0x002C => "Space".into(),
        0x002D => "-".into(),
        0x002E => "=".into(),
        0x002F => "[".into(),
        0x0030 => "]".into(),
        0x0031 => "\\".into(),
        0x0032 => "#".into(),
        0x0033 => ";".into(),
        0x0034 => "'".into(),
        0x0035 => "`".into(),
        0x0036 => ",".into(),
        0x0037 => ".".into(),
        0x0038 => "/".into(),
        0x0039 => "Caps".into(),
        0x003A..=0x0045 => format!("F{}", keycode - 0x003A + 1),
        0x0046 => "PrtSc".into(),
        0x0047 => "ScrLk".into(),
        0x0048 => "Pause".into(),
        0x0049 => "Ins".into(),
        0x004A => "Home".into(),
        0x004B => "PgUp".into(),
        0x004C => "Del".into(),
        0x004D => "End".into(),
        0x004E => "PgDn".into(),
        0x004F => "→".into(),
        0x0050 => "←".into(),
        0x0051 => "↓".into(),
        0x0052 => "↑".into(),
        0x0065 => "Menu".into(),
        0x0068..=0x0073 => format!("F{}", keycode - 0x0068 + 13),
        0x00E0 => "LCtl".into(),
        0x00E1 => "LSft".into(),
        0x00E2 => "LAlt".into(),
        0x00E3 => "LWin".into(),
        0x00E4 => "RCtl".into(),
        0x00E5 => "RSft".into(),
        0x00E6 => "RAlt".into(),
        0x00E7 => "RWin".into(),
        0x00A5 => "Power".into(),
        0x00A6 => "Sleep".into(),
        0x00A8 => "Mute".into(),
        0x00A9 => "Vol+".into(),
        0x00AA => "Vol-".into(),
        0x00AB => "Next".into(),
        0x00AC => "Prev".into(),
        0x00AD => "Stop".into(),
        0x00AE => "Play".into(),
        0x00BD => "Bri+".into(),
        0x00BE => "Bri-".into(),
        0x7800 => "RGB+".into(),
        0x7801 => "RGB-".into(),
        0x7802 => "RGB Mod".into(),
        0x7803 => "RGB Hız+".into(),
        0x7804 => "RGB Hız-".into(),
        0x5200..=0x521F => format!("TO({})", keycode - 0x5200),
        0x5220..=0x523F => format!("MO({})", keycode - 0x5220),
        0x5240..=0x525F => format!("DF({})", keycode - 0x5240),
        0x5260..=0x527F => format!("TG({})", keycode - 0x5260),
        0x5280..=0x529F => format!("OSL({})", keycode - 0x5280),
        0x7700..=0x770F => format!("M{}", keycode - 0x7700),
        0x0000..=0x00FF => format!("0x{keycode:02X}"),
        _ => format!("0x{keycode:04X}"),
    }
}

pub fn decode_keymap(keymap: &[u8], layer: usize, rows: usize, cols: usize) -> Vec<Vec<u16>> {
    let mut out = Vec::with_capacity(rows);
    for row in 0..rows {
        let mut cells = Vec::with_capacity(cols);
        for col in 0..cols {
            let off = ((layer * rows + row) * cols + col) * 2;
            let kc = if off + 2 <= keymap.len() {
                u16::from_be_bytes([keymap[off], keymap[off + 1]])
            } else {
                0
            };
            cells.push(kc);
        }
        out.push(cells);
    }
    out
}

pub fn basic_key_options() -> Vec<(String, u16)> {
    let mut items = vec![
        ("---- (Boş)".into(), 0x0000),
        ("Esc".into(), 0x0029),
        ("Tab".into(), 0x002B),
        ("Caps".into(), 0x0039),
        ("Enter".into(), 0x0028),
        ("Bspc".into(), 0x002A),
        ("Space".into(), 0x002C),
        ("LCtl".into(), 0x00E0),
        ("LShift".into(), 0x00E1),
        ("LAlt".into(), 0x00E2),
        ("LWin".into(), 0x00E3),
        ("RCtl".into(), 0x00E4),
        ("RShift".into(), 0x00E5),
        ("RAlt".into(), 0x00E6),
        ("RWin".into(), 0x00E7),
    ];
    for i in 0..26u16 {
        items.push((((b'A' + i as u8) as char).to_string(), 0x0004 + i));
    }
    for (i, ch) in "1234567890".chars().enumerate() {
        items.push((ch.to_string(), 0x001E + i as u16));
    }
    for i in 0..12u16 {
        items.push((format!("F{}", i + 1), 0x003A + i));
    }
    items.extend([
        ("↑".into(), 0x0052),
        ("↓".into(), 0x0051),
        ("←".into(), 0x0050),
        ("→".into(), 0x004F),
        ("Del".into(), 0x004C),
        ("PgUp".into(), 0x004B),
        ("PgDn".into(), 0x004E),
        ("Home".into(), 0x004A),
        ("End".into(), 0x004D),
    ]);
    items
}

pub fn picker_categories() -> Vec<(&'static str, Vec<(String, u16)>)> {
    let letters: Vec<_> = (0..26u16)
        .map(|i| (((b'A' + i as u8) as char).to_string(), 0x0004 + i))
        .collect();
    let mut numbers: Vec<_> = "1234567890"
        .chars()
        .enumerate()
        .map(|(i, c)| (c.to_string(), 0x001E + i as u16))
        .collect();
    numbers.extend([
        ("-".into(), 0x002D), ("=".into(), 0x002E), ("[".into(), 0x002F),
        ("]".into(), 0x0030), ("\\".into(), 0x0031), (";".into(), 0x0033),
        ("'".into(), 0x0034), ("`".into(), 0x0035), (",".into(), 0x0036),
        (".".into(), 0x0037), ("/".into(), 0x0038),
    ]);
    let nav = vec![
        ("Esc".into(), 0x0029), ("Tab".into(), 0x002B), ("Caps".into(), 0x0039),
        ("Enter".into(), 0x0028), ("Bspc".into(), 0x002A), ("Space".into(), 0x002C),
        ("Ins".into(), 0x0049), ("Del".into(), 0x004C), ("Home".into(), 0x004A),
        ("End".into(), 0x004D), ("PgUp".into(), 0x004B), ("PgDn".into(), 0x004E),
        ("↑".into(), 0x0052), ("↓".into(), 0x0051), ("←".into(), 0x0050),
        ("→".into(), 0x004F), ("PrtSc".into(), 0x0046), ("ScrLk".into(), 0x0047),
        ("Pause".into(), 0x0048), ("Menu".into(), 0x0065),
    ];
    let mods = vec![
        ("LCtl".into(), 0x00E0), ("LShift".into(), 0x00E1), ("LAlt".into(), 0x00E2),
        ("LWin".into(), 0x00E3), ("RCtl".into(), 0x00E4), ("RShift".into(), 0x00E5),
        ("RAlt".into(), 0x00E6), ("RWin".into(), 0x00E7),
    ];
    let fn_keys: Vec<_> = (0..12u16)
        .map(|i| (format!("F{}", i + 1), 0x003A + i))
        .chain((0..12u16).map(|i| (format!("F{}", i + 13), 0x0068 + i)))
        .collect();
    let media = vec![
        ("Sessiz".into(), 0x00A8), ("Ses+".into(), 0x00A9), ("Ses-".into(), 0x00AA),
        ("Oynat/Duraklat".into(), 0x00AE), ("Sonraki".into(), 0x00AB), ("Önceki".into(), 0x00AC),
        ("Durdur".into(), 0x00AD), ("Parlak+".into(), 0x00BD), ("Parlak-".into(), 0x00BE),
    ];
    let mut layers = Vec::new();
    for i in 0..4u16 {
        layers.push((format!("MO({i})"), 0x5220 + i));
    }
    for i in 0..4u16 {
        layers.push((format!("TG({i})"), 0x5260 + i));
    }
    for i in 0..4u16 {
        layers.push((format!("TO({i})"), 0x5200 + i));
    }
    for i in 0..4u16 {
        layers.push((format!("DF({i})"), 0x5240 + i));
    }
    for i in 0..4u16 {
        layers.push((format!("OSL({i})"), 0x5280 + i));
    }
    let macros: Vec<_> = (0..16u16).map(|i| (format!("Makro M{i}"), 0x7700 + i)).collect();
    let special = vec![
        ("Boş (KC_NO)".into(), 0x0000),
        ("Şeffaf (KC_TRNS)".into(), 0x0001),
    ];

    vec![
        ("Harfler", letters),
        ("Rakam & Sembol", numbers),
        ("Navigasyon", nav),
        ("Modifiye", mods),
        ("Fonksiyon", fn_keys),
        ("Medya", media),
        ("Katmanlar", layers),
        ("Makrolar", macros),
        ("Özel", special),
    ]
}
