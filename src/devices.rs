//! DuckBread controller keyboard registry (VID 0x373B).

pub const VENDOR_ID: u16 = 0x373B;

#[derive(Debug, Clone, Copy)]
pub struct BoardSpec {
    pub product_id: u16,
    pub name: &'static str,
    pub rows: usize,
    pub cols: usize,
    pub layers: usize,
    pub bootloader_id: u16,
    pub verified: bool,
}

impl BoardSpec {
    pub const fn total_keys(self) -> usize {
        self.rows * self.cols
    }

    pub const fn form_factor(self) -> &'static str {
        if self.cols <= 8 {
            "macropad"
        } else if self.cols <= 14 {
            "60"
        } else {
            "65"
        }
    }
}

pub const DEFAULT_BOARD: BoardSpec = BoardSpec {
    product_id: 0x1058,
    name: "MAD68 HE RGB",
    rows: 5,
    cols: 15,
    layers: 4,
    bootloader_id: 0x2024,
    verified: true,
};

pub const BOARDS: &[BoardSpec] = &[
    // 60% family (5x14)
    BoardSpec { product_id: 0x1053, name: "MAD60 HE",         rows: 5, cols: 14, layers: 4, bootloader_id: 0x201F, verified: true },
    BoardSpec { product_id: 0x1054, name: "MAD60 HE RGB",     rows: 5, cols: 14, layers: 4, bootloader_id: 0x2020, verified: false },
    BoardSpec { product_id: 0x1055, name: "MAD60 HE Ultra",   rows: 5, cols: 14, layers: 4, bootloader_id: 0x2021, verified: false },
    BoardSpec { product_id: 0x1056, name: "MAD60 HE Limited", rows: 5, cols: 14, layers: 4, bootloader_id: 0x2022, verified: false },
    BoardSpec { product_id: 0x10AD, name: "MAD60 Pro",        rows: 5, cols: 14, layers: 4, bootloader_id: 0x2053, verified: false },
    BoardSpec { product_id: 0x1120, name: "MAD60 HE V2",      rows: 5, cols: 14, layers: 4, bootloader_id: 0x210B, verified: false },
    BoardSpec { product_id: 0x10F6, name: "MAD Light 60 HE",  rows: 5, cols: 14, layers: 4, bootloader_id: 0x2085, verified: false },
    BoardSpec { product_id: 0x110B, name: "MAD63 HE",         rows: 5, cols: 14, layers: 4, bootloader_id: 0x2102, verified: false },
    BoardSpec { product_id: 0x112A, name: "Z60",              rows: 5, cols: 14, layers: 4, bootloader_id: 0x2115, verified: false },
    // 65% / 68 family (5x15)
    BoardSpec { product_id: 0x1057, name: "MAD68 HE",         rows: 5, cols: 15, layers: 4, bootloader_id: 0x2023, verified: false },
    DEFAULT_BOARD,
    BoardSpec { product_id: 0x1059, name: "MAD68 HE Ultra",   rows: 5, cols: 15, layers: 4, bootloader_id: 0x2025, verified: false },
    BoardSpec { product_id: 0x105A, name: "MAD68 HE Limited", rows: 5, cols: 15, layers: 4, bootloader_id: 0x2026, verified: false },
    BoardSpec { product_id: 0x10A7, name: "MAD68 R",          rows: 5, cols: 15, layers: 4, bootloader_id: 0x204E, verified: false },
    BoardSpec { product_id: 0x10D6, name: "MAD68 Pro",        rows: 5, cols: 15, layers: 4, bootloader_id: 0x2075, verified: false },
    BoardSpec { product_id: 0x1123, name: "MAD68 HE V2",      rows: 5, cols: 15, layers: 4, bootloader_id: 0x210E, verified: false },
    BoardSpec { product_id: 0x1144, name: "MAD Light 68 HE",  rows: 5, cols: 15, layers: 4, bootloader_id: 0x212D, verified: false },
    BoardSpec { product_id: 0x1136, name: "Z68",              rows: 5, cols: 15, layers: 4, bootloader_id: 0x2121, verified: false },
    BoardSpec { product_id: 0x1139, name: "MAG68",            rows: 5, cols: 15, layers: 4, bootloader_id: 0x2124, verified: false },
    BoardSpec { product_id: 0x10A3, name: "FIRE68",           rows: 5, cols: 15, layers: 4, bootloader_id: 0x204A, verified: false },
    BoardSpec { product_id: 0x10A9, name: "FIRE68",           rows: 5, cols: 15, layers: 4, bootloader_id: 0x2050, verified: false },
    BoardSpec { product_id: 0x10AA, name: "FIRE68 Pro",       rows: 5, cols: 15, layers: 4, bootloader_id: 0x2051, verified: false },
    BoardSpec { product_id: 0x10A4, name: "FIRE68 Ultra",     rows: 5, cols: 15, layers: 4, bootloader_id: 0x204B, verified: false },
    BoardSpec { product_id: 0x10AB, name: "FIRE68 Ultra",     rows: 5, cols: 15, layers: 4, bootloader_id: 0x2052, verified: false },
    // Macropad (5x6)
    BoardSpec { product_id: 0x107D, name: "MAD Smart",        rows: 5, cols: 6,  layers: 4, bootloader_id: 0x2035, verified: false },
];

pub fn lookup(product_id: u16) -> Option<BoardSpec> {
    BOARDS.iter().copied().find(|b| b.product_id == product_id)
}

pub fn describe(product_id: u16) -> BoardSpec {
    lookup(product_id).unwrap_or(BoardSpec {
        product_id,
        name: "Bilinmeyen DuckBread Kart",
        rows: DEFAULT_BOARD.rows,
        cols: DEFAULT_BOARD.cols,
        layers: DEFAULT_BOARD.layers,
        bootloader_id: 0,
        verified: false,
    })
}

pub fn is_bootloader_pid(product_id: u16) -> bool {
    BOARDS.iter().any(|b| b.bootloader_id == product_id)
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn lookup_finds_known_and_rejects_unknown_pids() {
        let b = lookup(0x1058).expect("default board must exist");
        assert_eq!(b.name, "MAD68 HE RGB");
        assert_eq!(lookup(0x1053).unwrap().name, "MAD60 HE");
        assert_eq!(lookup(0x107D).unwrap().name, "MAD Smart");
        assert!(lookup(0x0000).is_none());
        assert!(lookup(0xFFFF).is_none());
    }

    #[test]
    fn default_board_is_in_catalog_and_verified() {
        assert_eq!(DEFAULT_BOARD.product_id, 0x1058);
        assert!(DEFAULT_BOARD.verified);
        assert!(BOARDS.iter().any(|b| b.product_id == DEFAULT_BOARD.product_id));
        assert_eq!(DEFAULT_BOARD.total_keys(), 75);
    }

    #[test]
    fn product_ids_are_unique() {
        let mut seen = HashSet::new();
        for b in BOARDS {
            assert!(seen.insert(b.product_id), "duplicate PID {:#06x}", b.product_id);
        }
    }

    #[test]
    fn bootloader_ids_are_unique_nonzero_and_distinct_from_pids() {
        let pids: HashSet<u16> = BOARDS.iter().map(|b| b.product_id).collect();
        let mut seen = HashSet::new();
        for b in BOARDS {
            assert_ne!(b.bootloader_id, 0, "{} has no bootloader id", b.name);
            assert!(seen.insert(b.bootloader_id), "duplicate bootloader {:#06x}", b.bootloader_id);
            assert!(!pids.contains(&b.bootloader_id), "bootloader id collides with PID: {:#06x}", b.bootloader_id);
        }
    }

    #[test]
    fn matrix_dimensions_and_layers_are_sane() {
        for b in BOARDS {
            assert!(b.rows > 0 && b.cols > 0, "{} has empty matrix", b.name);
            assert!(b.rows <= 8 && b.cols <= 16, "{} matrix out of range", b.name);
            assert_eq!(b.layers, 4, "{} layer count", b.name);
            assert_eq!(b.total_keys(), b.rows * b.cols);
        }
    }

    #[test]
    fn form_factor_follows_column_count() {
        assert_eq!(lookup(0x107D).unwrap().form_factor(), "macropad");
        assert_eq!(lookup(0x1053).unwrap().form_factor(), "60");
        assert_eq!(DEFAULT_BOARD.form_factor(), "65");
        let edge = |cols| BoardSpec { cols, ..DEFAULT_BOARD }.form_factor();
        assert_eq!(edge(8), "macropad");
        assert_eq!(edge(9), "60");
        assert_eq!(edge(14), "60");
        assert_eq!(edge(15), "65");
    }

    #[test]
    fn family_dimensions_match_names() {
        for b in BOARDS {
            if b.name.starts_with("MAD60") || b.name.starts_with("MAD63") {
                assert_eq!((b.rows, b.cols), (5, 14), "{}", b.name);
            }
            if b.name.starts_with("MAD68") || b.name.starts_with("FIRE68") {
                assert_eq!((b.rows, b.cols), (5, 15), "{}", b.name);
            }
        }
    }

    #[test]
    fn describe_returns_catalog_entry_or_safe_fallback() {
        let known = describe(0x1058);
        assert_eq!(known.name, "MAD68 HE RGB");
        assert!(known.verified);

        let unknown = describe(0xBEEF);
        assert_eq!(unknown.product_id, 0xBEEF);
        assert_eq!(unknown.rows, DEFAULT_BOARD.rows);
        assert_eq!(unknown.cols, DEFAULT_BOARD.cols);
        assert_eq!(unknown.layers, DEFAULT_BOARD.layers);
        assert_eq!(unknown.bootloader_id, 0);
        assert!(!unknown.verified);
    }

    #[test]
    fn bootloader_pid_detection() {
        assert!(is_bootloader_pid(0x2024)); // MAD68 HE RGB bootloader
        assert!(is_bootloader_pid(0x2035)); // MAD Smart bootloader
        assert!(!is_bootloader_pid(0x1058)); // application PID
        assert!(!is_bootloader_pid(0));
    }

    #[test]
    fn vendor_id_constant() {
        assert_eq!(VENDOR_ID, 0x373B);
    }
}

#[cfg(test)]
mod extra_devices_tests {
    use super::*;

    #[test]
    fn describe_unknown_uses_verified_false_and_65_defaults() {
        let fb = describe(0xFFFF);
        assert_eq!(fb.form_factor(), "65");
        assert_eq!(fb.total_keys(), 75);
        assert_eq!(fb.rows, DEFAULT_BOARD.rows);
        assert_eq!(fb.cols, DEFAULT_BOARD.cols);
        assert_eq!(fb.bootloader_id, 0);
        assert!(!fb.verified);
        assert!(!is_bootloader_pid(0xFFFF));
    }

    #[test]
    fn form_factor_distinguishes_60_65_and_macropad() {
        assert_eq!(describe(0x1053).form_factor(), "60");
        assert_eq!(describe(0x107D).form_factor(), "macropad");
        assert!(is_bootloader_pid(DEFAULT_BOARD.bootloader_id));
    }
}
