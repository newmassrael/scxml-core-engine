# A Rust body is read where its view is kept, and a set's bodies are handed that place (ADR 0225, D7, eleventh amendment)

## Who it concerns

Rust alone. No byte a codec reads or writes changes, no verdict, and no
field of the view of a frame that was read. Generate the codecs again, with the runtime of the same commit: the set's
bodies name types of it that are new. A program that calls the generated reads and nothing beneath them changes nothing
but what the first item says.

## What to do

- **Of a frame that was refused, a field that keeps a body holds what the read made of the refused body**, where it was
  none, or held the body of an entry before it. A view whose read is refused is not to be read, as before; a program
  that looked at such a field after an `Err` read what no frame said.
- **A hand-written `ChainBodies` is handed the place of the one body it reads**, `None` where the chain's view keeps
  none, and no longer the keep of the chain beside a `KeepBody`, which is gone:

  ```rust
  // Was: (number: u8, reader: &mut SceReader<'f>, _keeps: &mut Self::Keeps<'n, 'f>, _keep: KeepBody)
  fn judge<'n, 'f: 'n>(
      number: u8,
      reader: &mut SceReader<'f>,
      _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
  ) -> bool {
      match number { 0 => judge_known_body::<BodyWalk>(reader), _ => false }
  }
  ```

  `ChainBodiesShown::read` takes `place: Option<&mut KeptPlaceOf<'n, 'f, Self>>` too, where it took
  `keeps: &mut Self::Keeps<'n, 'f>`. `KeptPlaceOf` is in `sce_forge_runtime::codec`. `judge_entry_body` and
  `read_entry_body` take the keep as before, find the place in it once and hand it on, so a walk written by hand that
  calls them is as it was, and so is a call of `body_step`.
- **One whose chains keep bodies** states `KeptBodies<'n, P>` as before, `P` a sum of borrows of the places with one
  arm for each codec, and implements the new `KeptPlace` for `P`, whose `leave_none` makes the place an arm holds
  `Maybe::none()`. The arm of a codec is `judge_kept_body::<Walk>(reader, place)`, which stores the view the walk reads
  and took a `KeepBody` and a function that stored it, or, for a view read where it stands, the new
  `judge_body_in_place::<Walk>(reader, place, |reader, view| ..)`, handed the read into a place. `place` is the borrow
  the arm of that codec holds, `None` for any other. An arm judges nothing: what the codec refused stays in `reader`,
  and the step judges the body after it.
- **`KeptBodies::of` and `KeepsBodies::keeps` are `KeepsBodies::place(&mut self, id)`**, which answers the place the
  view keeps the body of the identity `id` in, or `None`.
