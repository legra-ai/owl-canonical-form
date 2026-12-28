//! The rules of the order, one by one.

use {
    crate::support::{Document, check, ex},
    owl_canonical_form::Group,
};

#[tokio::test]
async fn axioms_stand_with_the_entity_that_they_are_about() {
    check(
        r#"
        DisjointClasses(ex:Teapot ex:Jug ex:Cup)
        SubClassOf(ex:Teapot ex:Pot)
        AnnotationAssertion(skos:editorialNote ex:Teapot "Sold out.")
        Declaration(Class(ex:Teapot))
        Declaration(Class(ex:Pot))
        "#,
        r#"Declaration(Class(ex:Pot))

Declaration(Class(ex:Teapot))
AnnotationAssertion(skos:editorialNote ex:Teapot "Sold out.")
SubClassOf(ex:Teapot ex:Pot)

DisjointClasses(ex:Cup ex:Jug ex:Teapot)
"#,
    )
    .await;
}

#[tokio::test]
async fn the_header_comes_first() {
    let document = Document::read(
        r#"Ontology(ex:tea ex:tea-2
        Import(ex:pots) Import(ex:cups) Import(ex:pots)
        Annotation(skos:note "n") Annotation(rdfs:comment "c") Annotation(rdfs:label "l")
        Declaration(Class(ex:A)))"#,
    )
    .await;
    let ordered = document.order().await;
    assert_eq!(
        ordered.text().await,
        r#"Ontology(<http://example.org/tea> <http://example.org/tea-2>
Import(<http://example.org/cups>)
Import(<http://example.org/pots>)
Annotation(rdfs:label "l")
Annotation(rdfs:comment "c")
Annotation(skos:note "n")

Declaration(Class(ex:A))
"#
    );
    assert_eq!(ordered.groups(), [Group::Header, Group::Entity(ex("A"))]);
    assert_eq!(ordered.repetitions.parts.count(), 1);
}

#[tokio::test]
async fn groups_sort_by_the_full_iri() {
    check(
        "Declaration(Class(<http://example.org/a>)) Declaration(Class(<urn:a>))
        Declaration(Class(<http://example.org/Z>)) Declaration(Class(skos:Concept))
        Declaration(Class(<http://example.org/\u{FFEE}>))
        Declaration(Class(<http://example.org/\u{10000}>))
        Declaration(Class(<http://example.org/ab>))",
        "Declaration(Class(ex:Z))\n\nDeclaration(Class(ex:a))\n\nDeclaration(Class(ex:ab))\n\n\
        Declaration(Class(ex:\u{FFEE}))\n\n\
        Declaration(Class(ex:\u{10000}))\n\nDeclaration(Class(skos:Concept))\n\n\
        Declaration(Class(<urn:a>))\n",
    )
    .await;
}

#[tokio::test]
async fn a_symmetric_axiom_with_two_operands_stands_with_the_first_name() {
    check(
        "EquivalentClasses(ObjectSomeValuesFrom(ex:p ex:A) ex:B)
        DisjointClasses(ex:C ex:B ex:C)
        SameIndividual(ex:i ex:h)
        InverseObjectProperties(ObjectInverseOf(ex:a) ex:p)
        DisjointDataProperties(ex:e ex:d)
        EquivalentClasses(ObjectHasSelf(ex:p) ObjectHasSelf(ex:a))
        DifferentIndividuals(ex:c ex:a ex:b)",
        "EquivalentClasses(ex:B ObjectSomeValuesFrom(ex:p ex:A))
DisjointClasses(ex:B ex:C)

DisjointDataProperties(ex:d ex:e)

SameIndividual(ex:h ex:i)

InverseObjectProperties(ex:p ObjectInverseOf(ex:a))

EquivalentClasses(ObjectHasSelf(ex:a) ObjectHasSelf(ex:p))
DifferentIndividuals(ex:a ex:b ex:c)
",
    )
    .await;
}

#[tokio::test]
async fn an_axiom_about_an_expression_stands_at_the_end() {
    check(
        "SubClassOf(ObjectUnionOf(ex:B ex:A) ex:A)
        ObjectPropertyDomain(ObjectInverseOf(ex:p) ex:A)
        HasKey(ObjectHasSelf(ex:p) (ex:p) ())
        Declaration(Class(ex:Z))",
        "Declaration(Class(ex:Z))

SubClassOf(ObjectUnionOf(ex:A ex:B) ex:A)
ObjectPropertyDomain(ObjectInverseOf(ex:p) ex:A)
HasKey(ObjectHasSelf(ex:p) (ex:p) ())
",
    )
    .await;
}

/// The order of a list means something, and so does a member that comes again.
#[tokio::test]
async fn a_property_chain_stays_as_it_is() {
    check(
        "SubObjectPropertyOf(ObjectPropertyChain(ex:z ex:a ex:z ex:z) ex:r)
        SubObjectPropertyOf(ex:r ex:a)
        SubObjectPropertyOf(ObjectPropertyChain(ex:a ex:a) ObjectInverseOf(ex:r))",
        "SubObjectPropertyOf(ex:r ex:a)
SubObjectPropertyOf(ObjectPropertyChain(ex:z ex:a ex:z ex:z) ex:r)

SubObjectPropertyOf(ObjectPropertyChain(ex:a ex:a) ObjectInverseOf(ex:r))
",
    )
    .await;
}

#[tokio::test]
async fn an_iri_with_two_uses_has_one_group() {
    check(
        "ClassAssertion(ex:Kind ex:A) SubClassOf(ex:A ex:B)
        Declaration(NamedIndividual(ex:A)) Declaration(Class(ex:A))
        Declaration(AnnotationProperty(ex:A)) Declaration(DataProperty(ex:A))
        Declaration(ObjectProperty(ex:A)) Declaration(Datatype(ex:A))",
        "Declaration(Class(ex:A))
Declaration(Datatype(ex:A))
Declaration(ObjectProperty(ex:A))
Declaration(DataProperty(ex:A))
Declaration(AnnotationProperty(ex:A))
Declaration(NamedIndividual(ex:A))
SubClassOf(ex:A ex:B)
ClassAssertion(ex:Kind ex:A)
",
    )
    .await;
}

#[tokio::test]
async fn labels_and_comments_come_before_other_annotations() {
    check(
        r#"
        AnnotationAssertion(skos:definition ex:A "d")
        AnnotationAssertion(ex:note ex:A "n")
        AnnotationAssertion(rdfs:comment ex:A "c")
        AnnotationAssertion(rdfs:label ex:A "b"@nl)
        AnnotationAssertion(rdfs:label ex:A "b"@EN)
        AnnotationAssertion(rdfs:label ex:A "b"@en)
        AnnotationAssertion(rdfs:label ex:A "b"@en-GB)
        AnnotationAssertion(rdfs:label ex:A "b"^^ex:type)
        AnnotationAssertion(rdfs:label ex:A "b")
        AnnotationAssertion(rdfs:label ex:A "a b"@en)
        AnnotationAssertion(rdfs:label ex:A "a"@en)
        AnnotationAssertion(rdfs:label ex:A ex:z)
        "#,
        r#"AnnotationAssertion(rdfs:label ex:A ex:z)
AnnotationAssertion(rdfs:label ex:A "a"@en)
AnnotationAssertion(rdfs:label ex:A "a b"@en)
AnnotationAssertion(rdfs:label ex:A "b"^^ex:type)
AnnotationAssertion(rdfs:label ex:A "b")
AnnotationAssertion(rdfs:label ex:A "b"@EN)
AnnotationAssertion(rdfs:label ex:A "b"@en)
AnnotationAssertion(rdfs:label ex:A "b"@en-GB)
AnnotationAssertion(rdfs:label ex:A "b"@nl)
AnnotationAssertion(rdfs:comment ex:A "c")
AnnotationAssertion(ex:note ex:A "n")
AnnotationAssertion(skos:definition ex:A "d")
"#,
    )
    .await;
}

#[tokio::test]
async fn names_come_before_expressions() {
    check(
        r#"
        SubClassOf(ex:A ObjectIntersectionOf(
            ObjectMinCardinality(10 ex:p) ObjectMinCardinality(2 ex:q)
            DataHasValue(ex:d "x") ObjectUnionOf(ex:Z ex:Y) ObjectOneOf(ex:j ex:i)
            ObjectSomeValuesFrom(ObjectInverseOf(ex:a) ex:B) ObjectSomeValuesFrom(ex:p ex:B)
            ex:Z ex:B))
        SubClassOf(ex:A ex:Z)
        SubClassOf(Annotation(skos:note "2") Annotation(skos:note "1") ex:A ex:Z)
        "#,
        r#"SubClassOf(ex:A ex:Z)
SubClassOf(Annotation(skos:note "1") Annotation(skos:note "2") ex:A ex:Z)
SubClassOf(ex:A ObjectIntersectionOf(ex:B ex:Z ObjectUnionOf(ex:Y ex:Z) ObjectOneOf(ex:i ex:j) ObjectSomeValuesFrom(ex:p ex:B) ObjectSomeValuesFrom(ObjectInverseOf(ex:a) ex:B) ObjectMinCardinality(2 ex:q) ObjectMinCardinality(10 ex:p) DataHasValue(ex:d "x")))
"#,
    )
    .await;
}
