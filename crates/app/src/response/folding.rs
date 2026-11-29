use std::collections::BTreeSet;

use super::ResponseBuffer;

const OPENERS: [char; 2] = ['{', '['];
const CLOSERS: [char; 2] = ['}', ']'];

pub struct FoldRegion {
    open: usize,
    close: usize,
}

#[derive(Default)]
pub struct BodyFolds {
    regions: Vec<FoldRegion>,
    folded: BTreeSet<usize>,
    visible: Option<Vec<usize>>,
    row_count: usize,
}

impl BodyFolds {
    pub fn of_json(buffer: &ResponseBuffer) -> Self {
        let mut open = Vec::new();
        let mut regions = Vec::new();
        for index in (0..buffer.row_count()).filter(|index| buffer.is_whole_line(*index)) {
            let row = buffer.row(index).trim();
            if row.starts_with(CLOSERS) {
                if let Some(start) = open.pop() {
                    regions.push(FoldRegion {
                        open: start,
                        close: index,
                    });
                }
            }
            if row.ends_with(OPENERS) {
                open.push(index);
            }
        }
        regions.retain(|region| region.close > region.open + 1);
        regions.sort_by_key(|region| region.open);
        BodyFolds {
            regions,
            row_count: buffer.row_count(),
            ..BodyFolds::default()
        }
    }

    pub fn flat(buffer: &ResponseBuffer) -> Self {
        BodyFolds {
            row_count: buffer.row_count(),
            ..BodyFolds::default()
        }
    }

    pub fn closing_of(&self, row: usize) -> Option<usize> {
        self.regions
            .binary_search_by_key(&row, |region| region.open)
            .ok()
            .map(|found| self.regions[found].close)
    }

    pub fn is_folded(&self, row: usize) -> bool {
        self.folded.contains(&row)
    }

    pub fn toggle(&mut self, row: usize) {
        if self.closing_of(row).is_none() {
            return;
        }
        if !self.folded.remove(&row) {
            self.folded.insert(row);
        }
        self.rebuild();
    }

    pub fn reveal(&mut self, row: usize) {
        let hiding: Vec<usize> = self
            .folded
            .iter()
            .copied()
            .filter(|open| {
                self.closing_of(*open)
                    .is_some_and(|close| *open < row && row <= close)
            })
            .collect();
        if hiding.is_empty() {
            return;
        }
        for open in hiding {
            self.folded.remove(&open);
        }
        self.rebuild();
    }

    pub fn visible_count(&self) -> usize {
        self.visible.as_ref().map_or(self.row_count, Vec::len)
    }

    pub fn row_at(&self, position: usize) -> usize {
        self.visible
            .as_ref()
            .map_or(position, |visible| visible[position])
    }

    pub fn position_of(&self, row: usize) -> usize {
        self.visible
            .as_ref()
            .map_or(row, |visible| visible.partition_point(|shown| *shown < row))
    }

    fn rebuild(&mut self) {
        if self.folded.is_empty() {
            self.visible = None;
            return;
        }
        let mut visible = Vec::new();
        let mut row = 0;
        while row < self.row_count {
            visible.push(row);
            row = match self.closing_of(row).filter(|_| self.is_folded(row)) {
                Some(close) => close + 1,
                None => row + 1,
            };
        }
        self.visible = Some(visible);
    }
}

#[cfg(test)]
mod tests {
    use super::BodyFolds;
    use crate::response::ResponseBuffer;

    fn sample() -> ResponseBuffer {
        ResponseBuffer::from_text(
            "{\n  \"a\": {\n    \"b\": 1\n  },\n  \"c\": [\n    2,\n    3\n  ],\n  \"d\": \"x{\"\n}"
                .to_string(),
        )
    }

    #[test]
    fn objects_and_arrays_spanning_rows_can_fold() {
        let buffer = sample();
        let folds = BodyFolds::of_json(&buffer);
        assert_eq!(folds.closing_of(0), Some(9));
        assert_eq!(folds.closing_of(1), Some(3));
        assert_eq!(folds.closing_of(4), Some(7));
        assert_eq!(folds.closing_of(8), None);
        assert_eq!(folds.visible_count(), 10);
    }

    #[test]
    fn folding_hides_the_inner_rows_and_reveal_brings_them_back() {
        let buffer = sample();
        let mut folds = BodyFolds::of_json(&buffer);
        folds.toggle(1);
        folds.toggle(4);
        assert_eq!(folds.visible_count(), 5);
        assert_eq!(
            (0..5).map(|at| folds.row_at(at)).collect::<Vec<_>>(),
            vec![0, 1, 4, 8, 9]
        );
        assert_eq!(folds.position_of(8), 3);
        folds.reveal(6);
        assert!(!folds.is_folded(4));
        assert!(folds.is_folded(1));
        folds.toggle(1);
        assert_eq!(folds.visible_count(), 10);
    }
}
