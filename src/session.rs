//! One external sort: rows go in, then come out in the order of their keys.

use {
    crate::{
        OrderingError,
        row::{PartKey, PartRow},
    },
    futures_util::TryStreamExt,
    sort_governor::{SortOutput, SortSession, SortSpec, SorterHandle},
};

/// The input side of the sort.
pub(crate) struct Sorting(SortSession<PartKey, PartRow>);

impl Sorting {
    /// The bookkeeping that a buffered row takes beside its key and value.
    const ROW_OVERHEAD: usize = 64;

    pub(crate) async fn open(sorter: &SorterHandle) -> Result<Self, OrderingError> {
        // An unknown size: buffered in memory, spilled when the budget asks.
        // Copies are kept, because each can have comments.
        let spec = SortSpec::new(0, 0).labelled("ontology parts");
        Ok(Self(sorter.submit(spec).await?.into_session(false)))
    }

    pub(crate) async fn push(&mut self, row: PartRow) -> Result<(), OrderingError> {
        let key = row.key().clone();
        let bytes = key.retained_bytes() + row.retained_bytes() + Self::ROW_OVERHEAD;
        Ok(self.0.push_with_size(key, row, bytes).await?)
    }

    pub(crate) async fn finish(mut self) -> Result<Sorted, OrderingError> {
        Ok(Sorted {
            rows: self.0.finish().await?,
            next: None,
        })
    }
}

/// The output side of the sort, with one row of lookahead.
pub(crate) struct Sorted {
    rows: SortOutput<PartRow>,
    next: Option<PartRow>,
}

impl Sorted {
    pub(crate) async fn next(&mut self) -> Result<Option<PartRow>, OrderingError> {
        match self.next.take() {
            Some(row) => Ok(Some(row)),
            None => Ok(self.rows.try_next().await?),
        }
    }

    /// The next row, if it is a copy of the part with this key.
    pub(crate) async fn next_copy(
        &mut self,
        key: &PartKey,
    ) -> Result<Option<PartRow>, OrderingError> {
        self.next = self.next().await?;
        Ok(self.next.take_if(|row| row.key() == key))
    }

    /// Drop the remaining rows and wait until their files are removed.
    pub(crate) async fn close(mut self) -> Result<(), OrderingError> {
        Ok(self.rows.close().await?)
    }
}
