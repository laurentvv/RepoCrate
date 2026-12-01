//! In-memory folder tree built from the flat list of scanned files.

use std::collections::HashMap;

use super::scan::FileEntry;

pub type NodeId = usize;

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    /// Relative path (`/`-separated); empty for the root.
    pub rel: String,
    pub parent: Option<NodeId>,
    pub depth: usize,
    pub kind: NodeKind,
    /// Sum of the tokens of every file below (or of the file itself).
    pub tokens: usize,
}

#[derive(Debug, Clone)]
pub enum NodeKind {
    Dir {
        children: Vec<NodeId>,
        has_binary: bool,
    },
    /// Index into the file list.
    File(usize),
}

impl Node {
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, NodeKind::Dir { .. })
    }
    pub fn children(&self) -> &[NodeId] {
        match &self.kind {
            NodeKind::Dir { children, .. } => children,
            NodeKind::File(_) => &[],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FileTree {
    pub nodes: Vec<Node>,
}

pub const ROOT: NodeId = 0;

impl FileTree {
    /// Build the tree. Children are ordered folders first (by name), then files by token
    /// count descending, as in PasteMax.
    pub fn build(files: &[FileEntry]) -> Self {
        let mut nodes = vec![Node {
            name: String::new(),
            rel: String::new(),
            parent: None,
            depth: 0,
            kind: NodeKind::Dir {
                children: vec![],
                has_binary: false,
            },
            tokens: 0,
        }];
        let mut dir_index: HashMap<String, NodeId> = HashMap::new();
        dir_index.insert(String::new(), ROOT);

        for (fi, f) in files.iter().enumerate() {
            let mut parent = ROOT;
            let mut acc = String::new();
            let parts: Vec<&str> = f.rel.split('/').collect();
            for part in &parts[..parts.len() - 1] {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(part);
                parent = match dir_index.get(&acc) {
                    Some(&id) => id,
                    None => {
                        let id = nodes.len();
                        nodes.push(Node {
                            name: (*part).to_string(),
                            rel: acc.clone(),
                            parent: Some(parent),
                            depth: nodes[parent].depth + 1,
                            kind: NodeKind::Dir {
                                children: vec![],
                                has_binary: false,
                            },
                            tokens: 0,
                        });
                        push_child(&mut nodes, parent, id);
                        dir_index.insert(acc.clone(), id);
                        id
                    }
                };
            }
            let id = nodes.len();
            nodes.push(Node {
                name: f.name.clone(),
                rel: f.rel.clone(),
                parent: Some(parent),
                depth: nodes[parent].depth + 1,
                kind: NodeKind::File(fi),
                tokens: f.tokens,
            });
            push_child(&mut nodes, parent, id);

            // Propagate tokens and the binary flag upward.
            let mut up = Some(parent);
            while let Some(p) = up {
                nodes[p].tokens += f.tokens;
                if f.is_binary
                    && let NodeKind::Dir { has_binary, .. } = &mut nodes[p].kind
                {
                    *has_binary = true;
                }
                up = nodes[p].parent;
            }
        }

        // Sort children.
        for i in 0..nodes.len() {
            let NodeKind::Dir { children, .. } = &nodes[i].kind else {
                continue;
            };
            let mut sorted = children.clone();
            sorted.sort_by(|&a, &b| {
                let (na, nb) = (&nodes[a], &nodes[b]);
                match (na.is_dir(), nb.is_dir()) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    (true, true) => na.name.to_lowercase().cmp(&nb.name.to_lowercase()),
                    (false, false) => nb
                        .tokens
                        .cmp(&na.tokens)
                        .then_with(|| na.name.cmp(&nb.name)),
                }
            });
            if let NodeKind::Dir { children, .. } = &mut nodes[i].kind {
                *children = sorted;
            }
        }
        Self { nodes }
    }

    pub fn root(&self) -> &Node {
        &self.nodes[ROOT]
    }

    /// File indices below `id` (or the file itself).
    pub fn files_under(&self, id: NodeId, out: &mut Vec<usize>) {
        match &self.nodes[id].kind {
            NodeKind::File(fi) => out.push(*fi),
            NodeKind::Dir { children, .. } => {
                for &c in children {
                    self.files_under(c, out);
                }
            }
        }
    }

    /// Folder paths of every directory node (root excluded).
    pub fn dir_paths(&self) -> impl Iterator<Item = &str> {
        self.nodes
            .iter()
            .skip(1)
            .filter(|n| n.is_dir())
            .map(|n| n.rel.as_str())
    }
}

fn push_child(nodes: &mut [Node], parent: NodeId, child: NodeId) {
    if let NodeKind::Dir { children, .. } = &mut nodes[parent].kind {
        children.push(child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    pub fn file(rel: &str, tokens: usize) -> FileEntry {
        FileEntry {
            rel: rel.into(),
            name: rel.rsplit('/').next().unwrap().into(),
            abs: PathBuf::from(rel),
            size: 1,
            modified: None,
            tokens,
            content: Arc::from(""),
            is_binary: false,
            sensitive: false,
            skipped: None,
        }
    }

    #[test]
    fn builds_and_sorts() {
        let files = vec![
            file("a.rs", 5),
            file("b.rs", 50),
            file("src/x.rs", 10),
            file("src/y/z.rs", 1),
        ];
        let t = FileTree::build(&files);
        let root_children: Vec<&str> = t
            .root()
            .children()
            .iter()
            .map(|&c| t.nodes[c].name.as_str())
            .collect();
        assert_eq!(root_children, ["src", "b.rs", "a.rs"]);
        assert_eq!(t.root().tokens, 66);
        let src = t.root().children()[0];
        assert_eq!(t.nodes[src].tokens, 11);
        let mut under = vec![];
        t.files_under(src, &mut under);
        assert_eq!(under.len(), 2);
    }
}
