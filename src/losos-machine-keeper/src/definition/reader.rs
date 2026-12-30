//! Reading a definition's elements, refusing what nothing here does.

use std::ops::Range;

use roxmltree::{Document, Node};

use crate::{Error, Result};

/// One element of a definition.
#[derive(Clone, Copy, Debug)]
pub struct Element<'a, 'input>(Node<'a, 'input>);

impl<'a, 'input> Element<'a, 'input> {
    /// The element that everything in `document` is in.
    #[must_use]
    pub fn root(document: &'a Document<'input>) -> Element<'a, 'input> {
        Element(document.root_element())
    }

    /// Where it is in the definition's text.
    #[must_use]
    pub fn range(self) -> Range<usize> {
        self.0.range()
    }

    /// The namespace its name is in.
    #[must_use]
    pub fn namespace(self) -> Option<&'a str> {
        self.0.tag_name().namespace()
    }

    /// The name of its first attribute, when it has any.
    #[must_use]
    pub fn first_attribute(self) -> Option<&'a str> {
        self.0.attributes().next().map(|first| first.name())
    }

    /// Its name.
    #[must_use]
    pub fn tag(self) -> &'a str {
        self.0.tag_name().name()
    }

    /// The elements in it.
    pub fn all(self) -> impl Iterator<Item = Element<'a, 'input>> {
        self.0.children().filter(Node::is_element).map(Element)
    }

    /// The elements in it called `tag`.
    pub fn each(self, tag: &'static str) -> impl Iterator<Item = Element<'a, 'input>> {
        self.all().filter(move |element| element.tag() == tag)
    }

    /// The first element in it called `tag`.
    #[must_use]
    pub fn child(self, tag: &'static str) -> Option<Element<'a, 'input>> {
        self.each(tag).next()
    }

    /// Its attribute `name`.
    #[must_use]
    pub fn attribute(self, name: &str) -> Option<&'a str> {
        self.0.attribute(name)
    }

    /// The attribute `name` of the element `tag` in it.
    #[must_use]
    pub fn of(self, tag: &'static str, name: &str) -> Option<&'a str> {
        self.child(tag)?.attribute(name)
    }

    /// Its text, when it has any.
    #[must_use]
    pub fn text(self) -> Option<&'a str> {
        self.0.text().map(str::trim).filter(|text| !text.is_empty())
    }

    /// Fails unless every element in it is one of `known`: a machine that
    /// lacks something its owner gave it should say so, not start without.
    ///
    /// # Errors
    /// There is another one.
    pub fn only(self, known: &[&str]) -> Result<()> {
        match self.all().find(|element| !known.contains(&element.tag())) {
            Some(other) => Err(Error::Unsupported(format!(
                "<{}> in <{}>",
                other.tag(),
                self.tag()
            ))),
            None => Ok(()),
        }
    }

    /// That this value of the attribute `name` is one nothing here does.
    #[must_use]
    pub fn unsupported(self, name: &str) -> Error {
        Error::Unsupported(format!(
            "<{} {name}='{}'>",
            self.tag(),
            self.attribute(name).unwrap_or_default()
        ))
    }

    /// Its attribute `name`, which it must have.
    ///
    /// # Errors
    /// It has none.
    pub fn required(self, name: &str) -> Result<&'a str> {
        self.attribute(name)
            .ok_or_else(|| Error::Definition(format!("<{}> has no {name}", self.tag())))
    }

    /// Its attribute `name` as a number, `0x` before a hexadecimal one.
    ///
    /// # Errors
    /// It has another value.
    pub fn number(self, name: &str) -> Result<Option<u64>> {
        self.attribute(name)
            .map(|text| {
                match text.strip_prefix("0x") {
                    Some(hexadecimal) => u64::from_str_radix(hexadecimal, 16),
                    None => text.parse(),
                }
                .map_err(|_| Error::Definition(format!("{name}='{text}' is no number")))
            })
            .transpose()
    }

    /// The same, of a kind with less room.
    ///
    /// # Errors
    /// It has another value, or a larger one.
    pub fn small<T: TryFrom<u64>>(self, name: &str) -> Result<Option<T>> {
        self.number(name)?
            .map(|number| {
                T::try_from(number)
                    .map_err(|_| Error::Definition(format!("{name}='{number}' is too large")))
            })
            .transpose()
    }

    /// Whether its attribute `name` says `on` or `yes`.
    #[must_use]
    pub fn on(self, name: &str) -> bool {
        matches!(self.attribute(name), Some("on" | "yes"))
    }
}
