//! One external sort: rows go in, then come out in the order of their keys.

use {
    crate::{
        OrderingError,
        row::{PartKey, PartRow},
    },
    futures_util::TryStreamExt,
    serde::{Serialize, de::DeserializeOwned},
    sort_governor::{SortOutput, SortSession, SortSpec, SorterHandle},
};

/// The input side of a sort. Rows with the same key all stay.
pub(crate) struct Sorting<K, V>(SortSession<K, V>);

impl<K, V> Sorting<K, V>
where
    K: Ord + Clone + Serialize + DeserializeOwned + Send + 'static,
    V: Serialize + DeserializeOwned + Send + 'static,
{
    /// The bookkeeping that a buffered row takes beside its key and value.
    const ROW_OVERHEAD: usize = 64;

    pub(crate) async fn open(
        sorter: &SorterHandle,
        label: &'static str,
    ) -> Result<Self, OrderingError> {
        // An unknown size: buffered in memory, spilled when the budget asks.
        let spec = SortSpec::new(0, 0).labelled(label);
        Ok(Self(sorter.submit(spec).await?.into_session(false)))
    }

    /// Add a row that holds `retained_bytes` in its key and value.
    pub(crate) async fn push(
        &mut self,
        key: K,
        value: V,
        retained_bytes: usize,
    ) -> Result<(), OrderingError> {
        let bytes = retained_bytes + Self::ROW_OVERHEAD;
        Ok(self.0.push_with_size(key, value, bytes).await?)
    }

    pub(crate) async fn finish(mut self) -> Result<Sorted<V>, OrderingError> {
        Ok(Sorted {
            rows: self.0.finish().await?,
            next: None,
        })
    }
}

impl Sorting<PartKey, PartRow> {
    /// Copies of a part are kept, because each can have comments.
    pub(crate) async fn of_parts(sorter: &SorterHandle) -> Result<Self, OrderingError> {
        Self::open(sorter, "ontology parts").await
    }

    pub(crate) async fn push_part(&mut self, row: PartRow) -> Result<(), OrderingError> {
        let key = row.key().clone();
        let bytes = key.retained_bytes() + row.retained_bytes();
        self.push(key, row, bytes).await
    }
}

/// The output side of a sort, with one row of lookahead.
pub(crate) struct Sorted<V> {
    rows: SortOutput<V>,
    next: Option<V>,
}

impl<V> Sorted<V> {
    pub(crate) async fn next(&mut self) -> Result<Option<V>, OrderingError> {
        match self.next.take() {
            Some(row) => Ok(Some(row)),
            None => Ok(self.rows.try_next().await?),
        }
    }

    /// The next row, if it is one of these.
    pub(crate) async fn next_if(
        &mut self,
        is_next: impl FnOnce(&V) -> bool,
    ) -> Result<Option<V>, OrderingError> {
        self.next = self.next().await?;
        Ok(self.next.take_if(|row| is_next(row)))
    }

    /// Drop the remaining rows and wait until their files are removed.
    pub(crate) async fn close(mut self) -> Result<(), OrderingError> {
        Ok(self.rows.close().await?)
    }
}
