// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How deep a document may nest, and the one door its text is read through.
//!
//! What a document holds may hold itself: an element another, an operand
//! another, a type another. Whatever reads such a thing, checks it or prints it
//! goes one call deeper for each level, so how deep it nests is how much of a
//! stack it takes. That is a limit of the generator, and it is said by the
//! generator: past [`DEEPEST`] levels a document is refused where the level
//! stands, in words, and never by the end of a stack.
//!
//! - [`document`] reads the text of an XML document, for every reader of one:
//!   the reader below it goes a call deeper for each element, so the text is
//!   held to the limit before it is given to it.
//! - [`Depth`] counts what a reader of any other text descends into, an
//!   expression, a type, a formula of an attribute, and what it builds of it.

/// The most levels of one thing within itself that the generator reads: of the
/// elements of a document, counted from its root, of an expression, of a script,
/// of a type and of every other formula an attribute holds.
///
/// It is the number other readers of nested text stop at: libxml2 for the
/// elements of a document, and clang for the brackets of an expression. The
/// stack the generator states ([`crate::stack::BYTES`]) rests on it.
pub const DEEPEST: usize = 256;

/// Something nests more than [`DEEPEST`] levels deep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooDeep;

/// Why the text of a document was not read.
#[derive(Debug)]
pub enum Refused {
    /// The text is not the XML the generator reads.
    Malformed(roxmltree::Error),
    /// An element stands more than [`DEEPEST`] levels deep: where the first
    /// that does begins.
    TooDeep(roxmltree::TextPos),
}

impl Refused {
    /// Where it was refused.
    pub fn pos(&self) -> roxmltree::TextPos {
        match self {
            Self::Malformed(error) => error.pos(),
            Self::TooDeep(at) => *at,
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(error) => error.fmt(f),
            Self::TooDeep(at) => write!(f, "{} at {at}", too_deep("its elements nest")),
        }
    }
}

impl std::error::Error for Refused {}

/// The sentence every refusal of a depth says; `subject` says what nests, up to
/// its verb: `the type nests`.
pub(crate) fn too_deep(subject: &str) -> String {
    format!("{subject} more than {DEEPEST} levels deep, which is the most the generator reads")
}

/// A document read through [`document`], and the table its rows are asked of
/// ([`crate::rows`]), kept as long as it is.
pub struct Read<'text> {
    document: roxmltree::Document<'text>,
    _rows: crate::rows::Kept,
}

impl<'text> std::ops::Deref for Read<'text> {
    type Target = roxmltree::Document<'text>;

    fn deref(&self) -> &Self::Target {
        &self.document
    }
}

impl std::fmt::Debug for Read<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.document.fmt(f)
    }
}

/// The document `text` writes, held to [`DEEPEST`] levels of elements. Every
/// reader of an XML text of the generator reads it through here.
pub fn document(text: &str) -> Result<Read<'_>, Refused> {
    shallow(text)?;
    // The one call of the reader: it is given what is known to be shallow.
    let document = roxmltree::Document::parse(text).map_err(Refused::Malformed)?;
    Ok(Read {
        document,
        _rows: crate::rows::Kept::of(text),
    })
}

/// Holds `text` to [`DEEPEST`] levels of elements and reads it no further, for
/// what hands it to another reader first, the schema's or the preprocessors'.
pub fn shallow(text: &str) -> Result<(), Refused> {
    match first_too_deep(text) {
        Some(at) => Err(Refused::TooDeep(crate::rows::Table::of(text).at(at))),
        None => Ok(()),
    }
}

/// Where the first element that stands more than [`DEEPEST`] levels deep begins,
/// if there is one. A text that is no XML answers what its tags say as far as
/// they can be read, which is never fewer levels than the reader would descend.
fn first_too_deep(text: &str) -> Option<usize> {
    let past = |from: usize, end: &str| {
        text[from..]
            .find(end)
            .map_or(text.len(), |at| from + at + end.len())
    };
    let mut open = 0;
    let mut at = 0;
    while let Some(next) = text[at..].find('<') {
        let tag = at + next;
        let rest = &text[tag..];
        if rest.starts_with("<!--") {
            at = past(tag + 4, "-->");
        } else if rest.starts_with("<![CDATA[") {
            at = past(tag + 9, "]]>");
        } else if rest.starts_with("<?") {
            at = past(tag + 2, "?>");
        } else if rest.starts_with("</") {
            open -= usize::from(open > 0);
            at = tag + 2;
        } else {
            open += 1;
            if open > DEEPEST {
                return Some(tag);
            }
            let end = end_of_tag(text, tag + 1);
            open -= usize::from(text[..end].ends_with("/>"));
            at = end;
        }
    }
    None
}

/// Past the `>` that ends the tag whose name begins at `from`: one inside the
/// quotes of an attribute's value ends nothing.
fn end_of_tag(text: &str, from: usize) -> usize {
    let mut quote = None;
    for (at, c) in text[from..].char_indices() {
        match (quote, c) {
            (None, '>') => return from + at + 1,
            (None, '"' | '\'') => quote = Some(c),
            (Some(opened), closing) if opened == closing => quote = None,
            _ => {}
        }
    }
    text.len()
}

/// How deep a reader stands in its text, and how deep what it has built of it
/// nests.
///
/// The two are not one number. A reader descends, a call for each parenthesis it
/// is inside of ([`Self::enter`]), which is over when the parenthesis is. And
/// what it has built grows from below: `a + b + c` is read by a loop, and is a
/// sum whose left operand is a sum. Whoever walks the tree descends into that, so
/// each construct is counted by the tallest of what it holds ([`Self::close`]).
/// A reader whose chains are flat lists needs the first alone.
#[derive(Debug, Default)]
pub(crate) struct Depth {
    /// How many constructs the reader is inside of.
    inside: usize,
    /// The height of each construct that is built and held by none yet, in the
    /// order they were built.
    heights: Vec<usize>,
}

impl Depth {
    /// The reader goes into a construct. [`Self::leave`] is owed where it comes
    /// out, and not where the reading ends in a refusal.
    pub(crate) fn enter(&mut self) -> Result<(), TooDeep> {
        self.inside += 1;
        if self.inside > DEEPEST {
            return Err(TooDeep);
        }
        Ok(())
    }

    /// The reader is out of what it last entered.
    pub(crate) fn leave(&mut self) {
        self.inside -= 1;
    }

    /// Where the parts of a construct about to be read begin, for
    /// [`Self::close`].
    pub(crate) fn mark(&self) -> usize {
        self.heights.len()
    }

    /// What was built since `mark` is held side by side by one thing that is no
    /// level of its own: it stands as high as the tallest.
    pub fn join(&mut self, mark: usize) {
        let height = self.heights.drain(mark..).max().unwrap_or(0);
        self.heights.push(height);
    }

    /// The construct that began at `mark` is built: it holds what was built
    /// since, and stands one level above the tallest of it. One that holds
    /// nothing has no height.
    pub fn close(&mut self, mark: usize) -> Result<(), TooDeep> {
        let height = self
            .heights
            .drain(mark..)
            .max()
            .map_or(0, |below| below + 1);
        self.heights.push(height);
        if height > DEEPEST {
            return Err(TooDeep);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `levels` elements within one another, each on a row of its own.
    fn elements(levels: usize) -> String {
        format!("{}{}", "<a>\n".repeat(levels), "</a>\n".repeat(levels))
    }

    /// Where `text` is refused, as (row, column).
    fn refused_at(text: &str) -> Option<(u32, u32)> {
        match shallow(text) {
            Ok(()) => None,
            Err(Refused::TooDeep(at)) => Some((at.row, at.col)),
            Err(Refused::Malformed(error)) => panic!("read past its depth: {error}"),
        }
    }

    /// Turns red if the limit is one level off, or if what is refused is not
    /// the first element past it.
    #[test]
    fn a_document_is_read_to_the_limit_and_refused_at_the_first_element_past_it() {
        // On the stack the generator works on: the reader descends into each.
        crate::stack::run(|| {
            assert!(document(&elements(DEEPEST)).is_ok());
            for past in [DEEPEST + 1, 100 * DEEPEST] {
                let text = elements(past);
                let refused = document(&text).expect_err("past the limit");
                assert_eq!(refused.pos().row as usize, DEEPEST + 1);
                assert_eq!(refused.pos().col, 1);
                assert_eq!(
                    refused.to_string(),
                    "its elements nest more than 256 levels deep, which is the most the \
                     generator reads at 257:1"
                );
            }
        });
    }

    /// Turns red if a reader's own refusal is told as one of depth, or loses its
    /// place.
    #[test]
    fn a_text_that_is_no_xml_is_refused_by_the_reader_where_it_stands() {
        let refused = document("<a>\n  <b></c>\n</a>").expect_err("a tag closed by another's name");
        assert!(matches!(refused, Refused::Malformed(_)), "{refused:?}");
        assert_eq!(refused.pos().row, 2);
    }

    /// Turns red if a sibling is counted as a level: each way an element ends
    /// takes back the level it began.
    #[test]
    fn what_stands_side_by_side_is_no_deeper() {
        let many = 4 * DEEPEST;
        for one in ["<b/>", "<b></b>", "<b c='1'/>", "<b\n/>", "<b><c/></b >"] {
            assert_eq!(
                refused_at(&format!("<a>{}</a>", one.repeat(many))),
                None,
                "{one}"
            );
        }
    }

    /// Turns red if a tag that is no tag is counted: one in a comment, in a
    /// section of characters, in an instruction or in the value of an attribute.
    #[test]
    fn a_tag_that_is_written_as_text_is_no_level() {
        let tags = "<b>".repeat(2 * DEEPEST);
        for text in [
            format!("<a><!--{tags}--></a>"),
            format!("<a><![CDATA[{tags}]]></a>"),
            format!("<?say {tags}?><a/>"),
        ] {
            assert_eq!(refused_at(&text), None);
        }
        // A `>` within quotes ends no tag, so the slash after it still does.
        let quoted = format!("<a>{}</a>", r#"<b c=">" d='">'/>"#.repeat(2 * DEEPEST));
        assert_eq!(refused_at(&quoted), None);
    }

    /// Turns red if a closing tag, a slash or an instruction hides a level: what
    /// stands around the elements that nest changes nothing of how deep they do.
    #[test]
    fn what_stands_around_an_element_hides_no_level() {
        let around = "<!-- </a> --><![CDATA[</a>]]><?say </a>?><b c='/>'></b><b c=\"</a>\"/>";
        let text = format!("<a>\n{around}").repeat(DEEPEST);
        let row = u32::try_from(DEEPEST).expect("a row") + 1;
        // The innermost `<a>` is the last level, so the first `<b>` within it is
        // one more.
        let col = around.find("<b").expect("an element") + 1;
        assert_eq!(
            refused_at(&text),
            Some((row, u32::try_from(col).expect("a column")))
        );
    }

    /// Turns red if a text no reader takes is waited on, or answered as shallow
    /// where its tags are not: it may end in the middle of anything.
    #[test]
    fn a_text_that_ends_in_the_middle_of_something_is_read_to_its_end() {
        for ending in [
            "<",
            "<a",
            "<a b='",
            "<!--",
            "<![CDATA[",
            "<?",
            "</",
            "</a",
            "&",
        ] {
            assert_eq!(refused_at(ending), None, "{ending}");
            let deep = format!("{}{ending}", "<a>".repeat(DEEPEST + 1));
            assert!(refused_at(&deep).is_some(), "{ending}");
        }
        assert_eq!(refused_at(&"</a>".repeat(3)), None);
    }

    /// Turns red if a column is counted in bytes, which the reader's are not.
    #[test]
    fn a_place_is_counted_in_characters() {
        let text = format!("{}<b>\u{e9}\u{e9}<c>", "<a>\n".repeat(DEEPEST - 1));
        assert_eq!(
            refused_at(&text),
            Some((u32::try_from(DEEPEST).expect("a row"), 6))
        );
    }

    /// Turns red if a reader may stand one level past the limit, or if one that
    /// came out of a construct is still counted as inside it.
    #[test]
    fn a_reader_goes_to_the_limit_and_comes_back() {
        let mut depth = Depth::default();
        for _ in 0..2 {
            for _ in 0..DEEPEST {
                assert_eq!(depth.enter(), Ok(()));
            }
            for _ in 0..DEEPEST {
                depth.leave();
            }
        }
        for _ in 0..DEEPEST {
            assert_eq!(depth.enter(), Ok(()));
        }
        assert_eq!(depth.enter(), Err(TooDeep));
    }

    /// Turns red if what is built is not counted by the tallest of what it
    /// holds: a chain is as deep as it is long, and a list is no deeper than its
    /// tallest item.
    #[test]
    fn what_is_built_stands_a_level_above_the_tallest_of_what_it_holds() {
        let mut depth = Depth::default();
        // `a + a + ...`: the left operand is what was built so far.
        let chain = depth.mark();
        assert_eq!(depth.close(depth.mark()), Ok(()));
        for _ in 0..DEEPEST {
            assert_eq!(depth.close(depth.mark()), Ok(()));
            assert_eq!(depth.close(chain), Ok(()));
        }
        assert_eq!(depth.close(depth.mark()), Ok(()));
        assert_eq!(depth.close(chain), Err(TooDeep));

        // Items side by side: joined they stand as high as the tallest, and what
        // holds them is one level above it.
        let mut depth = Depth::default();
        let list = depth.mark();
        for _ in 0..4 * DEEPEST {
            let item = depth.mark();
            assert_eq!(depth.close(depth.mark()), Ok(()));
            assert_eq!(depth.close(item), Ok(()));
        }
        depth.join(list);
        assert_eq!(depth.heights, [1]);
        assert_eq!(depth.close(list), Ok(()));
        assert_eq!(depth.heights, [2]);
    }
}
