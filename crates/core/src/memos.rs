//! Quick notes: short texts that stay until the user deletes them.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Memo {
    pub id: u64,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memos {
    /// The newest first.
    pub list: Vec<Memo>,
    /// The one whose text is in the field.
    pub open: Option<u64>,
}

impl Memos {
    pub fn new(list: Vec<Memo>) -> Self {
        Self { list, open: None }
    }
    pub fn get(&self, id: u64) -> Option<&Memo> {
        self.list.iter().find(|m| m.id == id)
    }
    /// Takes what is in the field: a new note, or the new text of the open one. Nothing written
    /// changes nothing, as only deleting takes a note away. `true` when there is something to save.
    pub fn write(&mut self, text: &str) -> bool {
        let text = text.trim();
        let open = self.open.take();
        if text.is_empty() {
            return false;
        }
        match self.list.iter_mut().find(|m| Some(m.id) == open) {
            Some(m) => {
                let new = m.text != text;
                m.text = text.into();
                new
            }
            None => {
                let id = self.list.iter().map(|m| m.id).max().unwrap_or(0) + 1;
                self.list.insert(0, Memo { id, text: text.into() });
                true
            }
        }
    }
    /// `true` if it was the open one, so the field has to be emptied.
    pub fn delete(&mut self, id: u64) -> bool {
        self.list.retain(|m| m.id != id);
        self.open.take_if(|o| *o == id).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(m: &Memos) -> Vec<&str> {
        m.list.iter().map(|m| m.text.as_str()).collect()
    }
    #[test]
    fn a_note_stays_until_it_is_deleted() {
        let mut m = Memos::default();
        assert!(m.write(" one ") && m.write("two") && !m.write("  "));
        assert_eq!(texts(&m), ["two", "one"]);
        let file = serde_json::to_string(&m.list).unwrap();
        let mut m = Memos::new(serde_json::from_str(&file).unwrap());
        assert_eq!(texts(&m), ["two", "one"]);
        let two = m.list[0].id;
        assert!(!m.delete(two));
        assert_eq!(texts(&m), ["one"]);
    }
    #[test]
    fn changing_one_leaves_it_in_its_place() {
        let mut m = Memos::default();
        for t in ["a", "b", "c"] {
            m.write(t);
        }
        let b = m.list[1].id;
        m.open = Some(b);
        assert!(m.write("b2"));
        assert_eq!((texts(&m), m.open), (vec!["c", "b2", "a"], None));
        m.open = Some(b);
        assert!(!m.write("b2"), "the same text needs no saving");
        m.open = Some(b);
        assert!(!m.write(""), "an emptied field deletes nothing");
        assert_eq!((texts(&m), m.open), (vec!["c", "b2", "a"], None));
    }
    #[test]
    fn deleting_the_open_one() {
        let mut m = Memos::default();
        m.write("a");
        m.write("b");
        let (b, a) = (m.list[0].id, m.list[1].id);
        m.open = Some(a);
        assert!(!m.delete(b) && m.open == Some(a));
        assert!(m.delete(a) && m.open.is_none() && m.list.is_empty());
        // One that is gone cannot be written to; the text becomes a new note.
        m.open = Some(a);
        assert!(m.write("again"));
        assert_eq!(texts(&m), ["again"]);
    }
}
