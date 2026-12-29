//! [`Placing`]: puts the parts in their groups, also when the group depends on
//! a declaration that comes later.

use {
    crate::{
        OrderingError, OrderingLimits,
        anonymous::Digest,
        pair::Pair,
        place::{Claim, Place},
        row::{PartKey, PartRow},
        session::{Sorted, Sorting},
    },
    serde::{Deserialize, Serialize},
    sort_governor::SorterHandle,
};

/// The number of a pair, in the order in which they came.
type PairNumber = u64;

/// Takes the parts with their keys, and sorts them.
pub(crate) struct Placing {
    place: Place,
    parts: Sorting<PartKey, PartRow>,
    /// Only if declarations count.
    pairs: Option<Box<Pairs>>,
}

impl Placing {
    pub(crate) async fn open(
        sorter: &SorterHandle,
        limits: OrderingLimits,
        place: Place,
    ) -> Result<Self, OrderingError> {
        let pairs = if place.0.pairs_by_declaration {
            Some(Box::new(Pairs::open(sorter, limits).await?))
        } else {
            None
        };
        Ok(Self {
            place,
            parts: Sorting::of_parts(sorter).await?,
            pairs,
        })
    }

    pub(crate) const fn place(&self) -> Place {
        self.place
    }

    pub(crate) async fn push(&mut self, row: PartRow, claim: Claim) -> Result<(), OrderingError> {
        if let Some(pairs) = &mut self.pairs {
            match claim {
                Claim::Nothing => {}
                Claim::Declares(entity) => pairs.declare(entity).await?,
                Claim::First(pair) => return Box::pin(pairs.insert(row, &pair)).await,
            }
        }
        self.parts.push_part(row).await
    }

    pub(crate) async fn finish(mut self) -> Result<Sorted<PartRow>, OrderingError> {
        if let Some(pairs) = self.pairs {
            Box::pin(pairs.finish(&mut self.parts)).await?;
        }
        self.parts.finish().await
    }
}

/// A pair as it came. It has the last group.
#[derive(Debug, Serialize, Deserialize)]
struct PairRow {
    number: PairNumber,
    part: PartRow,
}

/// An operand of a pair that can be declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct NameRow {
    entity: Digest,
    pair: PairNumber,
    operand: u8,
}

/// An operand of a pair that is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct FoundRow {
    pair: PairNumber,
    operand: u8,
}

/// Keeps the pairs, their names and all declarations in sorts until the end.
struct Pairs {
    sorter: SorterHandle,
    limits: OrderingLimits,
    count: PairNumber,
    rows: Sorting<PairNumber, PairRow>,
    names: Sorting<NameRow, NameRow>,
    declared: Sorting<Digest, Digest>,
}

impl Pairs {
    async fn open(sorter: &SorterHandle, limits: OrderingLimits) -> Result<Self, OrderingError> {
        Ok(Self {
            sorter: sorter.clone(),
            limits,
            count: 0,
            rows: Sorting::open(sorter, "pairs to place").await?,
            names: Sorting::open(sorter, "names in pairs").await?,
            declared: Sorting::open(sorter, "declared entities").await?,
        })
    }

    async fn declare(&mut self, entity: Digest) -> Result<(), OrderingError> {
        let bytes = 2 * size_of::<Digest>();
        self.declared.push(entity, entity, bytes).await
    }

    async fn insert(&mut self, part: PartRow, pair: &Pair) -> Result<(), OrderingError> {
        let number = self.count;
        self.count += 1;
        for (operand, entity) in pair.entities() {
            let row = NameRow {
                entity: Digest::of_entity(entity, self.limits)?,
                pair: number,
                operand,
            };
            let bytes = 2 * size_of::<NameRow>();
            self.names.push(row, row, bytes).await?;
        }
        let bytes = size_of::<PairRow>() + part.retained_bytes();
        let row = PairRow { number, part };
        self.rows.push(number, row, bytes).await
    }

    /// Put every pair in its group.
    async fn finish(self, parts: &mut Sorting<PartKey, PartRow>) -> Result<(), OrderingError> {
        if self.count == 0 {
            return Ok(());
        }
        let names = self.names.finish().await?;
        let declared = self.declared.finish().await?;
        let mut found = Self::found(&self.sorter, names, declared).await?;
        let mut rows = self.rows.finish().await?;
        while let Some(PairRow { number, part }) = rows.next().await? {
            let mut first = None;
            while let Some(row) = found.next_if(|row| row.pair == number).await? {
                first.get_or_insert(row.operand);
            }
            let part = match first {
                Some(operand) => {
                    let key = Place::beside(part.key(), operand, self.limits)?;
                    part.with_key(key)
                }
                None => part,
            };
            parts.push_part(part).await?;
        }
        Ok(())
    }

    /// The names that are declared, by pair.
    async fn found(
        sorter: &SorterHandle,
        mut names: Sorted<NameRow>,
        mut declared: Sorted<Digest>,
    ) -> Result<Sorted<FoundRow>, OrderingError> {
        let mut found = Sorting::open(sorter, "declared names in pairs").await?;
        let mut entity = declared.next().await?;
        while let Some(NameRow {
            entity: name,
            pair,
            operand,
        }) = names.next().await?
        {
            while entity.is_some_and(|it| it < name) {
                entity = declared.next().await?;
            }
            if entity == Some(name) {
                let row = FoundRow { pair, operand };
                found.push(row, row, 2 * size_of::<FoundRow>()).await?;
            }
        }
        found.finish().await
    }
}
