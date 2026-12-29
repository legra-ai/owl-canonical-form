//! Axioms.

use {
    super::{Code, Damaged, Decoder, Encoder},
    crate::{
        OrderingError,
        iris::{Iris, Walk},
    },
    owl_structural_model::Axiom,
};

/// The annotations of an entity come after its declarations.
const ANNOTATION_ASSERTION: u8 = 2;

const DISJOINT_UNION: u8 = 6;

const HAS_KEY: u8 = 27;

/// Comes after every IRI, because no UTF-8 text has this byte.
const AFTER_IRIS: u8 = 0xFF;

/// The bytes before those of an axiom that put it directly behind the other
/// axioms about a class, if it is a `HasKey`. The labels of anonymous
/// individuals follow from the tags, so another tag could change them.
pub(crate) fn mark_among_classes(axiom: &[u8]) -> &'static [u8] {
    if axiom.first() == Some(&HAS_KEY) {
        &[DISJOINT_UNION, AFTER_IRIS]
    } else {
        &[]
    }
}

/// Gives each kind of axiom its place in a group, and the order of its
/// operands. Its annotations come last, so an axiom without annotations is
/// before the same one with annotations.
macro_rules! axiom_code {
    ($($tag:literal $kind:ident { $($operand:ident),* },)*) => {
        impl Code for Axiom {
            fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
                match self {
                    Self::AnnotationAssertion { property, subject, value, annotations } => {
                        out.tag(ANNOTATION_ASSERTION);
                        subject.encode(out)?;
                        out.annotation_property(property)?;
                        value.encode(out)?;
                        annotations.encode(out)
                    }
                    $(Self::$kind { $($operand,)* annotations } => {
                        out.tag($tag);
                        $($operand.encode(out)?;)*
                        annotations.encode(out)
                    })*
                }
            }

            fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
                match input.tag()? {
                    ANNOTATION_ASSERTION => Ok(Self::AnnotationAssertion {
                        subject: Code::decode(input)?,
                        property: input.annotation_property()?,
                        value: Code::decode(input)?,
                        annotations: Code::decode(input)?,
                    }),
                    DISJOINT_UNION if input.is_next(AFTER_IRIS) => {
                        input.tag()?;
                        Self::decode(input)
                    }
                    $($tag => Ok(Self::$kind {
                        $($operand: Code::decode(input)?,)*
                        annotations: Code::decode(input)?,
                    }),)*
                    _ => Err(Damaged),
                }
            }
        }

        impl Iris for Axiom {
            fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
                match self {
                    Self::AnnotationAssertion { property, subject, value, annotations } => {
                        subject.visit(walk)?;
                        property.visit(walk)?;
                        value.visit(walk)?;
                        annotations.visit(walk)
                    }
                    $(Self::$kind { $($operand,)* annotations } => {
                        $($operand.visit(walk)?;)*
                        annotations.visit(walk)
                    })*
                }
            }
        }
    };
}

axiom_code! {
    1 Declaration { entity },
    3 SubClassOf { sub_class, super_class },
    4 EquivalentClasses { classes },
    5 DisjointClasses { classes },
    6 DisjointUnion { class, classes },
    7 SubObjectPropertyOf { sub_property, super_property },
    8 FunctionalObjectProperty { property },
    9 InverseFunctionalObjectProperty { property },
    10 ReflexiveObjectProperty { property },
    11 IrreflexiveObjectProperty { property },
    12 SymmetricObjectProperty { property },
    13 AsymmetricObjectProperty { property },
    14 TransitiveObjectProperty { property },
    15 EquivalentObjectProperties { properties },
    16 DisjointObjectProperties { properties },
    17 InverseObjectProperties { properties },
    18 ObjectPropertyDomain { property, domain },
    19 ObjectPropertyRange { property, range },
    20 SubDataPropertyOf { sub_property, super_property },
    21 EquivalentDataProperties { properties },
    22 DisjointDataProperties { properties },
    23 DataPropertyDomain { property, domain },
    24 DataPropertyRange { property, range },
    25 FunctionalDataProperty { property },
    26 DatatypeDefinition { datatype, range },
    27 HasKey { class, properties },
    28 SameIndividual { individuals },
    29 DifferentIndividuals { individuals },
    30 ClassAssertion { individual, class },
    31 ObjectPropertyAssertion { source, property, target },
    32 NegativeObjectPropertyAssertion { source, property, target },
    33 DataPropertyAssertion { source, property, value },
    34 NegativeDataPropertyAssertion { source, property, value },
    35 SubAnnotationPropertyOf { sub_property, super_property },
    36 AnnotationPropertyDomain { property, domain },
    37 AnnotationPropertyRange { property, range },
}
