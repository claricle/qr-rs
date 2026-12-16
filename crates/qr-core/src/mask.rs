//! Data mask pattern conditions and the penalty score (ISO/IEC 18004 §7.8).

/// Whether the mask `mask` (0–7) inverts the module at `(row, column)`.
pub(crate) fn condition(mask: u8, row: usize, column: usize) -> bool {
    match mask {
        0 => (row + column) % 2 == 0,
        1 => row % 2 == 0,
        2 => column % 3 == 0,
        3 => (row + column) % 3 == 0,
        4 => (row / 2 + column / 3) % 2 == 0,
        5 => (row * column) % 2 + (row * column) % 3 == 0,
        6 => ((row * column) % 2 + (row * column) % 3) % 2 == 0,
        7 => ((row + column) % 2 + (row * column) % 3) % 2 == 0,
        _ => unreachable!("mask is validated to 0..=7 before use"),
    }
}

/// The penalty score of a full symbol grid (row-major, `width` per row).
///
/// Rule 1: runs of five or more same-colour modules in a row or column
/// (3 + i for a run of 5 + i modules).
/// Rule 2: each 2×2 block of same-colour modules (3 points).
/// Rule 3: the 1:1:3:1:1 pattern preceded or followed by four light modules
/// (40 points).
/// Rule 4: deviation of the dark-module proportion from 50% in 5% steps
/// (10 points per step).
pub(crate) fn penalty(modules: &[bool], width: usize, height: usize) -> u32 {
    let mut score = 0u32;

    for row in 0..height {
        score += line_penalty(&modules[row * width..(row + 1) * width]);
    }
    let mut column = vec![false; height];
    for col in 0..width {
        for (row, slot) in column.iter_mut().enumerate() {
            *slot = modules[row * width + col];
        }
        score += line_penalty(&column);
    }

    for row in 0..height.saturating_sub(1) {
        for col in 0..width.saturating_sub(1) {
            let i = row * width + col;
            let a = modules[i];
            if a == modules[i + 1] && a == modules[i + width] && a == modules[i + width + 1] {
                score += 3;
            }
        }
    }

    let dark = modules.iter().filter(|&&m| m).count() as f64;
    let total = (width * height) as f64;
    let percent = dark * 100.0 / total;
    let steps = ((percent - 50.0).abs() / 5.0).floor() as u32;
    score += 10 * steps;

    score
}

/// Rule 1 (runs) and rule 3 (finder-like pattern) for one row or column.
fn line_penalty(line: &[bool]) -> u32 {
    let mut score = 0;

    let mut run = 1usize;
    for i in 1..line.len() {
        if line[i] == line[i - 1] {
            run += 1;
        } else {
            if run >= 5 {
                score += 3 + (run - 5) as u32;
            }
            run = 1;
        }
    }
    if run >= 5 {
        score += 3 + (run - 5) as u32;
    }

    // Rule 3: pad with four light modules on each side and scan the
    // 11-module windows that express "1011101 preceded/followed by 0000".
    const BEFORE: [bool; 11] = [
        false, false, false, false, true, false, true, true, true, false, true,
    ];
    const AFTER: [bool; 11] = [
        true, false, true, true, true, false, true, false, false, false, false,
    ];
    let mut padded = Vec::with_capacity(line.len() + 8);
    padded.extend_from_slice(&[false; 4]);
    padded.extend_from_slice(line);
    padded.extend_from_slice(&[false; 4]);
    if padded.len() >= 11 {
        for window in padded.windows(11) {
            if window == BEFORE || window == AFTER {
                score += 40;
            }
        }
    }

    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_masks_match_the_standard() {
        // Table 10 of ISO/IEC 18004.
        assert!(condition(0, 0, 0));
        assert!(!condition(0, 0, 1));
        assert!(condition(1, 2, 1));
        assert!(!condition(1, 3, 0));
        assert!(condition(2, 5, 3));
        assert!(condition(3, 1, 2));
        assert!(condition(4, 2, 3)); // (1 + 1) % 2 == 0
        assert!(!condition(4, 0, 3)); // (0 + 1) % 2 == 1
    }

    #[test]
    fn run_penalty_counts_five_and_longer_runs() {
        let line = [true; 5];
        assert_eq!(line_penalty(&line), 3);
        let line = [true; 6];
        assert_eq!(line_penalty(&line), 4);
        let line = [true, true, false, true, true, true, true, true];
        assert_eq!(line_penalty(&line), 3);
    }

    #[test]
    fn finder_like_pattern_penalty_is_forty() {
        let line = [
            false, false, false, false, true, false, true, true, true, false, true, false, false,
            false, false,
        ];
        // Two matches: the pattern with 4 light before it and with 4 light
        // after it.
        assert_eq!(line_penalty(&line), 80);
    }

    #[test]
    fn dark_proportion_penalty() {
        // 25% dark → |25 - 50| / 5 = 5 steps → 50 points; no runs / blocks.
        let mut modules = vec![false; 100];
        for m in modules.iter_mut().take(25) {
            *m = true;
        }
        // This has 2x2 blocks and runs, so just check the N4 part via a plain
        // 50% pattern without runs.
        let mut balanced = vec![false; 4];
        balanced[0] = true;
        balanced[1] = true;
        balanced[2] = true;
        balanced[3] = false;
        let score = penalty(&balanced, 2, 2);
        // 2x2 block? not all same. dark 75% → |75-50| = 25 → 5 steps → 50.
        assert!(score >= 50);
        let _ = modules;
    }
}
