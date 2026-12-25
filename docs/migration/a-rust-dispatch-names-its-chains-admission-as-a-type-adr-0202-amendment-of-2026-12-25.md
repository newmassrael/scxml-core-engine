# A Rust dispatch names its chains' admission as a type (ADR 0202, amendment of 2026-12-25)

## Who it concerns

Rust alone. Nothing a caller wrote changes: `dispatch`, `dispatch_with` and
the visitors written for them are as they were, and so is every byte a codec reads or writes and every verdict.

## What to do

- **A codec read by its dispatch gains `{Codec}View::dispatch_by(admission, cursor, hook, visitor)`** beside
  `dispatch_with`. It reads the arm as `SceCursor::read_frame_by` reads a frame: judged by the set `admission` states
  (`ByDocument` or `BySet`), whatever set the cursor carries, and walked by that admission's walk. The cursor carries
  its own set again afterwards, and `SceCursor::refused` answers the entry the read refused.

  ```rust
  // Was: the chains of the arm judged by the set the cursor carries, by the walker.
  MessageView::dispatch_with(&mut cursor, &mut hook, &mut visitor)?;
  // Now, by the document's own set, each chain read straight:
  MessageView::dispatch_by(ByDocument, &mut cursor, &mut hook, &mut visitor)?;
  ```

- **Move a dispatch to it where the image is to hold no walker.** `dispatch_with` with a hook that names no walk of its
  own reads its arms by `walk_chain_with`, so an image that names `ByDocument` at every other read holds that walker for
  the arms of its dispatch until the dispatch names it too.
- **A visitor generic over its hook serves both** (`impl<'f, H> MessageVisitor<'f, H> for Visit`). **One written for one
  hook type does not serve `dispatch_by` unchanged**: each method is handed the hook as the read shows it, a
  `JudgedBy` of the admission, so that what the method reads further with it is walked by the same admission. Write the
  visitor for that type, and reach the hook itself by `hook.hook()`:

  ```rust
  // Was: impl<'f> MessageVisitor<'f, MyHook> for Visit
  impl<'f, 'h> MessageVisitor<'f, JudgedBy<'h, ByDocument, MyHook>> for Visit { .. }
  ```

- **`SceCursor::judged_by(admission, hook, read)` is new in the runtime**, what `dispatch_by` reads through: `read` is
  handed the cursor, which judges by `admission` while it runs, and the hook as a `JudgedBy` of it.
