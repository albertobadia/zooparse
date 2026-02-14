use crate::core::error::Result;
use crate::core::io::writer::ZooWriter;

pub struct BigListBuilder {
    page_size: usize,
    levels: Vec<Vec<u64>>,
    length: u64,
    item_offsets: Vec<u64>,
}

impl BigListBuilder {
    pub fn new(page_size: usize) -> Self {
        Self {
            page_size,
            levels: vec![Vec::with_capacity(page_size)],
            length: 0,
            item_offsets: Vec::new(),
        }
    }

    pub fn append(&mut self, writer: &mut ZooWriter, item_offset: u64) -> Result<()> {
        self.levels[0].push(item_offset);
        self.item_offsets.push(item_offset);
        self.length += 1;

        if self.levels[0].len() >= self.page_size {
            self.flush_level(writer, 0)?;
        }
        Ok(())
    }

    fn flush_level(&mut self, writer: &mut ZooWriter, level_idx: usize) -> Result<()> {
        let buffer = std::mem::replace(
            &mut self.levels[level_idx],
            Vec::with_capacity(self.page_size),
        );
        let node_offset = writer.write_array(&buffer)?;

        let next_level = level_idx + 1;
        if next_level >= self.levels.len() {
            self.levels.push(Vec::with_capacity(self.page_size));
        }

        self.levels[next_level].push(node_offset);
        if self.levels[next_level].len() >= self.page_size {
            self.flush_level(writer, next_level)?;
        }
        Ok(())
    }

    pub fn finish(mut self, writer: &mut ZooWriter) -> Result<u64> {
        for i in 0..self.levels.len() - 1 {
            if !self.levels[i].is_empty() {
                self.flush_level(writer, i)?;
            }
        }

        let root_items = self.levels.last().unwrap();
        let height = (self.levels.len() - 1) as u8;

        let tree_root_offset = writer.write_array(root_items)?;

        writer.write_biglist(self.page_size as u32, height, self.length, tree_root_offset)
    }

    pub fn finish_with_flat_index(mut self, writer: &mut ZooWriter) -> Result<(u64, Vec<u64>)> {
        for i in 0..self.levels.len() - 1 {
            if !self.levels[i].is_empty() {
                self.flush_level(writer, i)?;
            }
        }

        let root_items = self.levels.last().unwrap();
        let height = (self.levels.len() - 1) as u8;

        let tree_root_offset = writer.write_array(root_items)?;

        let biglist_offset =
            writer.write_biglist(self.page_size as u32, height, self.length, tree_root_offset)?;

        Ok((biglist_offset, self.item_offsets))
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn item_offsets(&self) -> &[u64] {
        &self.item_offsets
    }
}
