//! The way down a syntax tree to one identifier.
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

/// The nodes from the root to the smallest one at a byte, each with the field it is of the one
/// before. Asking a node itself for its parent or field walks through its siblings each time,
/// which takes minutes for the names in a long table.
pub(super) struct Way<'t> {
    nodes: Vec<(Node<'t>, Option<&'static str>)>,
    /// Where each is in `nodes`, by its id: an expression may nest tens of thousands deep.
    places: HashMap<usize, usize>,
}

impl<'t> Way<'t> {
    pub fn to(tree: &'t Tree, byte: usize) -> Self {
        let mut cursor = tree.walk();
        let mut way = vec![(cursor.node(), None)];
        while cursor.goto_first_child_for_byte(byte).is_some() {
            if !cursor.node().byte_range().contains(&byte) {
                break;
            }
            way.push((cursor.node(), cursor.field_name()));
        }
        let place = |(i, (n, _)): (usize, &(Node, _))| (n.id(), i);
        let places = way.iter().enumerate().map(place).collect();
        Self { nodes: way, places }
    }

    pub fn end(&self) -> Node<'t> {
        self.nodes[self.nodes.len() - 1].0
    }

    fn place(&self, node: Node) -> Option<usize> {
        self.places.get(&node.id()).copied()
    }

    pub fn parent(&self, node: Node) -> Option<Node<'t>> {
        Some(self.nodes[self.place(node)?.checked_sub(1)?].0)
    }

    /// The field of its parent that a node of the way is.
    pub fn field(&self, node: Node) -> Option<&'static str> {
        self.nodes[self.place(node)?].1
    }

    /// What `node` is in, innermost first.
    pub fn above(&self, node: Node) -> impl Iterator<Item = Node<'t>> + '_ {
        let place = self.place(node).unwrap_or(0);
        self.nodes[..place].iter().rev().map(|(n, _)| *n)
    }
}
