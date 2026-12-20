//! Reed–Solomon error correction over GF(2^8) with the QR Code primitive
//! polynomial x^8 + x^4 + x^3 + x^2 + 1 (0x11D).

struct Tables {
    exp: [u8; 512],
    log: [u8; 256],
}

const fn build_tables() -> Tables {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    let mut i = 0;
    while i < 255 {
        exp[i] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= 0x11D;
        }
        i += 1;
    }
    while i < 512 {
        exp[i] = exp[i - 255];
        i += 1;
    }
    Tables { exp, log }
}

static TABLES: Tables = build_tables();

fn multiply(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        0
    } else {
        TABLES.exp
            [usize::from(TABLES.log[usize::from(a)]) + usize::from(TABLES.log[usize::from(b)])]
    }
}

/// The generator polynomial of degree `degree` (coefficients highest first,
/// leading coefficient 1): the product of `(x - α^i)` for `i` in
/// `0..degree`.
pub(crate) fn generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    for &alpha in TABLES.exp.iter().take(degree) {
        let mut next = vec![0u8; poly.len() + 1];
        for (j, &p) in poly.iter().enumerate() {
            next[j] ^= p;
            next[j + 1] ^= multiply(p, alpha);
        }
        poly = next;
    }
    poly
}

/// The `degree`-codeword Reed–Solomon remainder of `data`
/// (the error-correction codewords).
pub(crate) fn remainder(data: &[u8], degree: usize) -> Vec<u8> {
    let gen = generator(degree);
    let mut rem = vec![0u8; degree];
    for &byte in data {
        let factor = byte ^ rem[0];
        rem.rotate_left(1);
        rem[degree - 1] = 0;
        for (slot, &coef) in rem.iter_mut().zip(gen.iter().skip(1)) {
            *slot ^= multiply(coef, factor);
        }
    }
    rem
}

fn inverse(a: u8) -> u8 {
    debug_assert_ne!(a, 0);
    TABLES.exp[255 - usize::from(TABLES.log[usize::from(a)])]
}

fn syndromes(block: &[u8], ec_count: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(ec_count);
    for i in 0..ec_count {
        let x = TABLES.exp[i];
        let mut value = 0u8;
        for &byte in block {
            value = multiply(value, x) ^ byte;
        }
        out.push(value);
    }
    out
}

/// Corrects up to `ec_count / 2` symbol errors in `block` (data followed by
/// `ec_count` error-correction codewords, in place).
///
/// Returns the number of corrected codewords, or `None` if the block cannot
/// be corrected.
pub(crate) fn correct(block: &mut [u8], ec_count: usize) -> Option<usize> {
    if ec_count == 0 {
        return Some(0);
    }
    if block.len() <= ec_count {
        return None;
    }
    let initial = syndromes(block, ec_count);
    if initial.iter().all(|&s| s == 0) {
        return Some(0);
    }

    // Berlekamp–Massey: error locator polynomial Λ(x) = 1 + λ₁x + ...
    let mut c = vec![1u8];
    let mut b = vec![1u8];
    let mut l = 0usize;
    let mut m = 1usize;
    let mut previous_discrepancy = 1u8;
    for n in 0..ec_count {
        let mut discrepancy = initial[n];
        for i in 1..=l.min(c.len() - 1) {
            discrepancy ^= multiply(c[i], initial[n - i]);
        }
        if discrepancy == 0 {
            m += 1;
            continue;
        }
        let factor = multiply(discrepancy, inverse(previous_discrepancy));
        let old_c = c.clone();
        if c.len() < b.len() + m {
            c.resize(b.len() + m, 0);
        }
        for (i, &bi) in b.iter().enumerate() {
            c[i + m] ^= multiply(factor, bi);
        }
        if 2 * l <= n {
            l = n + 1 - l;
            b = old_c;
            previous_discrepancy = discrepancy;
            m = 1;
        } else {
            m += 1;
        }
    }
    if l == 0 || l > ec_count / 2 {
        return None;
    }
    c.truncate(l + 1);

    // Chien search: byte index k is the coefficient of x^(n-1-k), whose
    // locator is α^(n-1-k); Λ(α^-(n-1-k)) = 0 at an error position.
    let n = block.len();
    let mut positions = Vec::with_capacity(l);
    for k in 0..n {
        let power = n - 1 - k;
        let x = TABLES.exp[(255 - power % 255) % 255];
        let mut value = 0u8;
        for &coef in c.iter().rev() {
            value = multiply(value, x) ^ coef;
        }
        if value == 0 {
            positions.push(k);
        }
    }
    if positions.len() != l {
        return None;
    }

    // Solve Σ e_i · (α^p_i)^j = S_j for the error magnitudes.
    let t = positions.len();
    let mut matrix = vec![vec![0u8; t + 1]; t];
    for j in 0..t {
        for (i, &pos) in positions.iter().enumerate() {
            let power = n - 1 - pos;
            matrix[j][i] = TABLES.exp[(power * j) % 255];
        }
        matrix[j][t] = initial[j];
    }
    for col in 0..t {
        let pivot = (col..t).find(|&row| matrix[row][col] != 0)?;
        matrix.swap(col, pivot);
        let inv = inverse(matrix[col][col]);
        for entry in matrix[col].iter_mut().skip(col) {
            *entry = multiply(*entry, inv);
        }
        for row in 0..t {
            if row == col {
                continue;
            }
            let factor = matrix[row][col];
            if factor != 0 {
                let pivot_row = matrix[col].clone();
                for (entry, &pivot) in matrix[row]
                    .iter_mut()
                    .skip(col)
                    .zip(pivot_row.iter().skip(col))
                {
                    *entry ^= multiply(factor, pivot);
                }
            }
        }
    }
    for (i, &pos) in positions.iter().enumerate() {
        block[pos] ^= matrix[i][t];
    }
    if syndromes(block, ec_count).iter().any(|&s| s != 0) {
        return None;
    }
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_tables_are_consistent() {
        // α^0 = 1, α^8 = 0x1D (x^8 = x^4 + x^3 + x^2 + 1)
        assert_eq!(TABLES.exp[0], 1);
        assert_eq!(TABLES.exp[8], 0x1D);
        assert_eq!(TABLES.log[1], 0);
        for a in 1..=255u8 {
            assert_eq!(TABLES.exp[usize::from(TABLES.log[usize::from(a)])], a);
        }
    }

    #[test]
    fn generator_polynomial_degree_2() {
        // (x - α^0)(x - α^1) = x^2 + (α^0 + α^1) x + α^1
        // α^0 = 1, α^1 = 2 → x^2 + 3x + 2
        assert_eq!(generator(2), vec![1, 3, 2]);
    }

    #[test]
    fn remainder_matches_the_standard_example() {
        // ISO/IEC 18004 Annex example: 16 data codewords of version 1-M
        // "HELLO WORLD" message codewords.
        let data: [u8; 16] = [
            0x20, 0x5B, 0x0B, 0x78, 0xD1, 0x72, 0xDC, 0x4D, 0x43, 0x40, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ];
        let ec = remainder(&data, 10);
        // Known value for this message (ISO 18004 Annex I example).
        assert_eq!(
            ec,
            vec![0xC4, 0x23, 0x27, 0x77, 0xEB, 0xD7, 0xE7, 0xE2, 0x5D, 0x17]
        );
    }

    #[test]
    fn zero_remainder_has_full_length() {
        let rem = remainder(&[0u8; 10], 5);
        assert_eq!(rem, vec![0u8; 5]);
    }

    #[test]
    fn corrects_up_to_half_the_error_codewords() {
        let data = [
            0x20, 0x5B, 0x0B, 0x78, 0xD1, 0x72, 0xDC, 0x4D, 0x43, 0x40, 0xEC, 0x11, 0xEC, 0x11,
            0xEC, 0x11,
        ];
        let ec = remainder(&data, 10);
        let original: Vec<u8> = data.iter().chain(ec.iter()).copied().collect();
        for (positions, expected_corrected) in [
            (vec![0usize], 1usize),
            (vec![0, 5, 10, 15, 20], 5),
            (vec![3, 4, 12, 18, 25], 5),
        ] {
            let mut block = original.clone();
            for &pos in &positions {
                block[pos] ^= 0x5A;
            }
            assert_eq!(correct(&mut block, 10), Some(expected_corrected));
            assert_eq!(block, original);
        }
        // More than five errors cannot be corrected.
        let mut block = original.clone();
        for pos in [0, 2, 4, 6, 8, 10] {
            block[pos] ^= 0x33;
        }
        assert_eq!(correct(&mut block, 10), None);
    }

    #[test]
    fn zero_codewords_and_no_error_blocks_are_accepted() {
        let mut block = vec![0u8; 8];
        assert_eq!(correct(&mut block, 0), Some(0));
        assert_eq!(correct(&mut block, 4), Some(0));
        // Recompute a valid block, then corrupt and restore.
        let data = [1u8, 2, 3, 4, 5, 6];
        let ec = remainder(&data, 4);
        let original: Vec<u8> = data.iter().chain(ec.iter()).copied().collect();
        let mut block = original.clone();
        block[1] ^= 0x80;
        block[8] ^= 0x01;
        assert_eq!(correct(&mut block, 4), Some(2));
        assert_eq!(block, original);
    }

    #[test]
    fn corrects_across_error_codeword_degrees() {
        for degree in [2usize, 4, 7, 10, 18, 30] {
            let data: Vec<u8> = (0..20u8).map(|i| i.wrapping_mul(37) ^ 0xA5).collect();
            let ec = remainder(&data, degree);
            let original: Vec<u8> = data.iter().chain(ec.iter()).copied().collect();
            let mut block = original.clone();
            let max_errors = degree / 2;
            for e in 0..max_errors {
                let pos = (e * 7 + 3) % block.len();
                block[pos] ^= 0x40u8.wrapping_add(e as u8);
            }
            assert_eq!(correct(&mut block, degree), Some(max_errors));
            assert_eq!(block, original);
        }
    }
}
