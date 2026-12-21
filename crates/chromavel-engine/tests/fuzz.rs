//! Random command sequences through the session (SPEC-ENG-003 T-10): no
//! panic, and after every command the document validates and the selection
//! names only existing nodes, in document order; guide commands and view
//! options, and pointer input with presses on the rulers (SPEC-EDT-011
//! T-19), and page commands and switches, after which the selection is on the
//! active page, artboard commands and presses on artboard labels (SPEC-EDT-012
//! T-15), among them. Pasted content and
//! context-menu points (SPEC-EDT-008 T-9): no panic, and a failed paste
//! changes nothing and answers with one of its codes.

use chromavel_core::{
    Affine, BlendMode, Document, ExtensionMap, GroupData, GuideAxis, GuideId, NodeId, NodeKind,
    PageId, ParentRef, PropPatch, ShapeData, ShapeGeometry, Size,
};

use chromavel_engine::protocol::{
    Command, CommandOutcome, Direction, EngineError, HostReply, HostRequest, InputEvent, Job,
    Modifiers, NewNode, PasteContent, PastePlacement, PointerButton, PointerType, Query,
    QueryResult, ReorderTarget, SelectMode, Unit, ViewModelKind, ViewModelPatch, ViewOptionsPatch,
    codes,
};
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
    AddGuide(bool, Option<f64>),
    SetGuide(Target, f64),
    RemoveGuides(Vec<Target>),
    ClearGuides,
    ViewOptions(ViewOptionsPatch),
    /// Page commands and page switches (SPEC-EDT-012 T-15): the page picked by
    /// index, or the active one.
    AddPage,
    DuplicatePage(Option<Target>),
    RenamePage(Option<Target>, String),
    DeletePage(Option<Target>),
    ReorderPage(Option<Target>, u32),
    ActivatePage(Target),
    /// Artboard commands, sizes valid or not.
    AddArtboard([f64; 2]),
    GoToArtboard(Direction),
    /// Pointer input on the 800 × 600 canvas (SPEC-EDT-011 T-19).
    Pointer(Pointer),
}

/// A pointer event: a press, possibly on a ruler, a move or a release, or
/// Escape.
#[derive(Clone, Debug)]
enum Pointer {
    Down([f64; 2], Option<bool>, bool),
    Move([f64; 2], bool),
    Up([f64; 2]),
    /// A press on the label of the artboard picked by index, `Alt` held or not,
    /// and a move from there.
    Label(usize, bool, [f64; 2]),
    Escape,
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
        2 => (any::<bool>(), prop::option::of(guide_position()))
            .prop_map(|(vertical, position)| Step::AddGuide(vertical, position)),
        1 => (target(), guide_position()).prop_map(|(t, p)| Step::SetGuide(t, p)),
        1 => prop::collection::vec(target(), 0..3).prop_map(Step::RemoveGuides),
        1 => Just(Step::ClearGuides),
        2 => view_options().prop_map(Step::ViewOptions),
        2 => Just(Step::AddPage),
        1 => prop::option::of(target()).prop_map(Step::DuplicatePage),
        1 => (prop::option::of(target()), "[a-z ]{0,3}").prop_map(|(t, n)| Step::RenamePage(t, n)),
        1 => prop::option::of(target()).prop_map(Step::DeletePage),
        1 => (prop::option::of(target()), 0..5_u32).prop_map(|(t, i)| Step::ReorderPage(t, i)),
        3 => target().prop_map(Step::ActivatePage),
        2 => [artboard_side(), artboard_side()].prop_map(Step::AddArtboard),
        1 => prop_oneof![Just(Direction::Next), Just(Direction::Previous)]
            .prop_map(Step::GoToArtboard),
        8 => pointer().prop_map(Step::Pointer),
    ]
}

/// Pointer events at points on, near and off the canvas.
fn pointer() -> impl Strategy<Value = Pointer> {
    let at = (-50.0..850.0_f64, -50.0..650.0_f64).prop_map(|(x, y)| [x, y]);
    prop_oneof![
        2 => (at.clone(), prop::option::of(any::<bool>()), any::<bool>())
            .prop_map(|(at, ruler, command)| Pointer::Down(at, ruler, command)),
        4 => (at.clone(), any::<bool>()).prop_map(|(at, command)| Pointer::Move(at, command)),
        2 => at.clone().prop_map(Pointer::Up),
        2 => (0..8_usize, any::<bool>(), at)
            .prop_map(|(index, alt, to)| Pointer::Label(index, alt, to)),
        1 => Just(Pointer::Escape),
    ]
}

/// The input event of `pointer`.
fn input(pointer: &Pointer) -> InputEvent {
    let modifiers = |command| Modifiers {
        command,
        ..Modifiers::default()
    };
    match pointer {
        Pointer::Down(at, ruler, command) => InputEvent::PointerDown {
            pointer_id: 1,
            position: *at,
            button: PointerButton::Primary,
            buttons: 1,
            modifiers: modifiers(*command),
            pointer_type: PointerType::Mouse,
            pressure: None,
            ruler: ruler.map(|vertical| {
                if vertical {
                    GuideAxis::Vertical
                } else {
                    GuideAxis::Horizontal
                }
            }),
        },
        Pointer::Move(at, command) => InputEvent::PointerMove {
            pointer_id: 1,
            position: *at,
            buttons: 1,
            modifiers: modifiers(*command),
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        },
        Pointer::Up(at) => InputEvent::PointerUp {
            pointer_id: 1,
            position: *at,
            button: PointerButton::Primary,
            buttons: 0,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
        },
        Pointer::Label(..) => unreachable!("see `label_input`"),
        Pointer::Escape => InputEvent::KeyDown {
            key: "Escape".to_owned(),
            code: "Escape".to_owned(),
            modifiers: Modifiers::default(),
            repeat: false,
        },
    }
}

/// Sides of artboards, valid or not.
fn artboard_side() -> impl Strategy<Value = f64> {
    prop_oneof![
        6 => 1.0..600.0_f64,
        1 => Just(0.0),
        1 => Just(f64::NAN),
        1 => Just(16_384.0),
    ]
}

/// The press of [`Pointer::Label`] on the label it picks, if there is one, with
/// `Alt` or without, then the move.
fn label_input(session: &Session, index: usize, alt: bool, to: [f64; 2]) -> Vec<InputEvent> {
    let query = Query::GetViewModel {
        model: ViewModelKind::ArtboardLabels,
    };
    let Ok(QueryResult::ViewModel {
        patch: ViewModelPatch::ArtboardLabels { state, .. },
    }) = session.query(&query)
    else {
        return Vec::new();
    };
    if state.labels.is_empty() {
        return Vec::new();
    }
    let [x, y, width, height] = state.labels[index % state.labels.len()].zone;
    let modifiers = Modifiers {
        alt,
        ..Modifiers::default()
    };
    vec![
        InputEvent::PointerDown {
            pointer_id: 1,
            position: [x + width / 2.0, y + height / 2.0],
            button: PointerButton::Primary,
            buttons: 1,
            modifiers,
            pointer_type: PointerType::Mouse,
            pressure: None,
            ruler: None,
        },
        InputEvent::PointerMove {
            pointer_id: 1,
            position: to,
            buttons: 1,
            modifiers,
            pointer_type: PointerType::Mouse,
            pressure: None,
            coalesced: Vec::new(),
        },
    ]
}

/// Guide positions, valid or not.
fn guide_position() -> impl Strategy<Value = f64> {
    prop_oneof![
        6 => -2_000.0..2_000.0_f64,
        1 => Just(f64::NAN),
        1 => Just(f64::INFINITY),
        1 => Just(2e9),
    ]
}

/// View options, valid or not.
fn view_options() -> impl Strategy<Value = ViewOptionsPatch> {
    let unit = prop_oneof![
        Just(Unit::Px),
        Just(Unit::Mm),
        Just(Unit::Cm),
        Just(Unit::In),
        Just(Unit::Pt)
    ];
    let spacing = prop_oneof![0.01..1_000.0_f64, Just(0.0), Just(f64::NAN), Just(1e6)];
    (
        prop::option::of(any::<bool>()),
        prop::option::of(unit),
        prop::option::of(any::<bool>()),
        prop::option::of(spacing),
        prop::option::of(0..120_u32),
        prop::option::of(any::<bool>()),
    )
        .prop_map(
            |(rulers, unit, grid, grid_spacing, grid_major, guides)| ViewOptionsPatch {
                rulers,
                unit,
                grid,
                grid_spacing,
                grid_major,
                guides,
                ..ViewOptionsPatch::default()
            },
        )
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
    guides: Vec<GuideId>,
    pages: Vec<PageId>,
}

impl Script {
    fn id(&self, target: &Target) -> NodeId {
        match target {
            Target::Node(index) if !self.nodes.is_empty() => self.nodes[index % self.nodes.len()],
            Target::Node(_) | Target::Missing => NodeId::from_raw(u128::MAX),
        }
    }

    fn guide(&self, target: &Target) -> GuideId {
        match target {
            Target::Node(index) if !self.guides.is_empty() => {
                self.guides[index % self.guides.len()]
            }
            Target::Node(_) | Target::Missing => GuideId::from_raw(u128::MAX),
        }
    }

    fn page(&self, target: &Target) -> PageId {
        match target {
            Target::Node(index) if !self.pages.is_empty() => self.pages[index % self.pages.len()],
            Target::Node(_) | Target::Missing => PageId::from_raw(u128::MAX),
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
            Step::AddGuide(vertical, position) => Command::AddGuide {
                axis: if *vertical {
                    GuideAxis::Vertical
                } else {
                    GuideAxis::Horizontal
                },
                position: *position,
            },
            Step::SetGuide(t, position) => Command::SetGuide {
                id: self.guide(t),
                position: *position,
            },
            Step::RemoveGuides(t) => Command::RemoveGuides {
                ids: t.iter().map(|target| self.guide(target)).collect(),
            },
            Step::ClearGuides => Command::ClearGuides,
            Step::ViewOptions(patch) => Command::SetViewOptions { options: *patch },
            Step::AddPage => Command::AddPage {
                name: "Page".to_owned(),
                artboard_name: "Artboard".to_owned(),
            },
            Step::DuplicatePage(t) => Command::DuplicatePage {
                page: t.as_ref().map(|t| self.page(t)),
                name: "Copy".to_owned(),
            },
            Step::RenamePage(t, name) => Command::RenamePage {
                page: t.as_ref().map(|t| self.page(t)),
                name: name.clone(),
            },
            Step::DeletePage(t) => Command::DeletePage {
                page: t.as_ref().map(|t| self.page(t)),
            },
            Step::ReorderPage(t, index) => Command::ReorderPage {
                page: t.as_ref().map(|t| self.page(t)),
                index: *index,
            },
            Step::ActivatePage(t) => Command::SetActivePage { page: self.page(t) },
            Step::AddArtboard(size) => Command::AddArtboard {
                name: "Artboard".to_owned(),
                size: *size,
            },
            Step::GoToArtboard(direction) => Command::GoToArtboard {
                direction: *direction,
            },
            Step::Pointer(_) => unreachable!("input is not a command"),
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
        session
            .dispatch(Command::SetCanvasSize {
                size: [800.0, 600.0],
                device_pixel_ratio: 1.0,
                pixel_size: [800, 600],
            })
            .unwrap();
        let mut time = 0.0;
        for step in &steps {
            if let Step::Pointer(pointer) = step {
                time += 16.0;
                let events = match pointer {
                    Pointer::Label(index, alt, to) => label_input(&session, *index, *alt, *to),
                    other => vec![input(other)],
                };
                for event in events {
                    session.handle_input_at(event, Some(time));
                }
            } else {
            let doc = session.document().unwrap();
            let guides = doc.page(session.active_page().unwrap()).unwrap().guides().iter().map(chromavel_core::Guide::id).collect();
            let script = Script { nodes: nodes(doc), guides, pages: doc.pages().to_vec() };
            let command = script.command(step);
            let _ = session.dispatch(command);
            }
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
            let active = session.active_page();
            prop_assert!(active.is_some_and(|page| doc.page(page).is_some()), "no active page");
            prop_assert!(
                session.selection().iter().all(|&id| doc.page_of(id) == active),
                "selection off the active page"
            );
            session.drain_events();
        }
    }
}

/// SPEC-EDT-008 T-9: what `Paste` is given.
#[derive(Clone, Debug)]
enum Pasted {
    Bytes(Vec<u8>),
    /// A valid fragment with bytes replaced, removed or inserted.
    Mutated(Vec<(usize, u8, u8)>),
    Text(String),
}

fn pasted() -> impl Strategy<Value = Pasted> {
    prop_oneof![
        prop::collection::vec(any::<u8>(), 0..256).prop_map(Pasted::Bytes),
        prop::collection::vec((any::<usize>(), 0..3_u8, any::<u8>()), 1..8)
            .prop_map(Pasted::Mutated),
        any::<String>().prop_map(Pasted::Text),
    ]
}

fn coordinate() -> impl Strategy<Value = f64> {
    prop_oneof![
        4 => -5000.0..5000.0_f64,
        1 => Just(f64::NAN),
        1 => Just(f64::INFINITY),
        1 => Just(f64::NEG_INFINITY),
        1 => any::<f64>(),
    ]
}

fn placement() -> impl Strategy<Value = PastePlacement> {
    prop_oneof![
        Just(PastePlacement::Auto),
        Just(PastePlacement::InPlace),
        (coordinate(), coordinate()).prop_map(|(x, y)| PastePlacement::At { canvas: [x, y] }),
    ]
}

/// A document with a rotated shape in a group, and the fragment of both.
#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup: a failure fails the test"
)]
fn clipboard_session() -> (Session, Vec<u8>) {
    let mut session = Session::new(Default::default(), Box::new(SequentialHost::new()));
    let artboard = session.dispatch(new_document()).unwrap().created[0];
    let insert = |session: &mut Session, angle: f64| {
        session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Shape".to_owned(),
                    transform: (Affine::translate((40.0, 30.0)) * Affine::rotate(angle))
                        .as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible: true,
                    locked: false,
                    kind: NodeKind::Shape(ShapeData::new(
                        ShapeGeometry::Ellipse,
                        Size::new(20.0, 20.0),
                    )),
                    extensions: ExtensionMap::new(),
                },
                parent: ParentRef::Node(artboard),
                index: None,
            })
            .unwrap()
            .created[0]
    };
    let a = insert(&mut session, 0.4);
    let b = insert(&mut session, 0.0);
    let group = session
        .dispatch(Command::Group {
            ids: Some(vec![a]),
            name: "Group".to_owned(),
        })
        .unwrap()
        .created[0];
    session
        .dispatch(Command::Select {
            ids: vec![group, b],
            mode: SelectMode::Replace,
        })
        .unwrap();
    let Ok(QueryResult::Fragment { bytes, .. }) = session.query(&Query::SerializeSelection) else {
        panic!("no fragment");
    };
    (session, bytes)
}

fn mutate(mut bytes: Vec<u8>, edits: &[(usize, u8, u8)]) -> Vec<u8> {
    for &(at, kind, value) in edits {
        let at = at % (bytes.len() + 1);
        match kind {
            0 if at < bytes.len() => bytes[at] = value,
            1 if at < bytes.len() => {
                bytes.remove(at);
            }
            _ => bytes.insert(at, value),
        }
    }
    bytes
}

/// The codes of `Paste`, the bridge's for a canvas point that is not finite
/// (which JSON cannot carry), and the op's for a placement outside the
/// coordinate range.
const PASTE_CODES: [&str; 10] = [
    codes::MALFORMED_MESSAGE,
    "op.invalid_value",
    codes::READ_ONLY,
    codes::NO_DOCUMENT,
    codes::CLIPBOARD_TOO_LARGE,
    codes::CLIPBOARD_UNREADABLE,
    codes::CLIPBOARD_TOO_NEW,
    codes::CLIPBOARD_EMPTY,
    codes::CLIPBOARD_ASSETS_MISSING,
    codes::TEXT_TOO_LONG,
];

/// Submits `content`; a paste that waits for its asset check is answered
/// with no asset present.
fn submit_paste(
    session: &mut Session,
    content: PasteContent,
    placement: PastePlacement,
) -> Result<CommandOutcome, EngineError> {
    let command = Command::Paste { content, placement };
    if let Some(answer) = session.submit(1, command) {
        return answer;
    }
    for (request, host) in session.take_host_requests() {
        if let HostRequest::Job {
            job: Job::CheckAssets { .. },
        } = host
        {
            session.host_reply(
                request,
                HostReply::AssetsChecked {
                    present: Vec::new(),
                },
            );
        }
    }
    session.take_completed().remove(0).1
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn t9_paste_and_context_targets_never_panic(
        input in pasted(),
        placement in placement(),
        point in prop::option::of((coordinate(), coordinate())),
    ) {
        let (mut session, valid) = clipboard_session();
        let before = session.document().unwrap().clone();
        let content = match input {
            Pasted::Bytes(bytes) => PasteContent::Fragment { bytes },
            Pasted::Mutated(edits) => PasteContent::Fragment { bytes: mutate(valid, &edits) },
            Pasted::Text(text) => PasteContent::Text { text },
        };
        match submit_paste(&mut session, content, placement) {
            Ok(_) => prop_assert!(session.document().unwrap().validate().is_ok()),
            Err(error) => {
                prop_assert!(PASTE_CODES.contains(&error.code.as_str()), "{}", error.code);
                prop_assert!(session.document().unwrap() == &before, "changed on failure");
            }
        }
        let canvas = point.map(|(x, y)| [x, y]);
        let _ = session.query(&Query::GetContextTarget { canvas });
    }
}

/// SPEC-EDT-009 T-4 (TR-6): the project job functions on stored documents
/// that the user or another build damaged: `document.json` bytes of a new
/// design and of the version 1 fixture, mutated. No panic; a failure is one
/// of the `format.*` codes.
#[allow(clippy::expect_used, reason = "test fixture: a failure fails the test")]
fn project_corpus() -> &'static [Vec<u8>] {
    static CORPUS: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    CORPUS.get_or_init(|| {
        let fixture: &[u8] =
            include_bytes!("../../../tests/fixtures/format/v1/all-kinds.chromavel");
        let project = chromavel_engine::io::read_project(
            std::io::Cursor::new(fixture),
            &chromavel_engine::io::Limits::default(),
        )
        .expect("the fixture opens");
        let params = chromavel_engine::protocol::NewDocumentParams {
            name: "Poster".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1080.0, 1080.0],
            background: None,
        };
        vec![
            chromavel_engine::jobs::new_document(&params, Box::new(SequentialHost::new()))
                .expect("made"),
            chromavel_engine::io::document_to_json(&project.document).expect("encodes"),
        ]
    })
}

struct FarIds(u128);

impl chromavel_core::IdGenerator for FarIds {
    fn next_id(&mut self) -> u128 {
        self.0 += 1;
        self.0
    }
}

fn format_code(error: &EngineError) -> bool {
    error.code.starts_with("format.")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn t4_project_jobs_never_panic_on_damaged_documents(
        index in 0..2usize,
        edits in proptest::collection::vec((any::<usize>(), any::<u8>(), 0..3u8), 1..6),
        new_id in any::<bool>(),
    ) {
        let mut bytes = project_corpus()[index].clone();
        for (at, value, kind) in edits {
            if bytes.is_empty() {
                break;
            }
            let i = at % bytes.len();
            match kind {
                0 => bytes[i] ^= value | 1,
                1 => bytes.truncate(i),
                _ => bytes.insert(i, value),
            }
        }
        if let Err(error) = chromavel_engine::jobs::document_summary(&bytes, 1) {
            prop_assert!(format_code(&error), "{}", error.code);
        }
        let params = chromavel_engine::protocol::RewriteParams {
            name: Some("Renamed".to_owned()),
            new_id,
        };
        match chromavel_engine::jobs::rewrite_document(&bytes, 1, &params, &mut FarIds(1 << 100)) {
            Ok(rewritten) => {
                let summary = chromavel_engine::jobs::document_summary(&rewritten, 1);
                prop_assert!(summary.is_ok(), "a rewritten document reads back");
            }
            Err(error) => prop_assert!(format_code(&error), "{}", error.code),
        }
    }
}
