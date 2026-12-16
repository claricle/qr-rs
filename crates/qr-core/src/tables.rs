//! Static ISO/IEC 18004 tables: error-correction block structure,
//! alignment pattern positions, character count indicator lengths.
//!
//! The numbers are the tables of the standard (Table 9, Annex E, Table 3).

/// One group of error-correction blocks: `count` blocks, each holding
/// `data` data codewords and `total - data` error-correction codewords.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EcBlock {
    pub count: u8,
    pub total: u8,
    pub data: u8,
}

impl EcBlock {
    /// Error-correction codewords per block in this group.
    #[must_use]
    pub const fn ec(&self) -> u8 {
        self.total - self.data
    }
}

/// Error-correction block groups, indexed `[version - 1][level]` with
/// levels ordered `[L, M, Q, H]`.
pub static EC_BLOCKS: [[&[EcBlock]; 4]; 40] = [
    // Version 1
    [
        &[EcBlock {
            count: 1,
            total: 26,
            data: 19,
        }],
        &[EcBlock {
            count: 1,
            total: 26,
            data: 16,
        }],
        &[EcBlock {
            count: 1,
            total: 26,
            data: 13,
        }],
        &[EcBlock {
            count: 1,
            total: 26,
            data: 9,
        }],
    ],
    // Version 2
    [
        &[EcBlock {
            count: 1,
            total: 44,
            data: 34,
        }],
        &[EcBlock {
            count: 1,
            total: 44,
            data: 28,
        }],
        &[EcBlock {
            count: 1,
            total: 44,
            data: 22,
        }],
        &[EcBlock {
            count: 1,
            total: 44,
            data: 16,
        }],
    ],
    // Version 3
    [
        &[EcBlock {
            count: 1,
            total: 70,
            data: 55,
        }],
        &[EcBlock {
            count: 1,
            total: 70,
            data: 44,
        }],
        &[EcBlock {
            count: 2,
            total: 35,
            data: 17,
        }],
        &[EcBlock {
            count: 2,
            total: 35,
            data: 13,
        }],
    ],
    // Version 4
    [
        &[EcBlock {
            count: 1,
            total: 100,
            data: 80,
        }],
        &[EcBlock {
            count: 2,
            total: 50,
            data: 32,
        }],
        &[EcBlock {
            count: 2,
            total: 50,
            data: 24,
        }],
        &[EcBlock {
            count: 4,
            total: 25,
            data: 9,
        }],
    ],
    // Version 5
    [
        &[EcBlock {
            count: 1,
            total: 134,
            data: 108,
        }],
        &[EcBlock {
            count: 2,
            total: 67,
            data: 43,
        }],
        &[
            EcBlock {
                count: 2,
                total: 33,
                data: 15,
            },
            EcBlock {
                count: 2,
                total: 34,
                data: 16,
            },
        ],
        &[
            EcBlock {
                count: 2,
                total: 33,
                data: 11,
            },
            EcBlock {
                count: 2,
                total: 34,
                data: 12,
            },
        ],
    ],
    // Version 6
    [
        &[EcBlock {
            count: 2,
            total: 86,
            data: 68,
        }],
        &[EcBlock {
            count: 4,
            total: 43,
            data: 27,
        }],
        &[EcBlock {
            count: 4,
            total: 43,
            data: 19,
        }],
        &[EcBlock {
            count: 4,
            total: 43,
            data: 15,
        }],
    ],
    // Version 7
    [
        &[EcBlock {
            count: 2,
            total: 98,
            data: 78,
        }],
        &[EcBlock {
            count: 4,
            total: 49,
            data: 31,
        }],
        &[
            EcBlock {
                count: 2,
                total: 32,
                data: 14,
            },
            EcBlock {
                count: 4,
                total: 33,
                data: 15,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 39,
                data: 13,
            },
            EcBlock {
                count: 1,
                total: 40,
                data: 14,
            },
        ],
    ],
    // Version 8
    [
        &[EcBlock {
            count: 2,
            total: 121,
            data: 97,
        }],
        &[
            EcBlock {
                count: 2,
                total: 60,
                data: 38,
            },
            EcBlock {
                count: 2,
                total: 61,
                data: 39,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 40,
                data: 18,
            },
            EcBlock {
                count: 2,
                total: 41,
                data: 19,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 40,
                data: 14,
            },
            EcBlock {
                count: 2,
                total: 41,
                data: 15,
            },
        ],
    ],
    // Version 9
    [
        &[EcBlock {
            count: 2,
            total: 146,
            data: 116,
        }],
        &[
            EcBlock {
                count: 3,
                total: 58,
                data: 36,
            },
            EcBlock {
                count: 2,
                total: 59,
                data: 37,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 36,
                data: 16,
            },
            EcBlock {
                count: 4,
                total: 37,
                data: 17,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 36,
                data: 12,
            },
            EcBlock {
                count: 4,
                total: 37,
                data: 13,
            },
        ],
    ],
    // Version 10
    [
        &[
            EcBlock {
                count: 2,
                total: 86,
                data: 68,
            },
            EcBlock {
                count: 2,
                total: 87,
                data: 69,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 69,
                data: 43,
            },
            EcBlock {
                count: 1,
                total: 70,
                data: 44,
            },
        ],
        &[
            EcBlock {
                count: 6,
                total: 43,
                data: 19,
            },
            EcBlock {
                count: 2,
                total: 44,
                data: 20,
            },
        ],
        &[
            EcBlock {
                count: 6,
                total: 43,
                data: 15,
            },
            EcBlock {
                count: 2,
                total: 44,
                data: 16,
            },
        ],
    ],
    // Version 11
    [
        &[EcBlock {
            count: 4,
            total: 101,
            data: 81,
        }],
        &[
            EcBlock {
                count: 1,
                total: 80,
                data: 50,
            },
            EcBlock {
                count: 4,
                total: 81,
                data: 51,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 50,
                data: 22,
            },
            EcBlock {
                count: 4,
                total: 51,
                data: 23,
            },
        ],
        &[
            EcBlock {
                count: 3,
                total: 36,
                data: 12,
            },
            EcBlock {
                count: 8,
                total: 37,
                data: 13,
            },
        ],
    ],
    // Version 12
    [
        &[
            EcBlock {
                count: 2,
                total: 116,
                data: 92,
            },
            EcBlock {
                count: 2,
                total: 117,
                data: 93,
            },
        ],
        &[
            EcBlock {
                count: 6,
                total: 58,
                data: 36,
            },
            EcBlock {
                count: 2,
                total: 59,
                data: 37,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 46,
                data: 20,
            },
            EcBlock {
                count: 6,
                total: 47,
                data: 21,
            },
        ],
        &[
            EcBlock {
                count: 7,
                total: 42,
                data: 14,
            },
            EcBlock {
                count: 4,
                total: 43,
                data: 15,
            },
        ],
    ],
    // Version 13
    [
        &[EcBlock {
            count: 4,
            total: 133,
            data: 107,
        }],
        &[
            EcBlock {
                count: 8,
                total: 59,
                data: 37,
            },
            EcBlock {
                count: 1,
                total: 60,
                data: 38,
            },
        ],
        &[
            EcBlock {
                count: 8,
                total: 44,
                data: 20,
            },
            EcBlock {
                count: 4,
                total: 45,
                data: 21,
            },
        ],
        &[
            EcBlock {
                count: 12,
                total: 33,
                data: 11,
            },
            EcBlock {
                count: 4,
                total: 34,
                data: 12,
            },
        ],
    ],
    // Version 14
    [
        &[
            EcBlock {
                count: 3,
                total: 145,
                data: 115,
            },
            EcBlock {
                count: 1,
                total: 146,
                data: 116,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 64,
                data: 40,
            },
            EcBlock {
                count: 5,
                total: 65,
                data: 41,
            },
        ],
        &[
            EcBlock {
                count: 11,
                total: 36,
                data: 16,
            },
            EcBlock {
                count: 5,
                total: 37,
                data: 17,
            },
        ],
        &[
            EcBlock {
                count: 11,
                total: 36,
                data: 12,
            },
            EcBlock {
                count: 5,
                total: 37,
                data: 13,
            },
        ],
    ],
    // Version 15
    [
        &[
            EcBlock {
                count: 5,
                total: 109,
                data: 87,
            },
            EcBlock {
                count: 1,
                total: 110,
                data: 88,
            },
        ],
        &[
            EcBlock {
                count: 5,
                total: 65,
                data: 41,
            },
            EcBlock {
                count: 5,
                total: 66,
                data: 42,
            },
        ],
        &[
            EcBlock {
                count: 5,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 7,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 11,
                total: 36,
                data: 12,
            },
            EcBlock {
                count: 7,
                total: 37,
                data: 13,
            },
        ],
    ],
    // Version 16
    [
        &[
            EcBlock {
                count: 5,
                total: 122,
                data: 98,
            },
            EcBlock {
                count: 1,
                total: 123,
                data: 99,
            },
        ],
        &[
            EcBlock {
                count: 7,
                total: 73,
                data: 45,
            },
            EcBlock {
                count: 3,
                total: 74,
                data: 46,
            },
        ],
        &[
            EcBlock {
                count: 15,
                total: 43,
                data: 19,
            },
            EcBlock {
                count: 2,
                total: 44,
                data: 20,
            },
        ],
        &[
            EcBlock {
                count: 3,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 13,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 17
    [
        &[
            EcBlock {
                count: 1,
                total: 135,
                data: 107,
            },
            EcBlock {
                count: 5,
                total: 136,
                data: 108,
            },
        ],
        &[
            EcBlock {
                count: 10,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 1,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 1,
                total: 50,
                data: 22,
            },
            EcBlock {
                count: 15,
                total: 51,
                data: 23,
            },
        ],
        &[
            EcBlock {
                count: 2,
                total: 42,
                data: 14,
            },
            EcBlock {
                count: 17,
                total: 43,
                data: 15,
            },
        ],
    ],
    // Version 18
    [
        &[
            EcBlock {
                count: 5,
                total: 150,
                data: 120,
            },
            EcBlock {
                count: 1,
                total: 151,
                data: 121,
            },
        ],
        &[
            EcBlock {
                count: 9,
                total: 69,
                data: 43,
            },
            EcBlock {
                count: 4,
                total: 70,
                data: 44,
            },
        ],
        &[
            EcBlock {
                count: 17,
                total: 50,
                data: 22,
            },
            EcBlock {
                count: 1,
                total: 51,
                data: 23,
            },
        ],
        &[
            EcBlock {
                count: 2,
                total: 42,
                data: 14,
            },
            EcBlock {
                count: 19,
                total: 43,
                data: 15,
            },
        ],
    ],
    // Version 19
    [
        &[
            EcBlock {
                count: 3,
                total: 141,
                data: 113,
            },
            EcBlock {
                count: 4,
                total: 142,
                data: 114,
            },
        ],
        &[
            EcBlock {
                count: 3,
                total: 70,
                data: 44,
            },
            EcBlock {
                count: 11,
                total: 71,
                data: 45,
            },
        ],
        &[
            EcBlock {
                count: 17,
                total: 47,
                data: 21,
            },
            EcBlock {
                count: 4,
                total: 48,
                data: 22,
            },
        ],
        &[
            EcBlock {
                count: 9,
                total: 39,
                data: 13,
            },
            EcBlock {
                count: 16,
                total: 40,
                data: 14,
            },
        ],
    ],
    // Version 20
    [
        &[
            EcBlock {
                count: 3,
                total: 135,
                data: 107,
            },
            EcBlock {
                count: 5,
                total: 136,
                data: 108,
            },
        ],
        &[
            EcBlock {
                count: 3,
                total: 67,
                data: 41,
            },
            EcBlock {
                count: 13,
                total: 68,
                data: 42,
            },
        ],
        &[
            EcBlock {
                count: 15,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 5,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 15,
                total: 43,
                data: 15,
            },
            EcBlock {
                count: 10,
                total: 44,
                data: 16,
            },
        ],
    ],
    // Version 21
    [
        &[
            EcBlock {
                count: 4,
                total: 144,
                data: 116,
            },
            EcBlock {
                count: 4,
                total: 145,
                data: 117,
            },
        ],
        &[EcBlock {
            count: 17,
            total: 68,
            data: 42,
        }],
        &[
            EcBlock {
                count: 17,
                total: 50,
                data: 22,
            },
            EcBlock {
                count: 6,
                total: 51,
                data: 23,
            },
        ],
        &[
            EcBlock {
                count: 19,
                total: 46,
                data: 16,
            },
            EcBlock {
                count: 6,
                total: 47,
                data: 17,
            },
        ],
    ],
    // Version 22
    [
        &[
            EcBlock {
                count: 2,
                total: 139,
                data: 111,
            },
            EcBlock {
                count: 7,
                total: 140,
                data: 112,
            },
        ],
        &[EcBlock {
            count: 17,
            total: 74,
            data: 46,
        }],
        &[
            EcBlock {
                count: 7,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 16,
                total: 55,
                data: 25,
            },
        ],
        &[EcBlock {
            count: 34,
            total: 37,
            data: 13,
        }],
    ],
    // Version 23
    [
        &[
            EcBlock {
                count: 4,
                total: 151,
                data: 121,
            },
            EcBlock {
                count: 5,
                total: 152,
                data: 122,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 75,
                data: 47,
            },
            EcBlock {
                count: 14,
                total: 76,
                data: 48,
            },
        ],
        &[
            EcBlock {
                count: 11,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 14,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 16,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 14,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 24
    [
        &[
            EcBlock {
                count: 6,
                total: 147,
                data: 117,
            },
            EcBlock {
                count: 4,
                total: 148,
                data: 118,
            },
        ],
        &[
            EcBlock {
                count: 6,
                total: 73,
                data: 45,
            },
            EcBlock {
                count: 14,
                total: 74,
                data: 46,
            },
        ],
        &[
            EcBlock {
                count: 11,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 16,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 30,
                total: 46,
                data: 16,
            },
            EcBlock {
                count: 2,
                total: 47,
                data: 17,
            },
        ],
    ],
    // Version 25
    [
        &[
            EcBlock {
                count: 8,
                total: 132,
                data: 106,
            },
            EcBlock {
                count: 4,
                total: 133,
                data: 107,
            },
        ],
        &[
            EcBlock {
                count: 8,
                total: 75,
                data: 47,
            },
            EcBlock {
                count: 13,
                total: 76,
                data: 48,
            },
        ],
        &[
            EcBlock {
                count: 7,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 22,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 22,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 13,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 26
    [
        &[
            EcBlock {
                count: 10,
                total: 142,
                data: 114,
            },
            EcBlock {
                count: 2,
                total: 143,
                data: 115,
            },
        ],
        &[
            EcBlock {
                count: 19,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 4,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 28,
                total: 50,
                data: 22,
            },
            EcBlock {
                count: 6,
                total: 51,
                data: 23,
            },
        ],
        &[
            EcBlock {
                count: 33,
                total: 46,
                data: 16,
            },
            EcBlock {
                count: 4,
                total: 47,
                data: 17,
            },
        ],
    ],
    // Version 27
    [
        &[
            EcBlock {
                count: 8,
                total: 152,
                data: 122,
            },
            EcBlock {
                count: 4,
                total: 153,
                data: 123,
            },
        ],
        &[
            EcBlock {
                count: 22,
                total: 73,
                data: 45,
            },
            EcBlock {
                count: 3,
                total: 74,
                data: 46,
            },
        ],
        &[
            EcBlock {
                count: 8,
                total: 53,
                data: 23,
            },
            EcBlock {
                count: 26,
                total: 54,
                data: 24,
            },
        ],
        &[
            EcBlock {
                count: 12,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 28,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 28
    [
        &[
            EcBlock {
                count: 3,
                total: 147,
                data: 117,
            },
            EcBlock {
                count: 10,
                total: 148,
                data: 118,
            },
        ],
        &[
            EcBlock {
                count: 3,
                total: 73,
                data: 45,
            },
            EcBlock {
                count: 23,
                total: 74,
                data: 46,
            },
        ],
        &[
            EcBlock {
                count: 4,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 31,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 11,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 31,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 29
    [
        &[
            EcBlock {
                count: 7,
                total: 146,
                data: 116,
            },
            EcBlock {
                count: 7,
                total: 147,
                data: 117,
            },
        ],
        &[
            EcBlock {
                count: 21,
                total: 73,
                data: 45,
            },
            EcBlock {
                count: 7,
                total: 74,
                data: 46,
            },
        ],
        &[
            EcBlock {
                count: 1,
                total: 53,
                data: 23,
            },
            EcBlock {
                count: 37,
                total: 54,
                data: 24,
            },
        ],
        &[
            EcBlock {
                count: 19,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 26,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 30
    [
        &[
            EcBlock {
                count: 5,
                total: 145,
                data: 115,
            },
            EcBlock {
                count: 10,
                total: 146,
                data: 116,
            },
        ],
        &[
            EcBlock {
                count: 19,
                total: 75,
                data: 47,
            },
            EcBlock {
                count: 10,
                total: 76,
                data: 48,
            },
        ],
        &[
            EcBlock {
                count: 15,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 25,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 23,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 25,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 31
    [
        &[
            EcBlock {
                count: 13,
                total: 145,
                data: 115,
            },
            EcBlock {
                count: 3,
                total: 146,
                data: 116,
            },
        ],
        &[
            EcBlock {
                count: 2,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 29,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 42,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 1,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 23,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 28,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 32
    [
        &[EcBlock {
            count: 17,
            total: 145,
            data: 115,
        }],
        &[
            EcBlock {
                count: 10,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 23,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 10,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 35,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 19,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 35,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 33
    [
        &[
            EcBlock {
                count: 17,
                total: 145,
                data: 115,
            },
            EcBlock {
                count: 1,
                total: 146,
                data: 116,
            },
        ],
        &[
            EcBlock {
                count: 14,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 21,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 29,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 19,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 11,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 46,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 34
    [
        &[
            EcBlock {
                count: 13,
                total: 145,
                data: 115,
            },
            EcBlock {
                count: 6,
                total: 146,
                data: 116,
            },
        ],
        &[
            EcBlock {
                count: 14,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 23,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 44,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 7,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 59,
                total: 46,
                data: 16,
            },
            EcBlock {
                count: 1,
                total: 47,
                data: 17,
            },
        ],
    ],
    // Version 35
    [
        &[
            EcBlock {
                count: 12,
                total: 151,
                data: 121,
            },
            EcBlock {
                count: 7,
                total: 152,
                data: 122,
            },
        ],
        &[
            EcBlock {
                count: 12,
                total: 75,
                data: 47,
            },
            EcBlock {
                count: 26,
                total: 76,
                data: 48,
            },
        ],
        &[
            EcBlock {
                count: 39,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 14,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 22,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 41,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 36
    [
        &[
            EcBlock {
                count: 6,
                total: 151,
                data: 121,
            },
            EcBlock {
                count: 14,
                total: 152,
                data: 122,
            },
        ],
        &[
            EcBlock {
                count: 6,
                total: 75,
                data: 47,
            },
            EcBlock {
                count: 34,
                total: 76,
                data: 48,
            },
        ],
        &[
            EcBlock {
                count: 46,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 10,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 2,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 64,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 37
    [
        &[
            EcBlock {
                count: 17,
                total: 152,
                data: 122,
            },
            EcBlock {
                count: 4,
                total: 153,
                data: 123,
            },
        ],
        &[
            EcBlock {
                count: 29,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 14,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 49,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 10,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 24,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 46,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 38
    [
        &[
            EcBlock {
                count: 4,
                total: 152,
                data: 122,
            },
            EcBlock {
                count: 18,
                total: 153,
                data: 123,
            },
        ],
        &[
            EcBlock {
                count: 13,
                total: 74,
                data: 46,
            },
            EcBlock {
                count: 32,
                total: 75,
                data: 47,
            },
        ],
        &[
            EcBlock {
                count: 48,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 14,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 42,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 32,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 39
    [
        &[
            EcBlock {
                count: 20,
                total: 147,
                data: 117,
            },
            EcBlock {
                count: 4,
                total: 148,
                data: 118,
            },
        ],
        &[
            EcBlock {
                count: 40,
                total: 75,
                data: 47,
            },
            EcBlock {
                count: 7,
                total: 76,
                data: 48,
            },
        ],
        &[
            EcBlock {
                count: 43,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 22,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 10,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 67,
                total: 46,
                data: 16,
            },
        ],
    ],
    // Version 40
    [
        &[
            EcBlock {
                count: 19,
                total: 148,
                data: 118,
            },
            EcBlock {
                count: 6,
                total: 149,
                data: 119,
            },
        ],
        &[
            EcBlock {
                count: 18,
                total: 75,
                data: 47,
            },
            EcBlock {
                count: 31,
                total: 76,
                data: 48,
            },
        ],
        &[
            EcBlock {
                count: 34,
                total: 54,
                data: 24,
            },
            EcBlock {
                count: 34,
                total: 55,
                data: 25,
            },
        ],
        &[
            EcBlock {
                count: 20,
                total: 45,
                data: 15,
            },
            EcBlock {
                count: 61,
                total: 46,
                data: 16,
            },
        ],
    ],
];

/// Alignment pattern centre coordinates, indexed by version (v1 has none).
pub static ALIGNMENT_POSITIONS: [&[u8]; 41] = [
    &[],
    &[],
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
    &[6, 30, 54],
    &[6, 32, 58],
    &[6, 34, 62],
    &[6, 26, 46, 66],
    &[6, 26, 48, 70],
    &[6, 26, 50, 74],
    &[6, 30, 54, 78],
    &[6, 30, 56, 82],
    &[6, 30, 58, 86],
    &[6, 34, 62, 90],
    &[6, 28, 50, 72, 94],
    &[6, 26, 50, 74, 98],
    &[6, 30, 54, 78, 102],
    &[6, 28, 54, 80, 106],
    &[6, 32, 58, 84, 110],
    &[6, 30, 58, 86, 114],
    &[6, 34, 62, 90, 118],
    &[6, 26, 50, 74, 98, 122],
    &[6, 30, 54, 78, 102, 126],
    &[6, 26, 52, 78, 104, 130],
    &[6, 30, 56, 82, 108, 134],
    &[6, 34, 60, 86, 112, 138],
    &[6, 30, 58, 86, 114, 142],
    &[6, 34, 62, 90, 118, 146],
    &[6, 30, 54, 78, 102, 126, 150],
    &[6, 24, 50, 76, 102, 128, 154],
    &[6, 28, 54, 80, 106, 132, 158],
    &[6, 32, 58, 84, 110, 136, 162],
    &[6, 26, 54, 82, 110, 138, 166],
    &[6, 30, 58, 86, 114, 142, 170],
];
