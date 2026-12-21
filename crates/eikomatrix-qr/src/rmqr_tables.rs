//! ISO/IEC 23941 tables for rMQR: the 32 symbol sizes, their
//! error-correction block layout, alignment-pattern columns and
//! character-count field widths.
//!
//! The two rows where rmqrcode 0.3.2 is wrong are taken from ISO/IEC 23941:
//! R13x27-M data codewords 12 (not 14) and R17x43-M total 61 (not 60).

use crate::tables::EcBlock;

/// One rMQR symbol size and its ISO/IEC 23941 parameters.
pub(crate) struct RmqrSpec {
    /// Version indicator, 0..=31 (the index into [`RMQR_SPECS`]).
    pub indicator: u8,
    pub height: u8,
    pub width: u8,
    pub remainder_bits: u8,
    /// Character-count field widths: numeric, alphanumeric, byte, kanji.
    pub count_bits: [u8; 4],
    pub blocks_m: &'static [EcBlock],
    pub blocks_h: &'static [EcBlock],
}

/// The 32 rMQR sizes in version-indicator order.
pub(crate) static RMQR_SPECS: [RmqrSpec; 32] = [
    // R7x43 (indicator 0)
    RmqrSpec {
        indicator: 0,
        height: 7,
        width: 43,
        remainder_bits: 0,
        count_bits: [4, 3, 3, 2],
        blocks_m: &[EcBlock {
            count: 1,
            total: 13,
            data: 6,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 13,
            data: 3,
        }],
    },
    // R7x59 (indicator 1)
    RmqrSpec {
        indicator: 1,
        height: 7,
        width: 59,
        remainder_bits: 3,
        count_bits: [5, 5, 4, 3],
        blocks_m: &[EcBlock {
            count: 1,
            total: 21,
            data: 12,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 21,
            data: 7,
        }],
    },
    // R7x77 (indicator 2)
    RmqrSpec {
        indicator: 2,
        height: 7,
        width: 77,
        remainder_bits: 5,
        count_bits: [6, 5, 5, 4],
        blocks_m: &[EcBlock {
            count: 1,
            total: 32,
            data: 20,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 32,
            data: 10,
        }],
    },
    // R7x99 (indicator 3)
    RmqrSpec {
        indicator: 3,
        height: 7,
        width: 99,
        remainder_bits: 6,
        count_bits: [7, 6, 5, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 44,
            data: 28,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 44,
            data: 14,
        }],
    },
    // R7x139 (indicator 4)
    RmqrSpec {
        indicator: 4,
        height: 7,
        width: 139,
        remainder_bits: 1,
        count_bits: [7, 6, 6, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 68,
            data: 44,
        }],
        blocks_h: &[EcBlock {
            count: 2,
            total: 34,
            data: 12,
        }],
    },
    // R9x43 (indicator 5)
    RmqrSpec {
        indicator: 5,
        height: 9,
        width: 43,
        remainder_bits: 2,
        count_bits: [5, 5, 4, 3],
        blocks_m: &[EcBlock {
            count: 1,
            total: 21,
            data: 12,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 21,
            data: 7,
        }],
    },
    // R9x59 (indicator 6)
    RmqrSpec {
        indicator: 6,
        height: 9,
        width: 59,
        remainder_bits: 3,
        count_bits: [6, 5, 5, 4],
        blocks_m: &[EcBlock {
            count: 1,
            total: 33,
            data: 21,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 33,
            data: 11,
        }],
    },
    // R9x77 (indicator 7)
    RmqrSpec {
        indicator: 7,
        height: 9,
        width: 77,
        remainder_bits: 1,
        count_bits: [7, 6, 5, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 49,
            data: 31,
        }],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 24,
                data: 8,
            },
            EcBlock {
                count: 1,
                total: 25,
                data: 9,
            },
        ],
    },
    // R9x99 (indicator 8)
    RmqrSpec {
        indicator: 8,
        height: 9,
        width: 99,
        remainder_bits: 4,
        count_bits: [7, 6, 6, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 66,
            data: 42,
        }],
        blocks_h: &[EcBlock {
            count: 2,
            total: 33,
            data: 11,
        }],
    },
    // R9x139 (indicator 9)
    RmqrSpec {
        indicator: 9,
        height: 9,
        width: 139,
        remainder_bits: 5,
        count_bits: [8, 7, 6, 6],
        blocks_m: &[
            EcBlock {
                count: 1,
                total: 49,
                data: 31,
            },
            EcBlock {
                count: 1,
                total: 50,
                data: 32,
            },
        ],
        blocks_h: &[EcBlock {
            count: 3,
            total: 33,
            data: 11,
        }],
    },
    // R11x27 (indicator 10)
    RmqrSpec {
        indicator: 10,
        height: 11,
        width: 27,
        remainder_bits: 2,
        count_bits: [4, 4, 3, 2],
        blocks_m: &[EcBlock {
            count: 1,
            total: 15,
            data: 7,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 15,
            data: 5,
        }],
    },
    // R11x43 (indicator 11)
    RmqrSpec {
        indicator: 11,
        height: 11,
        width: 43,
        remainder_bits: 1,
        count_bits: [6, 5, 5, 4],
        blocks_m: &[EcBlock {
            count: 1,
            total: 31,
            data: 19,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 31,
            data: 11,
        }],
    },
    // R11x59 (indicator 12)
    RmqrSpec {
        indicator: 12,
        height: 11,
        width: 59,
        remainder_bits: 0,
        count_bits: [7, 6, 5, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 47,
            data: 31,
        }],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 23,
                data: 7,
            },
            EcBlock {
                count: 1,
                total: 24,
                data: 8,
            },
        ],
    },
    // R11x77 (indicator 13)
    RmqrSpec {
        indicator: 13,
        height: 11,
        width: 77,
        remainder_bits: 2,
        count_bits: [7, 6, 6, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 67,
            data: 43,
        }],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 33,
                data: 11,
            },
            EcBlock {
                count: 1,
                total: 34,
                data: 12,
            },
        ],
    },
    // R11x99 (indicator 14)
    RmqrSpec {
        indicator: 14,
        height: 11,
        width: 99,
        remainder_bits: 7,
        count_bits: [8, 7, 6, 6],
        blocks_m: &[
            EcBlock {
                count: 1,
                total: 44,
                data: 28,
            },
            EcBlock {
                count: 1,
                total: 45,
                data: 29,
            },
        ],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 44,
                data: 14,
            },
            EcBlock {
                count: 1,
                total: 45,
                data: 15,
            },
        ],
    },
    // R11x139 (indicator 15)
    RmqrSpec {
        indicator: 15,
        height: 11,
        width: 139,
        remainder_bits: 6,
        count_bits: [8, 7, 7, 6],
        blocks_m: &[EcBlock {
            count: 2,
            total: 66,
            data: 42,
        }],
        blocks_h: &[EcBlock {
            count: 3,
            total: 44,
            data: 14,
        }],
    },
    // R13x27 (indicator 16)
    RmqrSpec {
        indicator: 16,
        height: 13,
        width: 27,
        remainder_bits: 4,
        count_bits: [5, 5, 4, 3],
        blocks_m: &[EcBlock {
            count: 1,
            total: 21,
            data: 12,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 21,
            data: 7,
        }],
    },
    // R13x43 (indicator 17)
    RmqrSpec {
        indicator: 17,
        height: 13,
        width: 43,
        remainder_bits: 1,
        count_bits: [6, 6, 5, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 41,
            data: 27,
        }],
        blocks_h: &[EcBlock {
            count: 1,
            total: 41,
            data: 13,
        }],
    },
    // R13x59 (indicator 18)
    RmqrSpec {
        indicator: 18,
        height: 13,
        width: 59,
        remainder_bits: 6,
        count_bits: [7, 6, 6, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 60,
            data: 38,
        }],
        blocks_h: &[EcBlock {
            count: 2,
            total: 30,
            data: 10,
        }],
    },
    // R13x77 (indicator 19)
    RmqrSpec {
        indicator: 19,
        height: 13,
        width: 77,
        remainder_bits: 4,
        count_bits: [7, 7, 6, 6],
        blocks_m: &[
            EcBlock {
                count: 1,
                total: 42,
                data: 26,
            },
            EcBlock {
                count: 1,
                total: 43,
                data: 27,
            },
        ],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 42,
                data: 14,
            },
            EcBlock {
                count: 1,
                total: 43,
                data: 15,
            },
        ],
    },
    // R13x99 (indicator 20)
    RmqrSpec {
        indicator: 20,
        height: 13,
        width: 99,
        remainder_bits: 3,
        count_bits: [8, 7, 7, 6],
        blocks_m: &[
            EcBlock {
                count: 1,
                total: 56,
                data: 36,
            },
            EcBlock {
                count: 1,
                total: 57,
                data: 37,
            },
        ],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 37,
                data: 11,
            },
            EcBlock {
                count: 2,
                total: 38,
                data: 12,
            },
        ],
    },
    // R13x139 (indicator 21)
    RmqrSpec {
        indicator: 21,
        height: 13,
        width: 139,
        remainder_bits: 0,
        count_bits: [8, 8, 7, 7],
        blocks_m: &[
            EcBlock {
                count: 2,
                total: 55,
                data: 35,
            },
            EcBlock {
                count: 1,
                total: 56,
                data: 36,
            },
        ],
        blocks_h: &[
            EcBlock {
                count: 2,
                total: 41,
                data: 13,
            },
            EcBlock {
                count: 2,
                total: 42,
                data: 14,
            },
        ],
    },
    // R15x43 (indicator 22)
    RmqrSpec {
        indicator: 22,
        height: 15,
        width: 43,
        remainder_bits: 1,
        count_bits: [7, 6, 6, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 51,
            data: 33,
        }],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 25,
                data: 7,
            },
            EcBlock {
                count: 1,
                total: 26,
                data: 8,
            },
        ],
    },
    // R15x59 (indicator 23)
    RmqrSpec {
        indicator: 23,
        height: 15,
        width: 59,
        remainder_bits: 4,
        count_bits: [7, 7, 6, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 74,
            data: 48,
        }],
        blocks_h: &[EcBlock {
            count: 2,
            total: 37,
            data: 13,
        }],
    },
    // R15x77 (indicator 24)
    RmqrSpec {
        indicator: 24,
        height: 15,
        width: 77,
        remainder_bits: 6,
        count_bits: [8, 7, 7, 6],
        blocks_m: &[
            EcBlock {
                count: 1,
                total: 51,
                data: 33,
            },
            EcBlock {
                count: 1,
                total: 52,
                data: 34,
            },
        ],
        blocks_h: &[
            EcBlock {
                count: 2,
                total: 34,
                data: 10,
            },
            EcBlock {
                count: 1,
                total: 35,
                data: 11,
            },
        ],
    },
    // R15x99 (indicator 25)
    RmqrSpec {
        indicator: 25,
        height: 15,
        width: 99,
        remainder_bits: 7,
        count_bits: [8, 7, 7, 6],
        blocks_m: &[EcBlock {
            count: 2,
            total: 68,
            data: 44,
        }],
        blocks_h: &[EcBlock {
            count: 4,
            total: 34,
            data: 12,
        }],
    },
    // R15x139 (indicator 26)
    RmqrSpec {
        indicator: 26,
        height: 15,
        width: 139,
        remainder_bits: 2,
        count_bits: [9, 8, 7, 7],
        blocks_m: &[
            EcBlock {
                count: 2,
                total: 66,
                data: 42,
            },
            EcBlock {
                count: 1,
                total: 67,
                data: 43,
            },
        ],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 39,
                data: 13,
            },
            EcBlock {
                count: 4,
                total: 40,
                data: 14,
            },
        ],
    },
    // R17x43 (indicator 27)
    RmqrSpec {
        indicator: 27,
        height: 17,
        width: 43,
        remainder_bits: 1,
        count_bits: [7, 6, 6, 5],
        blocks_m: &[EcBlock {
            count: 1,
            total: 61,
            data: 39,
        }],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 30,
                data: 10,
            },
            EcBlock {
                count: 1,
                total: 31,
                data: 11,
            },
        ],
    },
    // R17x59 (indicator 28)
    RmqrSpec {
        indicator: 28,
        height: 17,
        width: 59,
        remainder_bits: 2,
        count_bits: [8, 7, 6, 6],
        blocks_m: &[EcBlock {
            count: 2,
            total: 44,
            data: 28,
        }],
        blocks_h: &[EcBlock {
            count: 2,
            total: 44,
            data: 14,
        }],
    },
    // R17x77 (indicator 29)
    RmqrSpec {
        indicator: 29,
        height: 17,
        width: 77,
        remainder_bits: 0,
        count_bits: [8, 7, 7, 6],
        blocks_m: &[EcBlock {
            count: 2,
            total: 61,
            data: 39,
        }],
        blocks_h: &[
            EcBlock {
                count: 1,
                total: 40,
                data: 12,
            },
            EcBlock {
                count: 2,
                total: 41,
                data: 13,
            },
        ],
    },
    // R17x99 (indicator 30)
    RmqrSpec {
        indicator: 30,
        height: 17,
        width: 99,
        remainder_bits: 3,
        count_bits: [8, 8, 7, 6],
        blocks_m: &[
            EcBlock {
                count: 2,
                total: 53,
                data: 33,
            },
            EcBlock {
                count: 1,
                total: 54,
                data: 34,
            },
        ],
        blocks_h: &[EcBlock {
            count: 4,
            total: 40,
            data: 14,
        }],
    },
    // R17x139 (indicator 31)
    RmqrSpec {
        indicator: 31,
        height: 17,
        width: 139,
        remainder_bits: 4,
        count_bits: [9, 8, 8, 7],
        blocks_m: &[EcBlock {
            count: 4,
            total: 58,
            data: 38,
        }],
        blocks_h: &[
            EcBlock {
                count: 2,
                total: 38,
                data: 12,
            },
            EcBlock {
                count: 4,
                total: 39,
                data: 13,
            },
        ],
    },
];

/// Alignment-pattern centre columns for a symbol width.
pub(crate) fn alignment_columns(width: u8) -> &'static [u8] {
    match width {
        43 => &[21],
        59 => &[19, 39],
        77 => &[25, 51],
        99 => &[23, 49, 75],
        139 => &[27, 55, 83, 111],
        _ => &[],
    }
}
