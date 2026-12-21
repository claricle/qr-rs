/// A bit buffer: bits are appended most significant bit first and later
/// packed into codeword bytes.
#[derive(Debug, Default, Clone)]
pub(crate) struct BitBuffer {
    bits: Vec<bool>,
}

impl BitBuffer {
    pub(crate) fn new() -> Self {
        Self { bits: Vec::new() }
    }

    pub(crate) fn len(&self) -> usize {
        self.bits.len()
    }

    /// Appends the low `width` bits of `value`, most significant bit first.
    pub(crate) fn push(&mut self, value: u32, width: u8) {
        for shift in (0..width).rev() {
            self.bits.push((value >> shift) & 1 == 1);
        }
    }

    pub(crate) fn as_bits(&self) -> &[bool] {
        &self.bits
    }

    pub(crate) fn extend_zeroes(&mut self, count: usize) {
        self.bits.extend(std::iter::repeat_n(false, count));
    }

    /// Packs the bits into bytes, most significant bit first; a trailing
    /// partial byte is zero-padded on the right.
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.bits.len().div_ceil(8));
        for chunk in self.bits.chunks(8) {
            let mut byte = 0u8;
            for (i, &bit) in chunk.iter().enumerate() {
                if bit {
                    byte |= 0x80 >> i;
                }
            }
            out.push(byte);
        }
        out
    }
}
