//! Bounded nominal record layouts for the owning-record compiler path.
//! Unlike copyable aggregates, ownership-bearing fields have independently
//! typed resource identities and must be transferred or disposed at unpack.
use crate::{affine_shape::Shape, syntax::Ty};
use std::collections::BTreeSet;

const MAX_FIELDS: usize = 16;
const MAX_WORDS: u32 = 64;
const MAX_RECORDS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Identity,
    Field,
    NonOwning,
    Unsupported,
    Budget,
    Binding,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub ty: Ty,
    pub shape: Shape,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    id: usize,
    fields: Vec<Field>,
    words: u32,
}
impl Layout {
    pub fn checked(id: usize, fields: &[(String, Ty)]) -> Result<Self, Fault> {
        if id >= MAX_RECORDS {
            return Err(Fault::Identity);
        }
        if fields.is_empty() || fields.len() > MAX_FIELDS {
            return Err(Fault::Budget);
        }
        let mut names = BTreeSet::new();
        let mut shapes = Vec::with_capacity(fields.len());
        let mut words = 0u32;
        let mut owns = false;
        for (name, ty) in fields {
            if name.is_empty() || !names.insert(name) {
                return Err(Fault::Field);
            }
            let shape = ty.affine_shape().ok_or(Fault::Unsupported)?;
            owns |= shape.owns();
            words = words
                .checked_add(shape.stack_words())
                .ok_or(Fault::Budget)?;
            if words > MAX_WORDS {
                return Err(Fault::Budget);
            }
            shapes.push(Field {
                name: name.clone(),
                ty: *ty,
                shape,
            });
        }
        if !owns {
            return Err(Fault::NonOwning);
        }
        Ok(Self {
            id,
            fields: shapes,
            words,
        })
    }
    pub fn id(&self) -> usize {
        self.id
    }
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }
    pub fn stack_words(&self) -> u32 {
        self.words
    }
    /// Resolve an explicit complete named destructure in declaration order.
    /// None is an explicit discard, not an omitted field. Reject aliases,
    /// duplicate fields, duplicate names and forged/missing fields.
    pub fn unpack<'a>(
        &self,
        bindings: &'a [(String, Option<String>)],
    ) -> Result<Vec<Option<&'a str>>, Fault> {
        if bindings.len() != self.fields.len() {
            return Err(Fault::Field);
        }
        let mut result = vec![None; self.fields.len()];
        let mut fields = BTreeSet::new();
        let mut names = BTreeSet::new();
        for (field, binding) in bindings {
            let i = self
                .fields
                .iter()
                .position(|f| f.name == *field)
                .ok_or(Fault::Field)?;
            if !fields.insert(i) {
                return Err(Fault::Field);
            }
            if let Some(name) = binding {
                if name.is_empty() || name == "_" || !names.insert(name) {
                    return Err(Fault::Binding);
                }
                result[i] = Some(name.as_str());
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::{HeapPayload, Scalar};
    fn f(name: &str, ty: Ty) -> (String, Ty) {
        (name.into(), ty)
    }
    fn b(field: &str, binding: Option<&str>) -> (String, Option<String>) {
        (field.into(), binding.map(str::to_owned))
    }
    #[test]
    fn nominal_layout_and_complete_unpack() {
        let fields = [
            f("title", Ty::Text),
            f("count", Ty::Int),
            f("values", Ty::HeapOption(HeapPayload::List(Scalar::Int))),
        ];
        let a = Layout::checked(1, &fields).unwrap();
        let b_layout = Layout::checked(2, &fields).unwrap();
        assert_ne!(a, b_layout);
        assert_eq!(a.id(), 1);
        assert_eq!(a.stack_words(), 4); // conservative tag word
        assert!(a.fields()[0].shape.owns());
        assert!(!a.fields()[1].shape.owns());
        let bindings = [
            b("values", None),
            b("title", Some("label")),
            b("count", Some("n")),
        ];
        assert_eq!(
            a.unpack(&bindings),
            Ok(vec![Some("label"), Some("n"), None])
        );
    }
    #[test]
    fn malformed_and_unsupported_layout_denied() {
        assert_eq!(
            Layout::checked(0, &[f("a", Ty::Int)]),
            Err(Fault::NonOwning)
        );
        assert_eq!(
            Layout::checked(0, &[f("a", Ty::TextLoan(false))]),
            Err(Fault::Unsupported)
        );
        assert_eq!(
            Layout::checked(0, &[f("a", Ty::Record(0))]),
            Err(Fault::Unsupported)
        );
        assert_eq!(
            Layout::checked(0, &[f("a", Ty::Text), f("a", Ty::Int)]),
            Err(Fault::Field)
        );
        assert_eq!(
            Layout::checked(MAX_RECORDS, &[f("a", Ty::Text)]),
            Err(Fault::Identity)
        );
        let excessive = (0..17)
            .map(|i| f(&i.to_string(), Ty::Text))
            .collect::<Vec<_>>();
        assert_eq!(Layout::checked(0, &excessive), Err(Fault::Budget));
    }
    #[test]
    fn malformed_unpack_denied() {
        let l = Layout::checked(0, &[f("a", Ty::Text), f("b", Ty::List(Scalar::Bool))]).unwrap();
        assert_eq!(l.unpack(&[b("a", Some("v"))]), Err(Fault::Field));
        assert_eq!(l.unpack(&[b("a", None), b("a", None)]), Err(Fault::Field));
        assert_eq!(l.unpack(&[b("a", None), b("c", None)]), Err(Fault::Field));
        assert_eq!(
            l.unpack(&[b("a", Some("v")), b("b", Some("v"))]),
            Err(Fault::Binding)
        );
        assert_eq!(
            l.unpack(&[b("a", Some("_")), b("b", None)]),
            Err(Fault::Binding)
        );
    }
}
