//! Ontologies as text in functional syntax, and their order as lines.

use {
    iri_rfc3987::Iri,
    owl_canonical_form::{
        Group, OntologyPart, OrderedPart, OrderingError, OrderingLimits, OrderingRules,
        OrderingStage, PartComments, Repetitions,
    },
    owl_functional_codec::{
        CommentPlace, Event, FunctionalReader, FunctionalWriter, Limits, StructureLimits,
        WriteLimits,
    },
    owl_structural_model::{Axiom, OntologyId},
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{num::NonZeroUsize, sync::Arc},
};

/// A small generator of pseudo-random numbers (`SplitMix64`).
pub struct Random(u64);

impl Random {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((bits ^ (bits >> 31)) % limit as u64).unwrap()
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.below(last + 1));
        }
    }
}

pub const fn size(bytes: usize) -> NonZeroUsize {
    NonZeroUsize::new(bytes).unwrap()
}

pub fn iri(text: &str) -> Iri<String> {
    Iri::parse_owned(text.to_owned()).unwrap()
}

/// A name in the namespace `ex:`.
pub fn ex(name: &str) -> Iri<String> {
    iri(&format!("http://example.org/{name}"))
}

pub fn sorter(bytes: u64) -> SorterHandle {
    SorterHandle::spawn(
        SorterConfig::default(),
        32,
        Arc::new(StaticPressure::new(bytes, 0)),
        std::env::temp_dir(),
    )
}

/// The parts of an ontology, in some order.
#[derive(Clone, Default)]
pub struct Document(pub Vec<(OntologyPart, PartComments)>);

impl Document {
    const PREFIXES: &str = "Prefix(ex:=<http://example.org/>)\n\
                            Prefix(skos:=<http://www.w3.org/2004/02/skos/core#>)\n";
    const LIMIT: NonZeroUsize = size(64 << 20);

    pub fn of(axioms: impl IntoIterator<Item = Axiom>) -> Self {
        let part = |axiom| {
            (
                OntologyPart::Axiom(Box::new(axiom)),
                PartComments::default(),
            )
        };
        Self(axioms.into_iter().map(part).collect())
    }

    fn structure() -> StructureLimits {
        StructureLimits::new()
            .with_expression_depth(size(StructureLimits::MAX_DEPTH))
            .with_expression_nodes(Self::LIMIT)
            .with_class_operands(Self::LIMIT)
    }

    /// Read the axioms of an ontology without a header.
    pub async fn axioms(axioms: &str) -> Self {
        let mut document = Self::read(&format!("Ontology(\n{axioms}\n)")).await;
        document.0.remove(0);
        document
    }

    /// Read a document from its header on.
    pub async fn read(text: &str) -> Self {
        let text = format!("{}{text}", Self::PREFIXES);
        let limits = Limits {
            token_bytes: Self::LIMIT,
            prefixes: 8,
        };
        let mut reader = FunctionalReader::new(text.as_bytes(), limits)
            .with_structure_limits(Self::structure())
            .with_event_bytes_limit(Self::LIMIT)
            .with_blank_node_scope(iri("urn:document"))
            .with_comments(Self::LIMIT);
        let mut events = Vec::new();
        while let Some(event) = reader.next_event().await.unwrap() {
            events.push((Self::part(event), PartComments::default()));
            for (place, comment) in reader.take_comments() {
                let of = |number: owl_functional_codec::EventNumber| {
                    usize::try_from(number.get()).unwrap()
                };
                match place {
                    CommentPlace::Above(at) | CommentPlace::Within(at) => {
                        events[of(at)].1.above.push(comment);
                    }
                    CommentPlace::Beside(at) => events[of(at)].1.beside.push(comment),
                    CommentPlace::Start | CommentPlace::End => {}
                }
            }
        }
        let parts = events.into_iter();
        Self(
            parts
                .filter_map(|(part, comments)| Some((part?, comments)))
                .collect(),
        )
    }

    fn part(event: Event) -> Option<OntologyPart> {
        match event {
            Event::Ontology(id) => Some(OntologyPart::Header(id)),
            Event::Import(iri) => Some(OntologyPart::Import(iri)),
            Event::OntologyAnnotation(it) => Some(OntologyPart::Annotation(it)),
            Event::Axiom(axiom) => Some(OntologyPart::Axiom(axiom)),
            Event::Prefix { .. } | Event::End => None,
        }
    }

    pub fn shuffled(&self, random: &mut Random) -> Self {
        let mut document = self.clone();
        random.shuffle(&mut document.0);
        document
    }

    pub async fn order(&self) -> Ordered {
        self.order_with(&sorter(256 << 20)).await
    }

    pub async fn order_with(&self, sorter: &SorterHandle) -> Ordered {
        self.try_order(sorter, OrderingLimits::default())
            .await
            .unwrap()
    }

    pub async fn try_order(
        &self,
        sorter: &SorterHandle,
        limits: OrderingLimits,
    ) -> Result<Ordered, OrderingError> {
        self.collect(OrderingStage::open(sorter, limits).await?)
            .await
    }

    pub async fn order_by(&self, sorter: &SorterHandle, rules: OrderingRules) -> Ordered {
        let stage = OrderingStage::open_with(sorter, OrderingLimits::default(), rules).await;
        self.collect(stage.unwrap()).await.unwrap()
    }

    async fn collect(&self, mut stage: OrderingStage) -> Result<Ordered, OrderingError> {
        for (part, comments) in self.0.clone() {
            stage.insert(part, comments).await?;
        }
        let mut ontology = stage.finish().await?;
        let mut parts = Vec::new();
        while let Some(part) = ontology.next_part().await? {
            parts.push(part);
        }
        let repetitions = ontology.repetitions();
        ontology.close().await?;
        Ok(Ordered { parts, repetitions })
    }

    /// One part with its comments, in functional syntax.
    pub async fn text(part: OntologyPart, comments: &PartComments) -> String {
        let limits = WriteLimits {
            event_bytes: Self::LIMIT,
            prefixes: 8,
        };
        let mut writer =
            FunctionalWriter::new(Vec::new(), limits).with_structure_limits(Self::structure());
        let namespaces = [
            ("ex", "http://example.org/"),
            ("skos", "http://www.w3.org/2004/02/skos/core#"),
        ];
        for (name, namespace) in namespaces {
            let (name, namespace) = (name.to_owned(), iri(namespace));
            let event = Event::Prefix { name, namespace };
            writer.write_event(&event).await.unwrap();
        }
        let mut start = Self::PREFIXES.len();
        let event = match part {
            OntologyPart::Header(id) => Event::Ontology(id),
            part => {
                let header = Event::Ontology(OntologyId::anonymous());
                writer.write_event(&header).await.unwrap();
                start += "Ontology(\n".len();
                match part {
                    OntologyPart::Header(id) => Event::Ontology(id),
                    OntologyPart::Import(iri) => Event::Import(iri),
                    OntologyPart::Annotation(it) => Event::OntologyAnnotation(it),
                    OntologyPart::Axiom(axiom) => Event::Axiom(axiom),
                }
            }
        };
        let comments = comments.as_event_comments();
        writer.write_commented(&event, comments).await.unwrap();
        let text = String::from_utf8(writer.into_inner()).unwrap();
        text[start..].to_owned()
    }
}

/// The parts of an ontology in the order that the crate gives them.
pub struct Ordered {
    pub parts: Vec<OrderedPart>,
    pub repetitions: Repetitions,
}

impl Ordered {
    /// The document, with an empty line between two groups.
    pub async fn text(&self) -> String {
        let mut text = String::new();
        for (index, part) in self.parts.iter().enumerate() {
            if part.starts_group() && index > 0 {
                text.push('\n');
            }
            text.push_str(&Document::text(part.part().clone(), part.comments()).await);
        }
        text
    }

    pub fn groups(&self) -> Vec<Group> {
        let starts = self.parts.iter().filter(|part| part.starts_group());
        starts.map(|part| part.group().clone()).collect()
    }

    pub fn into_document(self) -> Document {
        Document(
            self.parts
                .into_iter()
                .map(OrderedPart::into_parts)
                .collect(),
        )
    }
}

/// Read these axioms, order them and check the text. Order the result again,
/// and the same axioms in other orders: the text must be the same.
pub async fn check(axioms: &str, expected: &str) {
    let document = Document::axioms(axioms).await;
    let ordered = document.order().await;
    assert_eq!(ordered.text().await, expected);
    let again = ordered.into_document().order().await;
    assert_eq!(again.text().await, expected);
    assert_eq!(again.repetitions, Repetitions::default());
    for seed in 0..8 {
        let shuffled = document.shuffled(&mut Random::new(seed));
        assert_eq!(shuffled.order().await.text().await, expected);
    }
}

/// The labels in a text, in their order there, each once.
pub fn labels(text: &str) -> Vec<&str> {
    let mut labels = Vec::new();
    for piece in text.split("_:").skip(1) {
        let is_label = |it: char| it.is_ascii_alphanumeric() || it == '-';
        let end = piece.find(|it| !is_label(it)).unwrap_or(piece.len());
        if !labels.contains(&&piece[..end]) {
            labels.push(&piece[..end]);
        }
    }
    labels
}
