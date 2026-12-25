# The scan of a chain reads each entry into one place (ADR 0227, amendment of 2026-12-26)

## Who it concerns

Rust alone. Generate the codecs and take the runtime of one commit: a walk
generated before it does not compile with the runtime after it. No byte a codec reads or writes changes, no verdict and
no entry a hook is shown, a view keeps or a list yields; a program that calls the generated reads and nothing beneath
them changes nothing.

## What to do

- **`ListWalkWith::read_with(reader, args, hook) -> Entry` is `read_into_with(reader, out, args, hook)`**, which reads
  the entry into the place the scan names and answers nothing. Every generated walk is written so. A walk written by
  hand fails with `E0407` (no method `read_with` in `ListWalkWith`) and writes its entry there:

  ```rust
  // Was:
  fn read_with(r: &mut SceReader<'f>, a: &[u8; K], h: &mut H) -> Self::Entry<'f> {
      EntryView::read_with(r, a[0], h)
  }
  // Now:
  fn read_into_with(r: &mut SceReader<'f>, out: &mut Self::Entry<'f>, a: &[u8; K], h: &mut H) {
      EntryView::read_into_with(r, out, a[0], h);
  }
  ```

- **The entry of a walk a scan reads by implements `Default`** (`ListWalkWith<'f, H, K>: ListWalk<K, Entry<'f>:
  Default>`), as every generated view does. `ListWalk`, by which a list yields its entries, asks for none.
