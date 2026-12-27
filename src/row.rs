//! The rows of the sort.

use {
    crate::PartComments,
    owl_structural_model::{Comment, DocumentPosition},
    serde::{Deserialize, Serialize},
    std::num::NonZeroU64,
};

/// The place of a part in the order, followed by the part itself. Keys compare
/// byte by byte, and two parts with the same key are the same.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct PartKey(#[serde(with = "serde_bytes")] Vec<u8>);

impl PartKey {
    pub(crate) fn new(mut bytes: Vec<u8>) -> Self {
        bytes.shrink_to_fit();
        Self(bytes)
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    /// The memory that the key takes, inline and on the heap.
    pub(crate) const fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.0.capacity()
    }
}

/// A part and its comments. The sort returns values without their keys, so the
/// key is here as well.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PartRow {
    key: PartKey,
    // bounded: by the byte limit of one part.
    above: Vec<CommentRow>,
    // bounded: by the byte limit of one part.
    beside: Vec<CommentRow>,
    /// Where the part is in the source, if that is known.
    place: Option<SourcePlace>,
}

impl PartRow {
    pub(crate) fn new(key: PartKey, comments: PartComments, place: Option<SourcePlace>) -> Self {
        let rows = |comments: Vec<Comment>| comments.iter().map(CommentRow::new).collect();
        Self {
            key,
            above: rows(comments.above),
            beside: rows(comments.beside),
            place,
        }
    }

    /// The same part under other names.
    pub(crate) fn with_key(self, key: PartKey) -> Self {
        Self { key, ..self }
    }

    pub(crate) const fn key(&self) -> &PartKey {
        &self.key
    }

    pub(crate) const fn place(&self) -> Option<SourcePlace> {
        self.place
    }

    pub(crate) fn into_parts(self) -> (PartKey, PartComments) {
        let comments = |rows: Vec<CommentRow>| rows.into_iter().map(CommentRow::into).collect();
        let comments = PartComments {
            above: comments(self.above),
            beside: comments(self.beside),
        };
        (self.key, comments)
    }

    /// The memory that the row takes, inline and on the heap.
    pub(crate) fn retained_bytes(&self) -> usize {
        let rows = self.above.iter().chain(&self.beside);
        let comments: usize = rows.map(CommentRow::retained_bytes).sum();
        size_of::<Self>() + self.key.retained_bytes() + comments
    }
}

/// A position in the source, as it goes to the disk. They sort by offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct SourcePlace {
    offset: u64,
    line: NonZeroU64,
}

impl From<DocumentPosition> for SourcePlace {
    fn from(position: DocumentPosition) -> Self {
        Self {
            offset: position.byte_offset(),
            line: position.line(),
        }
    }
}

impl From<SourcePlace> for DocumentPosition {
    fn from(place: SourcePlace) -> Self {
        Self::new(place.offset, place.line)
    }
}

/// A comment as it goes to the disk.
#[derive(Debug, Serialize, Deserialize)]
struct CommentRow {
    text: String,
    place: SourcePlace,
    is_detached: bool,
}

impl CommentRow {
    fn new(comment: &Comment) -> Self {
        Self {
            text: comment.text().to_owned(),
            place: comment.position().into(),
            is_detached: comment.is_detached(),
        }
    }

    const fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.text.capacity()
    }
}

impl From<CommentRow> for Comment {
    fn from(row: CommentRow) -> Self {
        Self::new(row.text, row.place.into(), row.is_detached)
    }
}
