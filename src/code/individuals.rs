//! Anonymous individuals, under the name that they have at the moment.

use {
    super::{Damaged, Decoder, Encoder},
    crate::{
        OrderingError,
        anonymous::{Description, Digest, Label},
    },
    iri_rfc3987::Iri,
    owl_structural_model::{BlankNodeId, Individual},
    std::collections::BTreeMap,
};

/// The labels for the anonymous individuals of one part.
// bounded: by the operands of one part.
pub(crate) type Labels = BTreeMap<Digest, Label>;

/// What to write for an anonymous individual.
pub(crate) enum Names {
    /// Its name in the source. This remembers which ones there were.
    // bounded: by the operands of one part.
    Source(Vec<Digest>),
    /// Its label.
    Labels(Labels),
    /// Nothing but that there is one, and which one beside it.
    Described(Description),
}

impl Encoder {
    /// Comes before an anonymous individual where an IRI could be. No text in
    /// UTF-8 has this byte, so IRIs come first.
    pub(super) const ANONYMOUS: u8 = 0xFF;
    const SOURCE: u8 = 1;
    const LABEL: u8 = 2;

    /// Write an anonymous individual of the source.
    pub(super) fn anonymous(&mut self, node: &BlankNodeId) -> Result<(), OrderingError> {
        match &mut self.names {
            Names::Source(seen) => seen.push(Digest::of_node(node)),
            Names::Labels(labels) => {
                let label = labels.get(&Digest::of_node(node)).cloned();
                return self.label(&label.ok_or(OrderingError::DamagedRow)?);
            }
            Names::Described(description) => {
                description.mention(node);
                self.tag(Self::ANONYMOUS);
                return Ok(());
            }
        }
        self.source(node)
    }

    /// Write an anonymous individual that was read from the bytes that this
    /// encoder wrote.
    pub(crate) fn written(&mut self, node: &BlankNodeId) -> Result<(), OrderingError> {
        match &self.names {
            Names::Labels(_) => self.label(&Label::new(node.label())?),
            Names::Source(_) | Names::Described(_) => self.source(node),
        }
    }

    fn source(&mut self, node: &BlankNodeId) -> Result<(), OrderingError> {
        self.tag(Self::ANONYMOUS);
        self.tag(Self::SOURCE);
        self.text(node.scope().as_str())?;
        self.text(node.label())
    }

    fn label(&mut self, label: &Label) -> Result<(), OrderingError> {
        self.tag(Self::ANONYMOUS);
        self.tag(Self::LABEL);
        self.text(label.content())?;
        self.number(label.number());
        Ok(())
    }

    /// The members of a set, in a description. Those that mention an anonymous
    /// individual are described on their own, because their order in the source
    /// means nothing. The set comes from the bytes of a key, so the others are
    /// in order and there are no repetitions.
    #[inline(never)]
    pub(super) fn described_members<T: super::Code>(
        &mut self,
        items: &[T],
    ) -> Result<usize, OrderingError> {
        self.describe(Description::open_set);
        for item in items {
            self.describe(Description::open_member);
            let start = self.len();
            self.tag(Self::MEMBER);
            item.encode(self)?;
            if self.describe(Description::is_closed) == Some(true) {
                self.describe(Description::drop_member);
            } else {
                let form = self.split_off(start);
                let is_name = form == [Self::MEMBER, Self::ANONYMOUS];
                self.describe(|it| it.close_member(&form, is_name));
            }
        }
        self.tag(Self::END);
        Ok(items.len())
    }

    fn describe<T>(&mut self, call: impl FnOnce(&mut Description) -> T) -> Option<T> {
        match &mut self.names {
            Names::Described(description) => Some(call(description)),
            Names::Source(_) | Names::Labels(_) => None,
        }
    }
}

impl Decoder<'_> {
    pub(crate) fn anonymous(&mut self) -> Result<BlankNodeId, Damaged> {
        if self.tag()? != Encoder::ANONYMOUS {
            return Err(Damaged);
        }
        match self.tag()? {
            Encoder::SOURCE => {
                let scope = Iri::parse_owned(self.text()?).map_err(|_| Damaged)?;
                BlankNodeId::try_new(scope, self.text()?).map_err(|_| Damaged)
            }
            Encoder::LABEL => {
                let content = self.text()?;
                Label::node(&content, self.number()?).ok_or(Damaged)
            }
            _ => Err(Damaged),
        }
    }
}

/// Names come before anonymous individuals.
impl super::Code for Individual {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        match self {
            Self::Named(iri) => iri.encode(out),
            Self::Anonymous(node) => out.anonymous(node),
        }
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        if input.is_next(Encoder::ANONYMOUS) {
            input.anonymous().map(Self::Anonymous)
        } else {
            super::Code::decode(input).map(Self::Named)
        }
    }
}
