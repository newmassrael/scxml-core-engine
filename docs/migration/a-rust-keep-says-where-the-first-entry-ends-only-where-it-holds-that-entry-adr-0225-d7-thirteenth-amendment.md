# A Rust keep says where the first entry ends only where it holds that entry (ADR 0225, D7, thirteenth amendment)

## Who it concerns

Rust alone. No generated text changes, no byte a codec reads or writes and
no verdict: a program that calls the generated reads and nothing beneath them changes nothing, and its walks out of line
hold their loop once where one held it twice.

## What to do

- **`Kept::first_end()` is a method of the keep `Kept::heading` makes** and of no other. A read written by hand that
  asked it of a keep that held no first entry makes its keep with `.heading(&mut first)`, `first` a `None`, and asks
  that one:

  ```rust
  let mut first = None;
  let mut keep = Kept::new(args).heading(&mut first);
  let count = hook.walk::<Walk, _, K>(reader, rule, &mut keep);
  let first_end = keep.first_end();
  ```

- **`Kept::heading` gives the keep the type `HeldFirst<E>`** (`sce_forge_runtime::codec`) for its parameter `F`, where
  it was `&mut Option<E>`. A keep bound as `Kept<'_, E, K, _, _, _>` and an override of `ChainHook::walk`, which takes
  `impl HoldsFirst<E>`, are written as before. The place handed to `heading` holds `None` when the walk starts: the first
  entry is the one the walk counts while the place is empty.
- **`HoldsFirst` gains `awaits(&self) -> bool`, and `hold` takes where the entry ends** as its second argument. Only a
  type that implements the trait by hand is concerned.
