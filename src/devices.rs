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
