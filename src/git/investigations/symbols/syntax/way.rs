//! The way down a syntax tree to one identifier.
use tree_sitter::{Node, Tree};

/// The nodes from the root to the smallest one at a byte, each with the field it is of the one
/// before. Asking a node itself for its parent or field walks through its siblings each time,
/// which takes minutes for the names in a long table.
pub(super) struct Way<'t>(Vec<(Node<'t>, Option<&'static str>)>);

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
        Self(way)
    }

    pub fn end(&self) -> Node<'t> {
        self.0[self.0.len() - 1].0
    }

    fn place(&self, node: Node) -> Option<usize> {
        self.0.iter().rposition(|(n, _)| n.id() == node.id())
    }

    pub fn parent(&self, node: Node) -> Option<Node<'t>> {
        Some(self.0[self.place(node)?.checked_sub(1)?].0)
    }

    /// The field of its parent that a node of the way is.
    pub fn field(&self, node: Node) -> Option<&'static str> {
        self.0[self.place(node)?].1
    }

    /// What `node` is in, innermost first.
    pub fn above(&self, node: Node) -> impl Iterator<Item = Node<'t>> + '_ {
        let place = self.place(node).unwrap_or(0);
        self.0[..place].iter().rev().map(|(n, _)| *n)
    }
}
