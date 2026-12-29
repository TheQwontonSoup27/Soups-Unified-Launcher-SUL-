//! Which video codecs to offer, judged from the graphics card's name.
//!
//! In plain words: AV1 makes smaller clips, but only newer cards can make it while a game runs. NVIDIA's list (read
//! 2026-12-14) says the RTX 20 and 30 series cannot, and the 40 and 50 series can. Where a name does not settle it the answer
//! is [`Support::Unknown`] and the real encoder is asked when SUL runs. It never guesses "yes".

/// Whether a card can do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// It can.
    Yes,
    /// It cannot.
    No,
    /// The name does not say: ask the encoder itself.
    Unknown,
}

/// A video codec SUL can offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    /// Plays everywhere. The default.
    H264,
    /// Smaller files, plays on most devices.
    Hevc,
    /// Smallest files, needs a new card to make.
    Av1,
}

/// Whether the card called `gpu_name` can encode AV1.
pub fn av1_encode_support(gpu_name: &str) -> Support {
    let name = gpu_name.to_lowercase();
    if name.contains("geforce gtx") {
        return Support::No;
    }
    let Some((_, model)) = name.split_once("geforce rtx ") else {
        return Support::Unknown;
    };
    let digits = model.bytes().take_while(u8::is_ascii_digit).count();
    if digits != 4 {
        return Support::Unknown;
    }
    match &model[..2] {
        "20" | "30" => Support::No,
        "40" | "50" => Support::Yes,
        _ => Support::Unknown,
    }
}

/// The codecs to show, in order. AV1 only when the card certainly has it.
pub fn offered_codecs(av1: Support) -> Vec<Codec> {
    let mut codecs = vec![Codec::H264, Codec::Hevc];
    if av1 == Support::Yes {
        codecs.push(Codec::Av1);
    }
    codecs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_decides_only_when_it_is_certain() {
        for (name, expected) in [
            ("NVIDIA GeForce RTX 3060 Ti", Support::No),
            ("GeForce RTX 2060", Support::No),
            ("GeForce GTX 1660", Support::No),
            ("NVIDIA GeForce RTX 4070", Support::Yes),
            ("NVIDIA GeForce RTX 5080", Support::Yes),
            ("nvidia GEFORCE rtx 4090", Support::Yes),
            ("NVIDIA RTX 4000 Ada Generation", Support::Unknown),
            ("NVIDIA RTX A4000", Support::Unknown),
            ("AMD Radeon RX 7800 XT", Support::Unknown),
            ("GeForce RTX 40", Support::Unknown),
            ("GeForce RTX 40700", Support::Unknown),
            ("GeForce RTX 6090", Support::Unknown),
            ("GeForce RTX ", Support::Unknown),
            ("GeForce RTX éé", Support::Unknown),
            ("", Support::Unknown),
        ] {
            assert_eq!(av1_encode_support(name), expected, "{name:?}");
        }
    }

    #[test]
    fn av1_is_offered_only_on_a_certain_yes() {
        let two = [Codec::H264, Codec::Hevc];
        assert_eq!(offered_codecs(Support::No), two);
        assert_eq!(offered_codecs(Support::Unknown), two);
        assert_eq!(
            offered_codecs(Support::Yes),
            [Codec::H264, Codec::Hevc, Codec::Av1]
        );
    }
}
