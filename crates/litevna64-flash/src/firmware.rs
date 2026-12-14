/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! Plausibility checks for a firmware `.bin` before it is flashed. They only
//! warn: the Python tool flashes any file, and so does this one.

//-~ Imports ~-

//Standard imports
use std::fmt;
use std::ops::Range;

//Internal imports
use crate::protocol::FLASH_BASE;

//-~ Imports End ~-

//-~ Implementation of image checks ~-

/// Plausible initial stack pointers: SRAM of Cortex-M parts starts at 0x2000_0000.
const SRAM: Range<u32> = 0x2000_0000..0x2010_0000;

/// Something about an image that suggests it is not a raw firmware binary
/// linked for [`FLASH_BASE`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageWarning {
    /// Shorter than the first two vector table entries.
    TooShort,
    /// The first word, the initial stack pointer, does not point into SRAM.
    StackPointer(u32),
    /// The second word, the reset handler, does not point into the image.
    ResetVector(u32),
}

impl fmt::Display for ImageWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort => write!(f, "file is too short to hold a vector table"),
            Self::StackPointer(sp) => {
                write!(f, "initial stack pointer 0x{sp:08x} is not in RAM")
            }
            Self::ResetVector(pc) => write!(
                f,
                "reset vector 0x{pc:08x} is not inside the image at 0x{FLASH_BASE:08x}"
            ),
        }
    }
}

/// Checks the vector table at the start of `image`; returns what looks wrong.
pub fn check(image: &[u8]) -> Vec<ImageWarning> {
    let Some((head, _)) = image.split_first_chunk::<8>() else {
        return vec![ImageWarning::TooShort];
    };
    let [s0, s1, s2, s3, r0, r1, r2, r3] = *head;
    let stack_pointer = u32::from_le_bytes([s0, s1, s2, s3]);
    // Bit 0 marks Thumb code; the handler address is the word without it.
    let reset_vector = u32::from_le_bytes([r0, r1, r2, r3]);
    let image_end = u32::try_from(image.len())
        .ok()
        .and_then(|len| FLASH_BASE.checked_add(len))
        .unwrap_or(u32::MAX);

    let mut warnings = Vec::new();
    if !SRAM.contains(&stack_pointer) {
        warnings.push(ImageWarning::StackPointer(stack_pointer));
    }
    if !(FLASH_BASE..image_end).contains(&(reset_vector & !1)) {
        warnings.push(ImageWarning::ResetVector(reset_vector));
    }
    warnings
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn image(sp: u32, pc: u32, len: usize) -> Vec<u8> {
        let mut image = vec![0; len];
        image[..4].copy_from_slice(&sp.to_le_bytes());
        image[4..8].copy_from_slice(&pc.to_le_bytes());
        image
    }

    #[test]
    fn valid_image_has_no_warnings() {
        assert!(check(&image(0x2000_c000, 0x0800_4135, 0x1000)).is_empty());
    }

    #[test]
    fn short_file_is_flagged() {
        assert_eq!(check(&[1, 2, 3]), vec![ImageWarning::TooShort]);
    }

    #[test]
    fn image_linked_for_address_zero_is_flagged() {
        // e.g. a bootloader image or a binary linked for 0x0800_0000
        assert_eq!(
            check(&image(0x2000_c000, 0x0800_0135, 0x1000)),
            vec![ImageWarning::ResetVector(0x0800_0135)]
        );
    }

    #[test]
    fn text_file_is_flagged_twice() {
        assert_eq!(check(b":020000040800F2\n").len(), 2);
    }

    proptest! {
        #[test]
        fn check_never_panics(data in proptest::collection::vec(any::<u8>(), 0..64)) {
            let _warnings = check(&data);
        }
    }
}
