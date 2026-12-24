//! The one place that asks `taffy`: a layout's parts as the tree it reads, which goes as this returns.

use super::Lays;
use super::part::{Inside, Part, Room};
use super::places::{Place, Places};
use native_toolkit::{Laid, Rect};
use std::rc::Rc;
use taffy::{AvailableSpace, NodeId, Size, TaffyTree, compute_leaf_layout};

/// How far a text's place may be narrower than the text before its lines are broken anew: what rounding takes.
const SLACK: f32 = 1.0;

/// What a node holds besides its style.
struct Held<'a, K, C> {
    key: Option<K>,
    what: &'static str,
    is_hidden: bool,
    inside: Inside<'a, K, C>,
    /// How large it said that it is, for each room it was asked for. The rules ask for the same again and again.
    sizes: Vec<(Room, (f32, f32))>,
    /// A text as it was laid out for each of those.
    laid: Vec<Rc<Laid>>,
}

type Tree<'a, K, C> = TaffyTree<Held<'a, K, C>>;

/// Finds the place of every part.
pub(super) fn lay<K: Clone, C: Lays>(root: Part<'_, K, C>, with: &mut C) -> Places<K> {
    let mut places = Places { all: Vec::new() };
    let mut tree = TaffyTree::new();
    let room = Size {
        width: AvailableSpace::MaxContent,
        height: AvailableSpace::MaxContent,
    };
    let laid = grow(&mut tree, root, false).and_then(|root| {
        tree.compute_layout_with_measure(root, room, |inputs, _, held, style| {
            compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, room| held.map_or(Size::ZERO, |held| held.measure(with, known, room)),
            )
        })?;
        gather(&tree, root, (0.0, 0.0, 0), with, &mut places)
    });
    debug_assert!(laid.is_ok(), "each node asked for is in the tree: {laid:?}");
    places
}

/// Puts a part in the tree, and all that is in it.
fn grow<'a, K: Clone, C>(
    tree: &mut Tree<'a, K, C>,
    part: Part<'a, K, C>,
    is_hidden: bool,
) -> taffy::TaffyResult<NodeId> {
    let is_hidden = part.is_hidden || is_hidden;
    let (within, inside) = match part.inside {
        Inside::Parts(parts) => (parts, Inside::Parts(Vec::new())),
        inside => (Vec::new(), inside),
    };
    let node = tree.new_leaf_with_context(
        part.style,
        Held {
            key: part.key,
            what: part.what,
            is_hidden,
            inside,
            sizes: Vec::new(),
            laid: Vec::new(),
        },
    )?;
    for part in within {
        let child = grow(tree, part, is_hidden)?;
        tree.add_child(node, child)?;
    }
    Ok(node)
}

/// Takes in a node and all in it, from the corner of the one around it and as deep as it lies.
fn gather<K: Clone, C: Lays>(
    tree: &Tree<'_, K, C>,
    node: NodeId,
    (left, top, depth): (f32, f32, usize),
    with: &mut C,
    places: &mut Places<K>,
) -> taffy::TaffyResult<()> {
    let layout = tree.layout(node)?;
    let (left, top) = (left + layout.location.x, top + layout.location.y);
    if let Some(held) = tree.get_node_context(node) {
        places.all.push(Place {
            key: held.key.clone(),
            rect: Rect::new(
                left,
                top,
                left + layout.size.width,
                top + layout.size.height,
            ),
            words: held.words(with, layout.size.width),
            is_hidden: held.is_hidden,
            what: held.what,
            depth,
        });
    }
    for child in tree.children(node)? {
        gather(tree, child, (left, top, depth + 1), with, places)?;
    }
    Ok(())
}

impl<K, C: Lays> Held<'_, K, C> {
    /// How large what it holds is, in this much room.
    fn measure(
        &mut self,
        with: &mut C,
        known: Size<Option<f32>>,
        room: Size<AvailableSpace>,
    ) -> Size<f32> {
        let room = match (known.width, room.width) {
            (Some(width), _) | (None, AvailableSpace::Definite(width)) => Room::Px(width),
            (None, AvailableSpace::MinContent) => Room::MinContent,
            (None, AvailableSpace::MaxContent) => Room::MaxContent,
        };
        let said = self.sizes.iter().find(|(own, _)| *own == room);
        let (width, height) = said.map(|it| it.1).unwrap_or_else(|| {
            let size = self.size(with, room);
            self.sizes.push((room, size));
            size
        });
        Size {
            width: known.width.unwrap_or(width),
            height: known.height.unwrap_or(height),
        }
    }

    fn size(&mut self, with: &mut C, room: Room) -> (f32, f32) {
        match &self.inside {
            Inside::Parts(_) => (0.0, 0.0),
            Inside::Laid(laid) => (laid.width.ceil(), laid.height.ceil()),
            Inside::Measured(measure) => measure(with, room),
            Inside::Words(job) => {
                let mut job = job.clone();
                job.width = match room {
                    Room::MinContent => with.lay(job.clone()).longest_word().ceil(),
                    _ => room.width(),
                };
                let laid = with.lay(job);
                let size = (laid.width.ceil(), laid.height.ceil());
                self.laid.push(laid);
                size
            }
        }
    }

    /// Its text, laid out for the width that it got.
    fn words(&self, with: &mut C, width: f32) -> Option<Rc<Laid>> {
        let job = match &self.inside {
            Inside::Words(job) if !self.is_hidden => job,
            Inside::Laid(laid) => return Some(Rc::clone(laid)),
            _ => return None,
        };
        let fits = |it: &&Rc<Laid>| it.job.width + SLACK >= width && it.width <= width + SLACK;
        let laid = self.laid.iter().rev().find(fits).map(Rc::clone);
        Some(laid.unwrap_or_else(|| {
            let mut job = job.clone();
            job.width = width.max(1.0);
            with.lay(job)
        }))
    }
}
