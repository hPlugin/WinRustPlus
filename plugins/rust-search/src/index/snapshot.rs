//! Same RSIDX002 format for NTFS and ReFS. Reject an obsolete journal before reading its tables.
use super::*;

pub(super) const MAGIC: &[u8; 8] = b"RSIDX002";
pub(super) const HEADER: usize = 8 + 7 * 8;

struct Layout {
    jid: u64,
    usn: i64,
    entries: usize,
    links: usize,
    live: usize,
    names: usize,
    entries_end: usize,
    links_end: usize,
    table_end: usize,
}

impl Layout {
    fn parse(header: &[u8], len: usize) -> Option<Self> {
        let header = header.get(..HEADER)?;
        if &header[..8] != MAGIC { return None; }
        let num = |i: usize| u64::from_le_bytes(header[8 + i * 8..16 + i * 8].try_into().unwrap());
        let entries = usize::try_from(num(2)).ok()?;
        let names = usize::try_from(num(3)).ok()?;
        let live = usize::try_from(num(4)).ok()?;
        let links = usize::try_from(num(5)).ok()?;
        let doubt = usize::try_from(num(6)).ok()?;
        if entries > MAX_REC || live > entries || names > MAX_ARENA || links > (u32::MAX - LINKS) as usize {
            return None;
        }
        let entries_end = entries.checked_mul(12)?;
        let links_end = entries_end.checked_add(links.checked_mul(16)?)?;
        let table_end = links_end.checked_add(doubt.checked_mul(8)?)?;
        if HEADER.checked_add(table_end)?.checked_add(names)? != len { return None; }
        Some(Self { jid: num(0), usn: num(1) as i64, entries, links, live, names, entries_end, links_end, table_end })
    }

    fn decode(self, table: &[u8], arena: Vec<u8>) -> Option<(Index, u64, i64)> {
        let mut ents = Vec::with_capacity(self.entries);
        let mut links = Vec::with_capacity(self.links);
        let mut used = 0usize;
        let mut live = 0usize;
        let int = |c: &[u8]| u32::from_le_bytes(c.try_into().unwrap());
        let mut slot = |c: &[u8]| {
            let e = Ent { parent: int(&c[0..4]), off: int(&c[4..8]), len: u16::from_le_bytes([c[8], c[9]]) };
            if e.len > 0 {
                let start = e.off as usize;
                let name = arena.get(start..start.checked_add(e.len as usize)?)?;
                // Index::name relies on every individual span being valid UTF-8.
                if !name.is_ascii() { std::str::from_utf8(name).ok()?; }
                used = used.checked_add(e.len as usize)?;
            }
            Some(e)
        };
        for c in table[..self.entries_end].as_chunks::<12>().0 {
            let e = slot(c)?;
            live += usize::from(e.len != 0);
            ents.push(e);
        }
        if live != self.live { return None; }
        for c in table[self.entries_end..self.links_end].as_chunks::<16>().0 {
            let name = slot(&c[4..])?;
            if name.len == 0 { return None; }
            links.push(Link { rec: int(&c[0..4]), name });
        }
        if !links.is_sorted_by_key(|l| l.rec) { return None; }
        let doubt = table[self.links_end..].as_chunks::<8>().0.iter().map(|&c| u64::from_le_bytes(c)).collect();
        let garbage = arena.len().checked_sub(used)?;
        let index = Index { ents, arena, live, garbage, settled: true, links, doubt, ..Index::default() };
        Some((index, self.jid, self.usn))
    }
}

impl Index {
    pub(crate) fn snapshot_len(&self) -> usize {
        HEADER + 12 * self.ents.len() + 16 * self.links.len() + 8 * self.doubt.len() + self.arena.len()
    }

    pub(crate) fn write_to(&self, w: &mut impl Write, jid: u64, usn: i64) -> io::Result<()> {
        w.write_all(MAGIC)?;
        for v in [jid, usn as u64, self.ents.len() as u64, self.arena.len() as u64, self.live as u64, self.links.len() as u64, self.doubt.len() as u64] {
            w.write_all(&v.to_le_bytes())?;
        }
        fn slot(e: Ent) -> [u8; 12] {
            let mut raw = [0; 12];
            raw[..4].copy_from_slice(&e.parent.to_le_bytes());
            raw[4..8].copy_from_slice(&e.off.to_le_bytes());
            raw[8..10].copy_from_slice(&e.len.to_le_bytes());
            raw
        }
        for &e in &self.ents { w.write_all(&slot(e))?; }
        for l in &self.links {
            w.write_all(&l.rec.to_le_bytes())?;
            w.write_all(&slot(l.name))?;
        }
        for frn in &self.doubt { w.write_all(&frn.to_le_bytes())?; }
        w.write_all(&self.arena)
    }

    pub(crate) fn read_from(b: &[u8]) -> Option<(Index, u64, i64)> {
        let layout = Layout::parse(b, b.len())?;
        let (table, names) = b[HEADER..].split_at(layout.table_end);
        layout.decode(table, names.to_vec())
    }

    pub(crate) fn read_saved(mut input: impl Read, len: u64, accept: impl FnOnce(u64, i64) -> bool) -> Option<(Index, i64)> {
        let mut header = [0; HEADER];
        input.read_exact(&mut header).ok()?;
        let layout = Layout::parse(&header, usize::try_from(len).ok()?)?;
        if !accept(layout.jid, layout.usn) { return None; }
        let mut read = |size| {
            let mut data = Vec::new();
            data.try_reserve_exact(size).ok()?;
            data.resize(size, 0);
            input.read_exact(&mut data).ok()?;
            Some(data)
        };
        let table = read(layout.table_end)?;
        let arena = read(layout.names)?;
        if input.read(&mut [0]).ok()? != 0 { return None; }
        let (index, _, usn) = layout.decode(&table, arena)?;
        Some((index, usn))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn rejects_stale_metadata_after_only_the_header() {
        let mut idx = Index::new();
        idx.insert(2, 1, "Тест.txt");
        let mut bytes = vec![];
        idx.write_to(&mut bytes, 8, 24).unwrap();
        let len = bytes.len() as u64;
        let mut cursor = Cursor::new(&bytes);
        assert!(Index::read_saved(&mut cursor, len, |jid, _| jid == 9).is_none());
        assert_eq!(cursor.position(), HEADER as u64);
        let (restored, usn) = Index::read_saved(bytes.as_slice(), len, |j, u| (j, u) == (8, 24)).unwrap();
        assert_eq!(restored.get(2), Some((1, "Тест.txt")));
        assert_eq!(usn, 24);
        assert!(Index::read_saved(&bytes[..bytes.len() - 1], len, |_, _| true).is_none());
        bytes.push(0);
        assert!(Index::read_saved(bytes.as_slice(), len, |_, _| true).is_none());
        bytes.pop();
        *bytes.last_mut().unwrap() = 0xff;
        assert!(Index::read_saved(bytes.as_slice(), len, |_, _| true).is_none());
    }
}
