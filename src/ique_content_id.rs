//! Structural decoding of iQue content IDs from the iQueBrew Content_ID and
//! Genre pages. Eight-digit app IDs are kept opaque because their layout is
//! not sufficiently documented.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IqueContentId {
    Sksa { version: u16 },
    Game { genre: u8, title: u8, version: u8 },
    Manual { genre: u8, title: u8, version: u8 },
}

impl IqueContentId {
    pub fn summary(self) -> String {
        match self {
            Self::Sksa { version } => format!("SKSA version {version:03}"),
            Self::Game { genre, title, version } => {
                format!(
                    "Game — {} ({genre:02}), title code {title:02}, version {version:02}",
                    genre_label(genre).unwrap_or("unknown genre")
                )
            }
            Self::Manual { genre, title, version } => {
                format!(
                    "Manual — {} ({genre:02}), title code {title:02}, version {version:02}",
                    genre_label(genre).unwrap_or("unknown genre")
                )
            }
        }
    }
}

/// Decodes the decimal-form content ID stored as a big-endian u32.
/// Recognizes 4-digit SKSA IDs and 7-digit game/manual IDs only.
pub fn parse_content_id(id: u32) -> Option<IqueContentId> {
    let digits = id.to_string();
    let bytes = digits.as_bytes();
    match digits.len() {
        4 if bytes[0] == b'1' => Some(IqueContentId::Sksa { version: digits[1..].parse().ok()? }),
        7 if bytes[4] == b'1' || bytes[4] == b'9' => {
            let genre = digits[..2].parse().ok()?;
            let title = digits[2..4].parse().ok()?;
            let version = digits[5..].parse().ok()?;
            if bytes[4] == b'1' {
                Some(IqueContentId::Game { genre, title, version })
            } else {
                Some(IqueContentId::Manual { genre, title, version })
            }
        }
        _ => None,
    }
}

pub fn genre_label(code: u8) -> Option<&'static str> {
    Some(match code {
        11 => "Action",
        12 => "Fighting",
        13 => "Adventure",
        21 => "Role-playing",
        31 => "Strategy Simulation",
        32 => "War Strategy",
        41 => "Shooting",
        42 => "First-person Shooter",
        51 => "Sports",
        52 => "Car Racing",
        61 => "Puzzle",
        91 => "Others",
        99 => "Collection",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_game_manual_and_sksa_ids() {
        assert_eq!(parse_content_id(0x0010_CD30), Some(IqueContentId::Game { genre: 11, title: 1, version: 4 }));
        assert_eq!(parse_content_id(0x004F_5FF2), Some(IqueContentId::Manual { genre: 52, title: 1, version: 6 }));
        assert_eq!(parse_content_id(1106), Some(IqueContentId::Sksa { version: 106 }));
        assert_eq!(genre_label(52), Some("Car Racing"));
    }

    #[test]
    fn leaves_opaque_or_unrecognized_ids_undecoded() {
        assert_eq!(parse_content_id(10_000_003), None);
        assert_eq!(parse_content_id(2345), None);
        assert_eq!(parse_content_id(1_101_204), None);
        assert_eq!(genre_label(77), None);
    }
}
