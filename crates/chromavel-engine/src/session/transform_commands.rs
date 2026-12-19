//! The transform commands of SPEC-EDT-002 FR-30: `MoveBy`, `ResizeTo`,
//! `ResizeBy`, `RotateBy`, `Flip` and `SetTransform`. Each builds the gesture
//! `G` and takes its ops from [`Plan::ops`], as the pointer and keys do.

use chromavel_core::{Affine, Label, NodeId, Point, Size, Vec2};

use super::registry::{
    CommandKind, CommandResolver, Registry, Resolution, ResolveContext, wrong_command,
};
use super::resolvers::{LABELS, counted};
use super::transform::{self, OrientedBox, Plan};
use crate::protocol::{BoxAnchor, Command, EngineError, FlipAxis, Severity, codes};

/// Registers the transform commands.
pub(super) fn register(registry: &mut Registry) {
    registry.register(CommandKind::MoveBy, Box::new(Transform));
    registry.register(CommandKind::ResizeTo, Box::new(Transform));
    registry.register(CommandKind::ResizeBy, Box::new(Transform));
    registry.register(CommandKind::RotateBy, Box::new(Transform));
    registry.register(CommandKind::Flip, Box::new(Transform));
    registry.register(CommandKind::SetTransform, Box::new(SetTransform));
}

const MOVE: usize = 9;
const RESIZE: usize = 10;
const ROTATE: usize = 11;
const FLIP: usize = 12;

fn invalid() -> EngineError {
    EngineError::new(codes::SELECTION_INVALID, Severity::Error)
}

fn finite(values: &[f64]) -> Result<(), EngineError> {
    if values.iter().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(invalid())
    }
}

fn positive(size: [f64; 2]) -> Result<Size, EngineError> {
    finite(&size)?;
    if size[0] > 0.0 && size[1] > 0.0 {
        Ok(Size::new(size[0], size[1]))
    } else {
        Err(invalid())
    }
}

/// The transformable nodes of the selection (FR-33) and their box.
/// `selection.empty` with nothing selected; `selection.locked` when no
/// selected node can transform.
fn targets(cx: &ResolveContext<'_>) -> Result<(Vec<NodeId>, Option<OrientedBox>), EngineError> {
    if cx.selection.is_empty() {
        return Err(EngineError::new(codes::SELECTION_EMPTY, Severity::Info));
    }
    let ids = transform::transformable(cx.document, cx.selection);
    if ids.is_empty() {
        return Err(EngineError::new(codes::SELECTION_LOCKED, Severity::Warning));
    }
    let bounds = transform::selection_box(cx.document, &ids, cx.text);
    Ok((ids, bounds))
}

/// One transaction of `gesture` applied to `ids`.
fn resolution(
    cx: &ResolveContext<'_>,
    ids: &[NodeId],
    gesture: Affine,
    label: Label,
) -> Resolution {
    let plan = Plan::new(cx.document, ids, cx.text);
    Resolution {
        ops: plan.ops(transform::snap(gesture)),
        label,
        selection: None,
        created: Vec::new(),
    }
}

/// A command that changes nothing.
fn unchanged(label: &str, count: usize) -> Resolution {
    Resolution {
        ops: Vec::new(),
        label: counted(label, count),
        selection: None,
        created: Vec::new(),
    }
}

/// The factor scaling an extent `from` to `to`; 1 along an axis with no
/// extent, which cannot scale.
fn factor(to: f64, from: f64) -> f64 {
    if from > 0.0 { to / from } else { 1.0 }
}

/// The gesture scaling `bounds` by `(sx, sy)` about `anchor`.
fn scale(bounds: &OrientedBox, anchor: Option<BoxAnchor>, sx: f64, sy: f64) -> Affine {
    let [ux, uy] = anchor.unwrap_or_default().unit();
    let at = Point::new(ux * bounds.size.width, uy * bounds.size.height);
    transform::scale_about(bounds, at, sx, sy)
}

/// Checks a command's values before the selection, so that a bad value is
/// reported whatever is selected.
fn check(command: &Command) -> Result<(), EngineError> {
    match command {
        Command::MoveBy { delta } => finite(delta),
        Command::ResizeTo { size, .. } => positive(*size).map(|_| ()),
        // Zero, subnormal and non-finite factors.
        Command::ResizeBy { scale, .. } => {
            if scale.iter().all(|factor| factor.is_normal()) {
                Ok(())
            } else {
                Err(invalid())
            }
        }
        Command::RotateBy { angle, center } => {
            finite(&[*angle])?;
            finite(center.as_ref().map_or(&[][..], |center| &center[..]))
        }
        Command::Flip { .. } => Ok(()),
        _ => Err(wrong_command()),
    }
}

/// `MoveBy`, `ResizeTo`, `ResizeBy`, `RotateBy` and `Flip` on the selection.
struct Transform;

impl CommandResolver for Transform {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        check(command)?;
        let (ids, bounds) = targets(cx)?;
        let count = ids.len();
        let (gesture, label) = match command {
            Command::MoveBy { delta } => (
                Affine::translate(Vec2::new(delta[0], delta[1])),
                LABELS[MOVE],
            ),
            Command::RotateBy { angle, center } => {
                let Some(center) = center
                    .map(|[x, y]| Point::new(x, y))
                    .or_else(|| bounds.map(|bounds| bounds.center()))
                else {
                    return Ok(unchanged(LABELS[ROTATE], count));
                };
                (
                    Affine::rotate_about(angle.to_radians(), center),
                    LABELS[ROTATE],
                )
            }
            _ => {
                // Resizing and flipping need the box; nothing with bounds
                // (such as an empty group) cannot change.
                let label = if matches!(command, Command::Flip { .. }) {
                    LABELS[FLIP]
                } else {
                    LABELS[RESIZE]
                };
                let Some(bounds) = bounds else {
                    return Ok(unchanged(label, count));
                };
                let gesture = match command {
                    Command::ResizeTo { size, anchor } => scale(
                        &bounds,
                        *anchor,
                        factor(size[0], bounds.size.width),
                        factor(size[1], bounds.size.height),
                    ),
                    Command::ResizeBy { scale: by, anchor } => {
                        scale(&bounds, *anchor, by[0], by[1])
                    }
                    Command::Flip { axis } => {
                        let center = bounds.center().to_vec2();
                        let mirror = match axis {
                            FlipAxis::Horizontal => Affine::FLIP_X,
                            FlipAxis::Vertical => Affine::FLIP_Y,
                        };
                        Affine::translate(center) * mirror * Affine::translate(-center)
                    }
                    _ => return Err(wrong_command()),
                };
                (gesture, label)
            }
        };
        Ok(resolution(cx, &ids, gesture, counted(label, count)))
    }
}

/// `SetTransform`: one node's box turned about its center, resized from its
/// top left corner, then moved.
struct SetTransform;

impl CommandResolver for SetTransform {
    fn resolve(
        &self,
        cx: &mut ResolveContext<'_>,
        command: &Command,
    ) -> Result<Resolution, EngineError> {
        let Command::SetTransform {
            id,
            position,
            size,
            rotation,
        } = command
        else {
            return Err(wrong_command());
        };
        finite(position.as_ref().map_or(&[][..], |position| &position[..]))?;
        finite(rotation.as_slice())?;
        let size = size.map(positive).transpose()?;
        let doc = cx.document;
        if doc.node(*id).is_none() {
            return Err(invalid());
        }
        let ids = transform::transformable(doc, &[*id]);
        if ids.is_empty() {
            return Err(EngineError::new(codes::SELECTION_LOCKED, Severity::Warning));
        }
        let (ops, label) = set_transform(
            doc,
            cx.text,
            &ids,
            position.map(|[x, y]| Point::new(x, y)),
            size,
            *rotation,
        );
        Ok(Resolution {
            ops,
            label: counted(label, 1),
            selection: None,
            created: Vec::new(),
        })
    }
}

/// The ops and label of `SetTransform` on the transformable node `ids[0]`:
/// its box turned about its center to `rotation` degrees, resized from its top
/// left corner to `size` (an axis without extent keeps it), then moved so
/// that the corner is at the page point `position`. Shared with the layout
/// parameters of the properties panel (SPEC-EDT-006 FR-12).
pub(super) fn set_transform(
    doc: &chromavel_core::Document,
    text: &dyn chromavel_core::TextExtents,
    ids: &[NodeId],
    position: Option<Point>,
    size: Option<Size>,
    rotation: Option<f64>,
) -> (Vec<chromavel_core::Op>, &'static str) {
    let Some(mut bounds) = ids
        .first()
        .and_then(|&id| transform::node_box(doc, id, text))
    else {
        return (Vec::new(), LABELS[MOVE]);
    };
    let mut gesture = Affine::IDENTITY;
    let mut label = LABELS[MOVE];
    if let Some(degrees) = rotation {
        let turn = Affine::rotate_about(degrees.to_radians() - bounds.rotation(), bounds.center());
        bounds.frame = turn * bounds.frame;
        gesture = turn * gesture;
        label = LABELS[ROTATE];
    }
    if let Some(size) = size {
        gesture = transform::scale_about(
            &bounds,
            Point::ORIGIN,
            factor(size.width, bounds.size.width),
            factor(size.height, bounds.size.height),
        ) * gesture;
        if rotation.is_none() {
            label = LABELS[RESIZE];
        }
    }
    if let Some(point) = position {
        // Resizing keeps the top left corner, so the box starts there.
        let corner = bounds.at(Point::ORIGIN);
        gesture = Affine::translate(point - corner) * gesture;
    }
    let plan = Plan::new(doc, ids, text);
    (plan.ops(transform::snap(gesture)), label)
}

#[cfg(test)]
mod tests;
