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
    for i in 0..degree {
        let alpha = TABLES.exp[i];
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
}
