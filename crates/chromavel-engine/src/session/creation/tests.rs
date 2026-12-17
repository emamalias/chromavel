//! SPEC-EDT-004 T-1: the target and order of new nodes, and the placement in
//! a rotated artboard (FR-2 – FR-4).

use chromavel_core::{
    Affine, ArtboardData, BlendMode, ExtensionMap, NodeId, NodeKind, PageId, ParentRef, Point,
    ShapeGeometry, Size,
};

use super::*;
use crate::protocol::{Command, NewNode, SessionConfig};
use crate::session::{SequentialHost, Session};

struct Fixture {
    session: Session,
    page: PageId,
    /// 1000 × 1000 at the origin, from `NewDocument`.
    artboard: NodeId,
}

fn fixture() -> Fixture {
    let mut session = Session::new(SessionConfig::default(), Box::new(SequentialHost::new()));
    let artboard = session
        .dispatch(Command::NewDocument {
            name: "Creation".to_owned(),
            page_name: "Page 1".to_owned(),
            artboard_name: "Artboard".to_owned(),
            artboard_size: [1000.0, 1000.0],
            background: None,
        })
        .unwrap()
        .created[0];
    let page = session.document().unwrap().pages()[0];
    Fixture {
        session,
        page,
        artboard,
    }
}

impl Fixture {
    fn insert(
        &mut self,
        parent: ParentRef,
        kind: NodeKind,
        transform: Affine,
        (visible, locked): (bool, bool),
    ) -> NodeId {
        self.session
            .dispatch(Command::InsertNode {
                node: NewNode {
                    name: "Node".to_owned(),
                    transform: transform.as_coeffs(),
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    visible,
                    locked,
                    kind,
                    extensions: ExtensionMap::new(),
                },
                parent,
                index: None,
            })
            .unwrap()
            .created[0]
    }

    fn artboard(&mut self, x: f64, size: f64, flags: (bool, bool)) -> NodeId {
        let kind = NodeKind::Artboard(ArtboardData::new(Size::new(size, size)));
        self.insert(
            ParentRef::Page(self.page),
            kind,
            Affine::translate((x, 0.0)),
            flags,
        )
    }

    fn shape(&mut self, parent: ParentRef) -> NodeId {
        let kind = NodeKind::Shape(default_shape(ShapeGeometry::Ellipse, Size::new(10.0, 10.0)));
        self.insert(parent, kind, Affine::IDENTITY, (true, false))
    }

    fn target(&self, at: (f64, f64), selection: &[NodeId]) -> (ParentRef, usize) {
        target(
            self.session.document().unwrap(),
            self.page,
            Point::new(at.0, at.1),
            selection,
        )
    }
}

#[test]
fn t1_the_target_is_the_frontmost_visible_unlocked_artboard_under_the_point() {
    let mut f = fixture();
    let page = ParentRef::Page(f.page);
    let main = ParentRef::Node(f.artboard);
    // Outside every artboard: the page, at its top.
    assert_eq!(f.target((1500.0, 50.0), &[]), (page, 1));
    assert_eq!(f.target((50.0, 50.0), &[]), (main, 0));
    // Edges belong to the artboard.
    assert_eq!(f.target((1000.0, 1000.0), &[]).0, main);
    // An overlapping artboard in front wins where it covers the point.
    let front = f.artboard(500.0, 1000.0, (true, false));
    assert_eq!(f.target((700.0, 50.0), &[]).0, ParentRef::Node(front));
    assert_eq!(f.target((100.0, 50.0), &[]).0, main);
    // Hidden and locked artboards in front are not targets: the one behind is.
    let _hidden = f.artboard(600.0, 1000.0, (false, false));
    let _locked = f.artboard(600.0, 1000.0, (true, true));
    assert_eq!(f.target((700.0, 50.0), &[]).0, ParentRef::Node(front));
    // Only the hidden and locked ones cover this point: the page.
    assert_eq!(f.target((1550.0, 50.0), &[]), (page, 4));
}

#[test]
fn t1_new_nodes_go_above_the_frontmost_selected_child_of_the_target() {
    let mut f = fixture();
    let main = ParentRef::Node(f.artboard);
    let a = f.shape(main);
    let b = f.shape(main);
    let _c = f.shape(main);
    assert_eq!(f.target((50.0, 50.0), &[]), (main, 3));
    assert_eq!(f.target((50.0, 50.0), &[a]), (main, 1));
    assert_eq!(f.target((50.0, 50.0), &[a, b]), (main, 2));
    // A selected node of another parent does not count.
    let elsewhere = f.shape(ParentRef::Page(f.page));
    assert_eq!(f.target((50.0, 50.0), &[elsewhere]), (main, 3));
    assert_eq!(f.target((50.0, 50.0), &[elsewhere, a]), (main, 1));
}

#[test]
fn t1_a_box_drawn_into_a_rotated_artboard_is_upright_on_the_page() {
    let mut f = fixture();
    let placement = Affine::translate((2000.0, 0.0)) * Affine::rotate(0.5);
    let rotated = f.insert(
        ParentRef::Page(f.page),
        NodeKind::Artboard(ArtboardData::new(Size::new(400.0, 400.0))),
        placement,
        (true, false),
    );
    let at = placement * Point::new(100.0, 100.0);
    let (parent, index) = f.target((at.x, at.y), &[]);
    assert_eq!((parent, index), (ParentRef::Node(rotated), 0));
    let frame = Affine::translate((at.x, at.y));
    let doc = f.session.document().unwrap();
    let local = local_transform(doc, parent, frame);
    let on_page = doc.local_to_page(rotated).unwrap() * local;
    for (x, y) in on_page.as_coeffs().into_iter().zip(frame.as_coeffs()) {
        assert!((x - y).abs() < 1e-9, "{on_page:?} != {frame:?}");
    }
}

#[test]
fn defaults_follow_fr_16_and_fr_19() {
    let rect = default_shape(
        ShapeGeometry::Rectangle {
            corner_radii: [0.0; 4],
        },
        Size::new(5.0, 5.0),
    );
    assert!(rect.fill().is_some() && rect.stroke().is_none());
    let line = default_shape(ShapeGeometry::Line, Size::new(5.0, 0.0));
    assert!(line.fill().is_none());
    assert!((line.stroke().unwrap().width() - 1.0).abs() < f64::EPSILON);
    let text = default_text(chromavel_core::TextBoxMode::AutoWidth);
    assert_eq!(text.content(), "", "edited at once (SPEC-TYP-002 FR-6)");
    assert_eq!(text.style().family(), "Inter");
}
