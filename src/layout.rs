//! Physical keyboard geometry and fallback key legends for MAD68 HE (65%) and 60%.

pub const LAYOUT_65: &[&[(usize, usize, f32)]] = &[
    &[(0,0,1.0),(0,1,1.0),(0,2,1.0),(0,3,1.0),(0,4,1.0),(0,5,1.0),(0,6,1.0),(0,7,1.0),(0,8,1.0),(0,9,1.0),(0,10,1.0),(0,11,1.0),(0,12,1.0),(0,13,2.0),(0,14,1.0)],
    &[(1,0,1.5),(1,1,1.0),(1,2,1.0),(1,3,1.0),(1,4,1.0),(1,5,1.0),(1,6,1.0),(1,7,1.0),(1,8,1.0),(1,9,1.0),(1,10,1.0),(1,11,1.0),(1,12,1.0),(1,13,1.5),(1,14,1.0)],
    &[(2,0,1.75),(2,1,1.0),(2,2,1.0),(2,3,1.0),(2,4,1.0),(2,5,1.0),(2,6,1.0),(2,7,1.0),(2,8,1.0),(2,9,1.0),(2,10,1.0),(2,11,1.0),(2,13,2.25),(2,14,1.0)],
    &[(3,0,2.25),(3,2,1.0),(3,3,1.0),(3,4,1.0),(3,5,1.0),(3,6,1.0),(3,7,1.0),(3,8,1.0),(3,9,1.0),(3,10,1.0),(3,11,1.0),(3,12,1.75),(3,13,1.0),(3,14,1.0)],
    &[(4,0,1.25),(4,1,1.25),(4,2,1.25),(4,6,6.25),(4,9,1.0),(4,10,1.0),(4,11,1.0),(4,12,1.0),(4,13,1.0),(4,14,1.0)],
];

pub const LAYOUT_60: &[&[(usize, usize, f32)]] = &[
    &[(0,0,1.0),(0,1,1.0),(0,2,1.0),(0,3,1.0),(0,4,1.0),(0,5,1.0),(0,6,1.0),(0,7,1.0),(0,8,1.0),(0,9,1.0),(0,10,1.0),(0,11,1.0),(0,12,1.0),(0,13,2.0)],
    &[(1,0,1.5),(1,1,1.0),(1,2,1.0),(1,3,1.0),(1,4,1.0),(1,5,1.0),(1,6,1.0),(1,7,1.0),(1,8,1.0),(1,9,1.0),(1,10,1.0),(1,11,1.0),(1,12,1.0),(1,13,1.5)],
    &[(2,0,1.75),(2,1,1.0),(2,2,1.0),(2,3,1.0),(2,4,1.0),(2,5,1.0),(2,6,1.0),(2,7,1.0),(2,8,1.0),(2,9,1.0),(2,10,1.0),(2,11,1.0),(2,13,2.25)],
    &[(3,0,2.25),(3,2,1.0),(3,3,1.0),(3,4,1.0),(3,5,1.0),(3,6,1.0),(3,7,1.0),(3,8,1.0),(3,9,1.0),(3,10,1.0),(3,11,1.0),(3,13,2.75)],
    &[(4,0,1.25),(4,1,1.25),(4,2,1.25),(4,6,6.25),(4,10,1.25),(4,11,1.25),(4,12,1.25),(4,13,1.25)],
];

pub fn layout_for(rows: usize, cols: usize) -> Vec<Vec<(usize, usize, f32)>> {
    if rows == 5 && cols == 15 {
        return LAYOUT_65.iter().map(|r| r.to_vec()).collect();
    }
    if rows == 5 && cols == 14 {
        return LAYOUT_60.iter().map(|r| r.to_vec()).collect();
    }
    (0..rows)
        .map(|r| (0..cols).map(|c| (r, c, 1.0)).collect())
        .collect()
}

pub fn fallback_legend(row: usize, col: usize, cols: usize) -> String {
    if row == 0 && (1..=12).contains(&col) {
        return "1234567890-=".chars().nth(col - 1).unwrap().to_string();
    }
    if row == 1 && (1..=12).contains(&col) {
        return "QWERTYUIOP[]".chars().nth(col - 1).unwrap().to_string();
    }
    if row == 2 && (1..=11).contains(&col) {
        return "ASDFGHJKL;'".chars().nth(col - 1).unwrap().to_string();
    }
    if row == 3 && (2..=11).contains(&col) {
        return "ZXCVBNM,./".chars().nth(col - 2).unwrap().to_string();
    }

    if cols == 15 {
        return match (row, col) {
            (0, 0) => "Esc", (0, 13) => "Bspc", (0, 14) => "Del",
            (1, 0) => "Tab", (1, 13) => "\\", (1, 14) => "PgUp",
            (2, 0) => "Caps", (2, 13) => "Enter", (2, 14) => "PgDn",
            (3, 0) => "Shift", (3, 12) => "Shift", (3, 13) => "↑", (3, 14) => "End",
            (4, 0) => "Ctrl", (4, 1) => "Win", (4, 2) => "Alt", (4, 6) => "Space",
            (4, 9) => "Alt", (4, 10) => "Fn", (4, 11) => "Ctrl",
            (4, 12) => "←", (4, 13) => "↓", (4, 14) => "→",
            _ => return format!("r{row}c{col}"),
        }.into();
    }

    match (row, col) {
        (0, 0) => "Esc", (0, 13) => "Bspc",
        (1, 0) => "Tab", (1, 13) => "\\",
        (2, 0) => "Caps", (2, 13) => "Enter",
        (3, 0) => "Shift", (3, 13) => "Shift",
        (4, 0) => "Ctrl", (4, 1) => "Win", (4, 2) => "Alt", (4, 6) => "Space",
        (4, 10) => "Alt", (4, 11) => "Fn", (4, 12) => "Menu", (4, 13) => "Ctrl",
        _ => return format!("r{row}c{col}"),
    }.into()
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn row_width(row: &[(usize, usize, f32)]) -> f32 {
        row.iter().map(|k| k.2).sum()
    }

    #[test]
    fn layout_65_has_five_rows_and_uniform_width() {
        assert_eq!(LAYOUT_65.len(), 5);
        for (i, row) in LAYOUT_65.iter().enumerate() {
            assert!((row_width(row) - 16.0).abs() < 1e-4, "row {i} width {}", row_width(row));
        }
    }

    #[test]
    fn layout_60_has_five_rows_and_uniform_width() {
        assert_eq!(LAYOUT_60.len(), 5);
        for (i, row) in LAYOUT_60.iter().enumerate() {
            assert!((row_width(row) - 15.0).abs() < 1e-4, "row {i} width {}", row_width(row));
        }
    }

    #[test]
    fn matrix_coordinates_are_unique_in_bounds_and_row_consistent() {
        for (layout, cols) in [(LAYOUT_65, 15usize), (LAYOUT_60, 14usize)] {
            let mut seen = HashSet::new();
            for (ri, row) in layout.iter().enumerate() {
                let mut last_col = None;
                for &(r, c, w) in row.iter() {
                    assert_eq!(r, ri, "key ({r},{c}) listed under row {ri}");
                    assert!(c < cols, "col {c} out of bounds for {cols} cols");
                    assert!((1.0..=7.0).contains(&w), "implausible key width {w}");
                    assert!(seen.insert((r, c)), "duplicate matrix position ({r},{c})");
                    if let Some(prev) = last_col {
                        assert!(c > prev, "columns not strictly increasing in row {ri}");
                    }
                    last_col = Some(c);
                }
            }
        }
    }

    #[test]
    fn key_counts_match_physical_boards() {
        let n65: usize = LAYOUT_65.iter().map(|r| r.len()).sum();
        let n60: usize = LAYOUT_60.iter().map(|r| r.len()).sum();
        assert_eq!(n65, 68);
        assert_eq!(n60, 61);
    }

    #[test]
    fn spacebar_is_widest_key_at_expected_position() {
        for layout in [LAYOUT_65, LAYOUT_60] {
            let space = layout[4].iter().find(|k| k.1 == 6).unwrap();
            assert_eq!(space.2, 6.25);
            let max = layout.iter().flat_map(|r| r.iter()).map(|k| k.2).fold(0.0f32, f32::max);
            assert_eq!(max, 6.25);
        }
    }

    #[test]
    fn layout_for_known_sizes_returns_static_tables() {
        let l65 = layout_for(5, 15);
        assert_eq!(l65.len(), 5);
        assert_eq!(l65[0].len(), LAYOUT_65[0].len());
        assert_eq!(l65[4], LAYOUT_65[4].to_vec());

        let l60 = layout_for(5, 14);
        assert_eq!(l60[0].len(), LAYOUT_60[0].len());
        assert_eq!(l60[3], LAYOUT_60[3].to_vec());
    }

    #[test]
    fn layout_for_unknown_size_generates_full_unit_grid() {
        let g = layout_for(5, 6);
        assert_eq!(g.len(), 5);
        for (r, row) in g.iter().enumerate() {
            assert_eq!(row.len(), 6);
            for (c, k) in row.iter().enumerate() {
                assert_eq!(*k, (r, c, 1.0));
            }
        }
        assert!(layout_for(0, 10).is_empty());
        let empty_cols = layout_for(3, 0);
        assert_eq!(empty_cols.len(), 3);
        assert!(empty_cols.iter().all(|r| r.is_empty()));
        // Dimensions other than 5x14/5x15 never use the static tables.
        assert_eq!(layout_for(4, 15).len(), 4);
    }

    #[test]
    fn fallback_legend_alphanumeric_block() {
        assert_eq!(fallback_legend(0, 1, 15), "1");
        assert_eq!(fallback_legend(0, 10, 15), "0");
        assert_eq!(fallback_legend(0, 12, 15), "=");
        assert_eq!(fallback_legend(1, 1, 15), "Q");
        assert_eq!(fallback_legend(1, 12, 14), "]");
        assert_eq!(fallback_legend(2, 1, 15), "A");
        assert_eq!(fallback_legend(2, 11, 15), "'");
        assert_eq!(fallback_legend(3, 2, 15), "Z");
        assert_eq!(fallback_legend(3, 11, 15), "/");
    }

    #[test]
    fn fallback_legend_65_specials() {
        assert_eq!(fallback_legend(0, 0, 15), "Esc");
        assert_eq!(fallback_legend(0, 14, 15), "Del");
        assert_eq!(fallback_legend(1, 14, 15), "PgUp");
        assert_eq!(fallback_legend(2, 14, 15), "PgDn");
        assert_eq!(fallback_legend(3, 13, 15), "↑");
        assert_eq!(fallback_legend(4, 6, 15), "Space");
        assert_eq!(fallback_legend(4, 12, 15), "←");
        assert_eq!(fallback_legend(4, 14, 15), "→");
    }

    #[test]
    fn fallback_legend_60_specials() {
        assert_eq!(fallback_legend(0, 13, 14), "Bspc");
        assert_eq!(fallback_legend(2, 13, 14), "Enter");
        assert_eq!(fallback_legend(3, 13, 14), "Shift");
        assert_eq!(fallback_legend(4, 11, 14), "Fn");
        assert_eq!(fallback_legend(4, 12, 14), "Menu");
    }

    #[test]
    fn fallback_legend_unmapped_positions_use_rc_label() {
        assert_eq!(fallback_legend(3, 1, 15), "r3c1");
        assert_eq!(fallback_legend(4, 3, 15), "r4c3");
        assert_eq!(fallback_legend(4, 3, 14), "r4c3");
        assert_eq!(fallback_legend(7, 9, 6), "r7c9");
    }

    #[test]
    fn every_physical_key_gets_a_nonempty_legend() {
        for (layout, cols) in [(LAYOUT_65, 15usize), (LAYOUT_60, 14usize)] {
            for &(r, c, _) in layout.iter().flat_map(|row| row.iter()) {
                assert!(!fallback_legend(r, c, cols).is_empty());
            }
        }
    }
}

#[cfg(test)]
mod extra_layout_tests {
    use super::*;

    #[test]
    fn layout_for_known_and_custom_dimensions() {
        assert_eq!(layout_for(5, 15).len(), 5);
        assert_eq!(layout_for(5, 14).len(), 5);
        let custom = layout_for(3, 4);
        assert_eq!(custom.len(), 3);
        assert_eq!(custom[0].len(), 4);
        assert_eq!(custom[2][3], (2, 3, 1.0));
    }

    #[test]
    fn fallback_legend_covers_60_and_65_differences() {
        assert_eq!(fallback_legend(0, 1, 15), "1");
        assert_eq!(fallback_legend(0, 14, 15), "Del");
        assert_eq!(fallback_legend(4, 6, 14), "Space");
        assert_eq!(fallback_legend(4, 12, 14), "Menu");
        assert_eq!(fallback_legend(9, 9, 15), "r9c9");
    }
}
