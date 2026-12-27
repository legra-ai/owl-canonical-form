//! [`Description`]: an axiom as statements about its anonymous individuals.

use {
    super::Digest,
    iri_rfc3987::Iri,
    owl_structural_model::BlankNodeId,
    rdf_canonical_form::BlankNodeLabels,
    rdf_structural_model::{GraphName, Quad, Subject, Term, Triple},
};

/// Collects what an axiom says about its anonymous individuals.
///
/// In `DifferentIndividuals(ex:ann _:a _:b)`, the bytes of the axiom without
/// the names of `_:a` and `_:b` are its *form*. The axiom becomes a helper node
/// with one statement for each of them. The property of the statement has the
/// digest of the form, and the place in it:
///
/// ```text
/// _:axiom <urn:owl-canonical-form:…:1> _:a .
/// _:axiom <urn:owl-canonical-form:…:1> _:b .
/// ```
///
/// A set is one place, so its order in the source makes no difference. A
/// member that is more than a name has a helper node of its own.
pub(crate) struct Description {
    /// The part that is described. Helper nodes of two parts must differ, and
    /// those of two copies of one part must not.
    part: Digest,
    helpers: u64,
    /// The outermost first.
    // bounded: by the depth of an expression.
    open: Vec<Form>,
    // bounded: by the operands of one part.
    quads: Vec<Quad>,
}

/// What is known of an axiom or of a member of a set.
#[derive(Default)]
struct Form {
    places: u64,
    // bounded: by the operands of one part.
    mentions: Vec<(u64, Mention)>,
}

/// An individual, or the helper node of a member.
type Mention = BlankNodeId;

impl Description {
    pub(crate) fn new(part: Digest) -> Self {
        Self {
            part,
            helpers: 0,
            open: vec![Form::default()],
            quads: Vec::new(),
        }
    }

    fn innermost(&mut self) -> &mut Form {
        if self.open.is_empty() {
            self.open.push(Form::default());
        }
        let last = self.open.len() - 1;
        &mut self.open[last]
    }

    /// An anonymous individual, in the next place.
    pub(crate) fn mention(&mut self, node: &BlankNodeId) {
        let form = self.innermost();
        form.places += 1;
        form.mentions.push((form.places, node.clone()));
    }

    /// All members that follow are in the next place.
    pub(crate) fn open_set(&mut self) {
        self.innermost().places += 1;
    }

    pub(crate) fn open_member(&mut self) {
        self.open.push(Form::default());
    }

    /// Whether the member mentions no anonymous individual, so far.
    pub(crate) fn is_closed(&mut self) -> bool {
        self.innermost().mentions.is_empty()
    }

    /// The member is part of the form that it stands in.
    pub(crate) fn drop_member(&mut self) {
        self.open.pop();
    }

    /// The member has these bytes. It `is_name` if it is an individual and
    /// nothing else.
    pub(crate) fn close_member(&mut self, bytes: &[u8], is_name: bool) {
        let Some(form) = self.open.pop() else {
            return;
        };
        let node = match &form.mentions[..] {
            [(_, node)] if is_name => node.clone(),
            _ => self.helper(form, bytes),
        };
        let outer = self.innermost();
        outer.mentions.push((outer.places, node));
    }

    /// The end of the part: its statements.
    pub(crate) fn finish(mut self, bytes: &[u8]) -> Vec<Quad> {
        let mut form = self.open.pop().unwrap_or_default();
        if form.mentions.len() == 1 {
            // Nothing has to hold several statements together.
            let (place, node) = form.mentions.remove(0);
            let subject = Subject::Iri(Self::iri(&Digest::of(bytes).to_string()));
            let property = Self::property(&Digest::of(bytes), place);
            self.say(subject, property, Term::BlankNode(node));
        } else {
            self.helper(form, bytes);
        }
        self.quads
    }

    /// The end of a class expression: what stands for it, and its statements.
    pub(crate) fn finish_class(mut self, bytes: &[u8]) -> (Term, Vec<Quad>) {
        let form = self.open.pop().unwrap_or_default();
        let term = if form.mentions.is_empty() {
            Term::Iri(Self::iri(&Digest::of(bytes).to_string()))
        } else {
            Term::BlankNode(self.helper(form, bytes))
        };
        (term, self.quads)
    }

    /// Make a helper node, and say with it what the form mentions.
    fn helper(&mut self, form: Form, bytes: &[u8]) -> BlankNodeId {
        self.helpers += 1;
        let label = format!("h{}-{}", self.part, self.helpers);
        let helper = BlankNodeId::try_new(BlankNodeLabels::helper_scope(), label)
            .expect("the label has letters, digits and a hyphen");
        let digest = Digest::of(bytes);
        for (place, node) in form.mentions {
            let subject = Subject::BlankNode(helper.clone());
            self.say(
                subject,
                Self::property(&digest, place),
                Term::BlankNode(node),
            );
        }
        helper
    }

    fn say(&mut self, subject: Subject, property: Iri<String>, object: Term) {
        let triple = Triple::new(subject, property, object);
        self.quads.push(Quad::new(triple, GraphName::Default));
    }

    fn property(form: &Digest, place: u64) -> Iri<String> {
        Self::iri(&format!("{form}:{place}"))
    }

    fn iri(name: &str) -> Iri<String> {
        Iri::parse_owned(format!("urn:owl-canonical-form:{name}"))
            .expect("the name has letters, digits and colons")
    }
}
