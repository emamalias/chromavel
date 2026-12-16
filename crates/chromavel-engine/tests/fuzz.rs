//! Random command sequences through the session (SPEC-ENG-003 T-10): no
//! panic, and after every command the document validates and the selection
//! names only existing nodes, in document order.

use chromavel_core::{
    Affine, BlendMode, Document, ExtensionMap, GroupData, NodeId, NodeKind, ParentRef, PropPatch,
    ShapeData, ShapeGeometry, Size,
};
use chromavel_engine::protocol::{Command, NewNode, ReorderTarget, SelectMode};
use chromavel_engine::session::{SequentialHost, Session};
use proptest::prelude::*;

/// A node picked by index among the document's nodes, or an ID that does
/// not exist.
#[derive(Clone, Debug)]
enum Target {
    Node(usize),
    Missing,
}

#[derive(Clone, Debug)]
enum Step {
    NewDocument,
    Insert {
        parent: Target,
        group: bool,
        index: Option<u32>,
    },
    Delete(Option<Vec<Target>>),
    SetProps(Option<Vec<Target>>, Patch),
    Reorder(Option<Vec<Target>>, To),
    Group(Option<Vec<Target>>),
    Ungroup(Option<Vec<Target>>),
    Duplicate(Option<Vec<Target>>),
    Select(Vec<Target>, SelectMode),
    Undo,
    Redo,
    Begin(u32),
    Update(u32, Option<Vec<Target>>, Patch),
    Commit(u32),
    Cancel(u32),
}

#[derive(Clone, Debug)]
enum To {
    Into(Target, u32),
    Forward,
    Backward,
    Front,
    Back,
}

/// Property values, valid or not.
#[derive(Clone, Debug)]
struct Patch {
    opacity: Option<f32>,
    name: Option<String>,
    translate: Option<(f64, f64)>,
    visible: Option<bool>,
}

fn target() -> impl Strategy<Value = Target> {
    prop_oneof![9 => (0..64_usize).prop_map(Target::Node), 1 => Just(Target::Missing)]
}

fn targets() -> impl Strategy<Value = Option<Vec<Target>>> {
    prop::option::of(prop::collection::vec(target(), 0..4))
}

fn patch() -> impl Strategy<Value = Patch> {
    let opacity = prop_oneof![
        Just(f32::NAN),
        Just(-1.0_f32),
        Just(2.0_f32),
        (0_u8..=10).prop_map(|v| f32::from(v) / 10.0),
    ];
    let translate = prop_oneof![
        Just((f64::INFINITY, 0.0)),
        (-1000.0..1000.0_f64, -1000.0..1000.0_f64),
    ];
    (
        prop::option::of(opacity),
        prop::option::of("[a-z ]{0,8}"),
        prop::option::of(translate),
        prop::option::of(any::<bool>()),
    )
        .prop_map(|(opacity, name, translate, visible)| Patch {
            opacity,
            name,
            translate,
            visible,
        })
}

fn to() -> impl Strategy<Value = To> {
    prop_oneof![
        (target(), 0..5_u32).prop_map(|(t, i)| To::Into(t, i)),
        Just(To::Forward),
        Just(To::Backward),
        Just(To::Front),
        Just(To::Back),
    ]
}

fn mode() -> impl Strategy<Value = SelectMode> {
    prop_oneof![
        Just(SelectMode::Replace),
        Just(SelectMode::Add),
        Just(SelectMode::Toggle),
        Just(SelectMode::Remove),
    ]
}

fn step() -> impl Strategy<Value = Step> {
    let interaction = 0..3_u32;
    prop_oneof![
        1 => Just(Step::NewDocument),
        6 => (target(), any::<bool>(), prop::option::of(0..5_u32))
            .prop_map(|(parent, group, index)| Step::Insert { parent, group, index }),
        2 => targets().prop_map(Step::Delete),
        3 => (targets(), patch()).prop_map(|(t, p)| Step::SetProps(t, p)),
        2 => (targets(), to()).prop_map(|(t, to)| Step::Reorder(t, to)),
        2 => targets().prop_map(Step::Group),
        1 => targets().prop_map(Step::Ungroup),
        2 => targets().prop_map(Step::Duplicate),
        3 => (prop::collection::vec(target(), 0..4), mode()).prop_map(|(t, m)| Step::Select(t, m)),
        2 => Just(Step::Undo),
        2 => Just(Step::Redo),
        1 => interaction.clone().prop_map(Step::Begin),
        2 => (interaction.clone(), targets(), patch()).prop_map(|(i, t, p)| Step::Update(i, t, p)),
        1 => interaction.clone().prop_map(Step::Commit),
        1 => interaction.prop_map(Step::Cancel),
    ]
}

/// Every node of the document, pages in order, each subtree in pre-order.
fn nodes(doc: &Document) -> Vec<NodeId> {
    let mut all = Vec::new();
    for &page in doc.pages() {
        for &root in doc.children(ParentRef::Page(page)) {
            all.push(root);
            all.extend(doc.descendants(root));
        }
    }
    all
}

fn new_document() -> Command {
    Command::NewDocument {
        name: "Fuzz".to_owned(),
        page_name: "Page".to_owned(),
        artboard_name: "Artboard".to_owned(),
        artboard_size: [500.0, 500.0],
        background: None,
    }
}

struct Script {
    nodes: Vec<NodeId>,
}

impl Script {
    fn id(&self, target: &Target) -> NodeId {
        match target {
            Target::Node(index) if !self.nodes.is_empty() => self.nodes[index % self.nodes.len()],
            Target::Node(_) | Target::Missing => NodeId::from_raw(u128::MAX),
        }
    }

    fn ids(&self, targets: &[Target]) -> Vec<NodeId> {
        targets.iter().map(|target| self.id(target)).collect()
    }

    fn some(&self, targets: Option<&Vec<Target>>) -> Option<Vec<NodeId>> {
        targets.map(|targets| self.ids(targets))
    }

    fn patch(patch: &Patch) -> PropPatch {
        let mut out = PropPatch::default();
        out.common.opacity = patch.opacity;
        out.common.name.clone_from(&patch.name);
        out.common.transform = patch.translate.map(|(x, y)| Affine::translate((x, y)));
        out.common.visible = patch.visible;
        out
    }

    fn command(&self, step: &Step) -> Command {
        match step {
            Step::NewDocument => new_document(),
            Step::Insert {
                parent,
                group,
                index,
            } => Command::InsertNode {
                node: NewNode {
                    name: if *group { "Group" } else { "Shape" }.to_owned(),
                    transform: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: if *group {
                        NodeKind::Group(GroupData::default())
                    } else {
                        NodeKind::Shape(ShapeData::new(
                            ShapeGeometry::Ellipse,
                            Size::new(20.0, 20.0),
                        ))
                    },
                    extensions: ExtensionMap::new(),
                },
                parent: ParentRef::Node(self.id(parent)),
                index: *index,
            },
            Step::Delete(t) => Command::DeleteNodes {
                ids: self.some(t.as_ref()),
            },
            Step::SetProps(t, p) => Command::SetProps {
                ids: self.some(t.as_ref()),
                patch: Self::patch(p),
            },
            Step::Reorder(t, to) => Command::Reorder {
                ids: self.some(t.as_ref()),
                to: match to {
                    To::Into(parent, index) => ReorderTarget::Into {
                        parent: ParentRef::Node(self.id(parent)),
                        index: *index,
                    },
                    To::Forward => ReorderTarget::Forward,
                    To::Backward => ReorderTarget::Backward,
                    To::Front => ReorderTarget::Front,
                    To::Back => ReorderTarget::Back,
                },
            },
            Step::Group(t) => Command::Group {
                ids: self.some(t.as_ref()),
                name: "Group".to_owned(),
            },
            Step::Ungroup(t) => Command::Ungroup {
                ids: self.some(t.as_ref()),
            },
            Step::Duplicate(t) => Command::Duplicate {
                ids: self.some(t.as_ref()),
            },
            Step::Select(t, mode) => Command::Select {
                ids: self.ids(t),
                mode: *mode,
            },
            Step::Undo => Command::Undo,
            Step::Redo => Command::Redo,
            Step::Begin(i) => Command::BeginInteraction { interaction: *i },
            Step::Update(i, t, p) => Command::UpdateInteraction {
                interaction: *i,
                ids: self.some(t.as_ref()),
                patch: Self::patch(p),
            },
            Step::Commit(i) => Command::CommitInteraction { interaction: *i },
            Step::Cancel(i) => Command::CancelInteraction { interaction: *i },
        }
    }
}

fn cases() -> u32 {
    std::env::var("CHROMAVEL_PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(256)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn t10_random_command_sequences_keep_the_document_valid(
        steps in prop::collection::vec(step(), 1..60),
    ) {
        let mut session = Session::new(Default::default(), Box::new(SequentialHost::new()));
        session.dispatch(new_document()).unwrap();
        for step in &steps {
            let script = Script { nodes: nodes(session.document().unwrap()) };
            let command = script.command(step);
            let _ = session.dispatch(command);
            let doc = session.document().unwrap();
            prop_assert!(doc.validate().is_ok(), "{step:?}: {:?}", doc.validate());
            let order = nodes(doc);
            let positions: Option<Vec<usize>> = session
                .selection()
                .iter()
                .map(|id| order.iter().position(|node| node == id))
                .collect();
            let positions = positions.unwrap_or_default();
            prop_assert_eq!(positions.len(), session.selection().len(), "selection names a missing node");
            prop_assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "selection out of document order");
            session.drain_events();
        }
    }
}
