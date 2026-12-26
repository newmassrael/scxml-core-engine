# A view on a build's hot path is read into its place by a form held there (ADR 0227, amendment of 2026-12-26)

## Who it concerns

Rust alone, and a set generated with codecs named hot (`generate --inline-decode-for`). A program that names none
gets the text it had. No byte a codec reads or writes changes, and no verdict. Generate the codecs and take the
generator of one commit: a codec whose build names it hot calls the new form of each codec it holds, so every codec of
the set is generated together, as before.

## What to do

- **Nothing, for a read that calls the entry points.** `decode`, `decode_into`, `decode_with`, `read_with` and
  `read_into_with` are what they were, and read what they hold by calls.
- **A read on the hot path that keeps one view for frame after frame reads it by `read_into_with_inline`.** Every view
  of a codec on the build's hot path has it beside `read_into_with`, with the same parameters. It is held in place
  where it is called, and so is every body the view holds and every ZInt of them:

  ```rust
  // Was: each body the view holds is a call.
  cursor.read_frame(|reader| FrameView::read_into_with(reader, &mut place, &mut hook))?;
  // Now:
  cursor.read_frame(|reader| FrameView::read_into_with_inline(reader, &mut place, &mut hook))?;
  ```

  The same holds of `read_frame_by`, whose hook the closure is handed. Call it from one function kept out of line:
  each call of it is a copy of the whole read.
- **`read_with_inline` of a view that holds a body reads into its default**, by `read_into_with_inline`, where it
  built the view as a value. It answers what it answered.
