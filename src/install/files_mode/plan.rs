//! One protected value holds the exact original registry data for both classes.
pub const VERB: &str = "WinRustPlus.Open";
pub const LABEL: &str = "WinRust+";
pub const CLASSES: [&str; 2] = ["Directory", "Drive"];
pub type Value = (u32, Vec<u8>);

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub sid: String,
    pub original: [Option<Value>; 2],
}

pub fn text(s: &str) -> Value {
    (1, s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect())
}

pub fn command(exe: &str) -> String {
    format!(r#""{exe}" --open-folder "%1\.""#)
}

pub fn restore_if_owned(current: Option<&Value>, ours: &Value) -> bool {
    current == Some(ours)
}

impl Snapshot {
    pub fn encode(&self) -> Vec<u8> {
        let mut buf = b"WRF1".to_vec();
        buf.extend_from_slice(&(self.sid.len() as u32).to_le_bytes());
        buf.extend_from_slice(self.sid.as_bytes());
        for value in &self.original {
            match value {
                None => buf.push(0),
                Some((ty, bytes)) => {
                    buf.push(1);
                    buf.extend_from_slice(&ty.to_le_bytes());
                    buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                    buf.extend_from_slice(bytes);
                }
            }
        }
        buf
    }

    pub fn decode(data: &[u8]) -> Option<Self> {
        fn word(input: &mut &[u8]) -> Option<u32> {
            Some(u32::from_le_bytes(input.split_off(..4)?.try_into().ok()?))
        }
        fn bytes<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
            let len = word(input)? as usize;
            input.split_off(..len)
        }
        let mut rest = data.strip_prefix(b"WRF1")?;
        let sid = std::str::from_utf8(bytes(&mut rest)?).ok()?.to_string();
        let mut original = [None, None];
        for value in &mut original {
            match *rest.split_off_first()? {
                0 => {}
                1 => *value = Some((word(&mut rest)?, bytes(&mut rest)?.to_vec())),
                _ => return None,
            }
        }
        rest.is_empty().then_some(Self { sid, original })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_physical_classes_and_quoted_absolute_argument() {
        assert_eq!(CLASSES, ["Directory", "Drive"]);
        let exe = r"C:\Program Files\winrust-files\rs-files.exe";
        assert_eq!(command(exe), r#""C:\Program Files\winrust-files\rs-files.exe" --open-folder "%1\.""#);
    }

    #[test]
    fn exact_registry_data_and_missing_values_survive() {
        let sid = "S-1-5-21-99-42-10-1002".to_string();
        for original in [
            [None, Some(text(""))],
            [Some(text("Другой проводник")), Some((2, text("%windir%").1))],
            [Some((3, vec![1, 0, 2, 255])), Some((0, vec![]))],
        ] {
            let snapshot = Snapshot { sid: sid.clone(), original };
            let encoded = snapshot.encode();
            assert_eq!(Snapshot::decode(&encoded), Some(snapshot));
            for n in 0..encoded.len() {
                assert!(Snapshot::decode(&encoded[..n]).is_none());
            }
            let mut damaged = encoded.clone();
            damaged.push(0);
            assert!(Snapshot::decode(&damaged).is_none());
            damaged[4..8].fill(255);
            assert!(Snapshot::decode(&damaged).is_none());
        }
    }

    #[test]
    fn undo_leaves_new_choices_and_deleted_values_alone() {
        let ours = text(VERB);
        assert!(restore_if_owned(Some(&ours), &ours));
        assert!(!restore_if_owned(None, &ours));
        assert!(!restore_if_owned(Some(&text("open")), &ours));
        assert!(!restore_if_owned(Some(&(2, ours.1.clone())), &ours));
    }
}
